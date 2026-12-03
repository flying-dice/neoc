/**
 * The source port end to end: catalog apps added through the API (as the dashboard does), each with its own source
 * (host, repository, token), installed
 * from release archives on a fake GitHub Enterprise and a fake self-managed GitLab, two apps from one repository by
 * asset pattern, auto-deploy and manual apps, prereleases as previews, webhooks that only start a fetch (coalesced),
 * polling with ETags, a broken
 * release, and tokens that never leave their host. Self-contained: it starts its own node (embedded Postgres).
 *
 *   cargo build -p neocloud && bun crates/neocloud/scripts/source.ts
 *
 * `--keep` leaves the node and the fakes running after the checks (Ctrl-C to stop), to look at the console.
 */
import { spawn, spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const here = import.meta.dir;
const binary = process.env.NEOCLOUD_BIN ?? join(here, "../../../target/debug/neocloud");
const work = mkdtempSync(join(tmpdir(), "neocloud-source-"));
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let failures = 0;
function check(label: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "✓" : "✗"} ${label}${detail === undefined ? "" : `  ${typeof detail === "string" ? detail : JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}

// ---- release archives: the hello example as two apps, the way CI would tar them -----------------------------------

const archives = new Map<string, Uint8Array>();
let made = 0;
// the modules the hello example requires: zero trust, so its manifest must declare them
const HELLO_APIS = ["neocloud:cron", "neocloud:env", "neocloud:http", "neocloud:kv", "neocloud:node", "neocloud:queue", "lib:json"];
const same = (a: unknown, b: string[]) => JSON.stringify([...(Array.isArray(a) ? a : [])].sort()) === JSON.stringify([...b].sort());

/** An archive of the hello app with a manifest; `nested` tars the directory itself instead of its contents. */
function archive(app: string, version: string, options: { nested?: boolean; broken?: boolean; apis?: string[]; zip?: boolean; native?: boolean } = {}) {
  const key = `${app}-${version}-${made++}`;
  const dir = join(work, "build", key, app);
  cpSync(join(here, "../examples/hello"), dir, { recursive: true });
  const manifest = JSON.parse(readFileSync(join(dir, "neocloud.json"), "utf8"));
  Object.assign(manifest, { name: app === "hello" ? "Hello" : "Greeter", version, description: `The ${app} app, ${version}` });
  manifest.vars = { ...manifest.vars, VERSION: version };
  manifest.apis = options.apis ?? HELLO_APIS;
  writeFileSync(join(dir, "neocloud.json"), JSON.stringify(manifest));
  if (options.broken) rmSync(join(dir, "main.luau"));
  // a library an app must not carry: the operator installs native modules
  if (options.native) writeFileSync(join(dir, "smuggled.so"), "not for an app to carry");
  const out = join(work, `${key}.${options.zip ? "zip" : "tar.gz"}`);
  if (options.zip) spawnSync("zip", ["-qr", out, "."], { cwd: dir });
  else spawnSync("tar", options.nested ? ["czf", out, "-C", join(dir, ".."), app] : ["czf", out, "-C", dir, "."]);
  archives.set(key, new Uint8Array(readFileSync(out)));
  return key;
}

type FakeRelease = { tag: string; prerelease?: boolean; published: string; assets: { name: string; key: string }[] };
const releases: FakeRelease[] = [];
let clock = Date.parse("2026-11-01T00:00:00Z");
function publish(tag: string, options: { prerelease?: boolean; broken?: boolean; apis?: string[] } = {}) {
  clock += 3600_000;
  const version = tag.replace(/^v/, "");
  releases.unshift({
    tag, prerelease: options.prerelease, published: new Date(clock).toISOString(),
    assets: [
      { name: `hello-${version}.tar.gz`, key: archive("hello", version, options) },
      { name: `greeter-${version}.tar.gz`, key: archive("greeter", version, { ...options, nested: true }) },
      { name: "checksums.txt", key: "" },
    ],
  });
}

// ---- a storage origin, where hosts redirect downloads: it must never see a token ---------------------------------

const leaks: string[] = [];
const storage = Bun.serve({
  port: 0,
  fetch(request) {
    if (request.headers.get("authorization") || request.headers.get("private-token")) leaks.push(new URL(request.url).pathname);
    const key = new URL(request.url).pathname.slice(1);
    return archives.has(key) ? new Response(archives.get(key)) : new Response("missing", { status: 404 });
  },
});
const storageOrigin = `http://127.0.0.1:${storage.port}`;

// ---- fake GitHub Enterprise (/api/v3): a private repository acme/apps --------------------------------------------

const gh = { downloads: 0, conditional: 0, unchanged: 0, listings: 0 };
const ghEtag = () => `"${releases.length}-${releases[0]?.tag}"`;
const github = Bun.serve({
  port: 0,
  fetch(request) {
    const url = new URL(request.url);
    const authed = request.headers.get("authorization") === "Bearer gh-token";
    if (url.pathname === "/api/v3/user") return authed ? Response.json({ login: "octo" }) : Response.json({ message: "Bad credentials" }, { status: 401 });
    if (url.pathname === "/api/v3/repos/acme/apps/releases") {
      if (!authed) return Response.json({ message: "Not Found" }, { status: 404 });
      gh.listings++;
      if (request.headers.get("if-none-match")) {
        gh.conditional++;
        if (request.headers.get("if-none-match") === ghEtag()) { gh.unchanged++; return new Response(null, { status: 304 }); }
      }
      const body = releases.map((r, i) => ({
        tag_name: r.tag, name: `Release ${r.tag}`, draft: false, prerelease: Boolean(r.prerelease), published_at: r.published,
        html_url: `https://ghe.example/acme/apps/releases/tag/${r.tag}`,
        assets: r.assets.map((a, j) => ({ name: a.name, url: `${url.origin}/api/v3/repos/acme/apps/releases/assets/${i}-${j}-${a.key}`, size: 1 })),
      }));
      return Response.json([{ tag_name: "v9-draft", draft: true, assets: [] }, ...body], { headers: { etag: ghEtag() } });
    }
    const asset = url.pathname.match(/^\/api\/v3\/repos\/acme\/apps\/releases\/assets\/\d+-\d+-(.+)$/);
    if (asset) {
      if (!authed || request.headers.get("accept") !== "application/octet-stream") return Response.json({ message: "Not Found" }, { status: 404 });
      gh.downloads++;
      return Response.redirect(`${storageOrigin}/${asset[1]}`, 302); // GitHub redirects to storage
    }
    return Response.json({ message: "Not Found" }, { status: 404 });
  },
});
const ghOrigin = `http://127.0.0.1:${github.port}`;

// ---- fake self-managed GitLab (/api/v4): a project team/apps, archives in its package registry ---------------------

const gitlab = Bun.serve({
  port: 0,
  fetch(request) {
    const url = new URL(request.url);
    const authed = request.headers.get("private-token") === "gl-token";
    if (url.pathname === "/api/v4/user") return authed ? Response.json({ username: "root" }) : Response.json({ message: "401 Unauthorized" }, { status: 401 });
    if (url.pathname === "/api/v4/projects/team%2Fapps/releases") {
      if (!authed) return Response.json({ message: "404 Project Not Found" }, { status: 404 });
      return Response.json(releases.map((r) => ({
        tag_name: r.tag, name: r.tag, released_at: r.published, upcoming_release: false,
        _links: { self: `https://gitlab.example/team/apps/-/releases/${r.tag}` },
        assets: {
          sources: [{ format: "tar.gz", url: `${url.origin}/team/apps/-/archive/${r.tag}/apps.tar.gz` }],
          links: [
            ...r.assets.filter((a) => a.key).map((a) => ({ name: a.name, url: `${url.origin}/api/v4/projects/7/packages/generic/apps/${r.tag}/${a.key}` })),
            { name: "mirror.tar.gz", url: `${storageOrigin}/${r.assets[0]!.key}` }, // elsewhere: no token goes there
          ],
        },
      })));
    }
    const pkg = url.pathname.match(/^\/api\/v4\/projects\/7\/packages\/generic\/apps\/[^/]+\/(.+)$/);
    if (pkg && authed && archives.has(pkg[1]!)) return new Response(archives.get(pkg[1]!));
    return Response.json({ message: "404 Not Found" }, { status: 404 });
  },
});
const glOrigin = `http://127.0.0.1:${gitlab.port}`;

// ---- a node ------------------------------------------------------------------------------------------------------

const port = 20000 + Math.floor(Math.random() * 20000);
const base = `http://127.0.0.1:${port}`;
const node = spawn(binary, ["serve", "--listen", `127.0.0.1:${port}`, "--node", "source-test", "--data-dir", join(work, "node"), "--source-poll-secs", "10"], {
  stdio: ["ignore", "ignore", "pipe"],
});
let log = "";
node.stderr.on("data", (chunk) => (log += chunk));
const stop = () => { node.kill("SIGTERM"); github.stop(); gitlab.stop(); storage.stop(); };

async function call(path: string, init: { method?: string; json?: unknown; headers?: Record<string, string>; body?: string } = {}) {
  const headers: Record<string, string> = { ...init.headers };
  let body = init.body;
  if (init.json !== undefined) { headers["content-type"] = "application/json"; body = JSON.stringify(init.json); }
  const response = await fetch(`${base}${path}`, { method: init.method ?? "GET", headers, body });
  const text = await response.text();
  let data: any = text;
  try { data = JSON.parse(text); } catch { /* text */ }
  return { status: response.status, data, text, revision: response.headers.get("x-neocloud-revision") };
}
async function until<T>(what: () => Promise<T | undefined>, ms: number): Promise<T | undefined> {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const value = await what().catch(() => undefined);
    if (value !== undefined) return value;
    await sleep(250);
  }
  return undefined;
}
const view = async (app: string) => (await call(`/api/apps/${app}/source`)).data;
const release = (v: any, tag: string) => v.releases?.find((r: any) => r.tag === tag);

try {
  if (!(await until(async () => ((await call("/api/healthz")).status === 200 ? true : undefined), 90_000))) throw new Error(`the node didn't start:\n${log}`);
  publish("v1.0.0");

  // ---- each app has its own source: host, repository, token ----
  const kinds = await call("/api/sources");
  check("the node offers GitHub and GitLab releases", kinds.data.kinds?.map((k: any) => k.kind).join() === "github,gitlab", kinds.data);
  check("there are no platform-wide connections", (await call("/api/connections")).status === 404);
  const ghe = { kind: "github", url: ghOrigin, token: "gh-token" };
  const wrong = await call("/api/apps/hello/source", { method: "PUT", json: { ...ghe, token: "nope", location: "acme/apps" } });
  check("an app whose token the host refuses isn't added", wrong.status === 400 && /refused the token/.test(wrong.data.error) && (await call("/api/apps/hello/source")).status === 404, wrong.data);

  // ---- catalog apps: two from one repository ----
  const added = await call("/api/apps/hello/source", { method: "PUT", json: { ...ghe, location: `${ghOrigin}/acme/apps/releases`, asset: "hello-*.tar.gz" } });
  const first = release(added.data, "v1.0.0");
  check("adding an app syncs its releases, but the first release declares modules nothing is granted yet: it is held for approval", added.status === 200 && added.data.live === null && first?.status === "needs-approval" && first?.needs_approval === true && same(first?.extra, HELLO_APIS), { live: added.data.live, error: added.data.sync_error, first });
  check("…and the held app isn't served", (await call("/apps/hello/")).status !== 200);
  const heldProject = (await call("/api/projects")).data.projects?.find((p: any) => p.name === "hello");
  check("the projects summary shows what is waiting for approval", heldProject?.source?.needs_approval === "v1.0.0" && same(heldProject?.source?.extra, HELLO_APIS) && heldProject.revision === null, heldProject?.source);
  const none = (await call("/api/apps/hello/grants")).data;
  check("no module is granted before the person accepts", same(none.granted, []) && same(none.pending, []), none);
  const downloadsBeforeAccept = gh.downloads;
  const acceptedFirst = await call("/api/apps/hello/source/releases/v1.0.0/accept", { method: "POST" });
  const hello = { status: added.status, data: await view("hello") };
  check("accepting grants exactly the declared modules and deploys the held release (no new download)", acceptedFirst.status === 201 && hello.data.live === "v1.0.0" && hello.data.title === "Hello" && gh.downloads === downloadsBeforeAccept && same((await call("/api/apps/hello/grants")).data.granted, HELLO_APIS), { accepted: acceptedFirst.data, live: hello.data.live, title: hello.data.title });
  check("drafts are left out of the catalog", !release(hello.data, "v9-draft"));
  check("the app shows its host and who its token signs in as, never the token", hello.data.api === `${ghOrigin}/api/v3` && hello.data.token === true && hello.data.who === "signed in as octo" && !JSON.stringify(hello.data).includes("gh-token"), { api: hello.data.api, who: hello.data.who });
  const v100 = release(hello.data, "v1.0.0");
  check("a release links to its page and records its archive's size and manifest version", v100?.web_url === "https://ghe.example/acme/apps/releases/tag/v1.0.0" && v100?.asset_size > 1000 && v100?.version === "1.0.0" && v100?.status === "deployed" && v100?.needs_approval === false, v100);
  const revisions = (await call("/api/apps/hello/deployments")).data.revisions;
  check("the revision says which release and archive it was built from", revisions?.[0]?.release?.tag === "v1.0.0" && revisions?.[0]?.release?.asset === "hello-1.0.0.tar.gz", revisions?.[0]);
  await call("/apps/hello/");
  const events = await until(async () => {
    const lines: any[] = (await call("/api/apps/hello/logs?limit=50")).data.lines ?? [];
    const text = lines.map((l) => l.message).join("\n");
    return /found release v1\.0\.0/.test(text) && /downloaded the archive of release v1\.0\.0/.test(text) && /waits for approval/.test(text) && /deployed [0-9a-f]{8} \(accepted release v1\.0\.0\)/.test(text) && /loaded [0-9a-f]{8} on this node/.test(text) ? text : undefined;
  }, 5_000);
  check("the app's log tells the story: found, downloaded, held, accepted and deployed, loaded", events !== undefined, events);
  const page = await call("/apps/hello/");
  check("the app serves from its archive (files at the archive's root)", page.status === 200, page.status);

  const greeter = await call("/api/apps/greeter/source", { method: "PUT", json: { ...ghe, location: "acme/apps", asset: "greeter-*.tar.gz", auto_deploy: false } });
  check("a manual app joins the catalog without going live", greeter.status === 200 && greeter.data.live === null && greeter.data.update_available === true, { live: greeter.data.live, update: greeter.data.update_available });
  const project = (await call("/api/projects")).data.projects?.find((p: any) => p.name === "greeter");
  check("…and is listed as a draft project with its source", project && project.revision === null && project.source?.kind === "github" && project.source?.latest === "v1.0.0", project);
  const manual = await call("/api/apps/greeter/source/releases/v1.0.0/deploy", { method: "POST" });
  check("deploying a release by hand doesn't get around approval: the first release is held", manual.status === 202 && manual.data.needs_approval === true && same(manual.data.extra, HELLO_APIS) && (await call("/apps/greeter/")).status !== 200, manual.data);
  const manualAccepted = await call("/api/apps/greeter/source/releases/v1.0.0/accept", { method: "POST" });
  check("accepting it makes it live (archive with one top directory)", manualAccepted.status === 201 && (await call("/apps/greeter/")).status === 200, manualAccepted.data);

  const both = await call("/api/apps/both/source", { method: "PUT", json: { ...ghe, location: "acme/apps" } });
  check("without a pattern, a release with two archives says to set one", /2 assets match/.test(release(both.data, "v1.0.0")?.error ?? "") && release(both.data, "v1.0.0")?.status === "no-asset", release(both.data, "v1.0.0"));
  check("a location the token can't read is refused", (await call("/api/apps/nope/source", { method: "PUT", json: { ...ghe, location: "acme/secret" } })).status === 400);

  // ---- a new release, announced by webhook ----
  publish("v1.1.0");
  const hookPath: string = hello.data.webhook.path;
  check("the app's webhook is a secret URL", /^\/api\/webhooks\/hello\/[0-9a-f]{64}$/.test(hookPath), hookPath);
  const delivery = { action: "published", release: { tag_name: "v1.1.0" } };
  check("a webhook URL with the wrong token doesn't exist", (await call(`/api/webhooks/hello/${"0".repeat(64)}`, { method: "POST", json: delivery })).status === 404);
  const accepted = await call(hookPath, { method: "POST", json: delivery, headers: { "x-github-event": "release" } });
  check("a delivery to the webhook starts a fetch", accepted.status === 202 && accepted.data.fetching === "hello", accepted.data);
  const live11 = await until(async () => ((await view("hello")).live === "v1.1.0" ? true : undefined), 15_000);
  check("…and the auto-deploy app goes live on the new release", live11 === true);
  await call("/api/apps/greeter/source/sync", { method: "POST" });
  const g = await view("greeter");
  check("the manual app shows the update and stays where it was", g.live === "v1.0.0" && g.latest === "v1.1.0" && g.update_available === true, { live: g.live, latest: g.latest });

  // the webhook reads nothing: any delivery (another event, no body) only fetches, and a burst fetches at most twice
  await sleep(6000);
  const before = gh.listings;
  const burst = await Promise.all([1, 2, 3, 4, 5, 6].map(() => call(hookPath, { method: "POST", body: "not json" })));
  await sleep(7000);
  check("any delivery fetches; a burst of 6 is coalesced into at most 2 fetches", burst.every((r) => r.status === 202) && gh.listings - before >= 1 && gh.listings - before <= 2, { fetches: gh.listings - before });

  // ---- a prerelease becomes a preview ----
  publish("v1.2.0-rc.1", { prerelease: true });
  await call("/api/apps/hello/source/sync", { method: "POST" });
  const rc = release(await view("hello"), "v1.2.0-rc.1");
  check("a newer prerelease is stored as a preview; the live release stays", rc?.status === "preview" && (await view("hello")).live === "v1.1.0", rc);
  check("…which serves at its preview URL", (await call(`/apps/hello@${rc?.revision}/`)).status === 200);
  const downloads = gh.downloads;
  const promoted = await call("/api/apps/hello/source/releases/v1.2.0-rc.1/deploy", { method: "POST" });
  check("making a previewed release live reuses its revision, no download", promoted.data.reused === true && gh.downloads === downloads && (await view("hello")).live === "v1.2.0-rc.1", promoted.data);

  // ---- a broken release ----
  publish("v1.3.0", { broken: true });
  await call("/api/apps/hello/source/sync", { method: "POST" });
  const broken = await view("hello");
  check("a release whose archive has no entry module fails with the reason; the live one stays", release(broken, "v1.3.0")?.status === "failed" && /no main\.luau/.test(release(broken, "v1.3.0")?.error) && broken.live === "v1.2.0-rc.1", release(broken, "v1.3.0"));
  const failedLine = await until(async () => {
    const lines: any[] = (await call("/api/apps/hello/logs?level=warn&limit=20")).data.lines ?? [];
    return lines.find((l) => /release v1\.3\.0 could not be deployed/.test(l.message));
  }, 5_000);
  check("…and says so in the app's log as a warning", failedLine !== undefined, failedLine);

  // ---- polling, with no webhook ----
  publish("v1.4.0");
  const polled = await until(async () => ((await view("hello")).live === "v1.4.0" ? true : undefined), 30_000);
  check("without a webhook, polling finds the release and deploys it", polled === true);
  await until(async () => (gh.unchanged > 0 ? true : undefined), 25_000);
  check("polling an unchanged repository uses its ETag (answered 304)", gh.unchanged > 0, gh);

  // ---- GitLab, self-managed ----
  const lab = { kind: "gitlab", url: glOrigin, token: "gl-token" };
  const glAdded = await call("/api/apps/gl-hello/source", { method: "PUT", json: { ...lab, location: `${glOrigin}/team/apps/-/releases`, asset: "hello-*.tar.gz" } });
  await call("/api/apps/gl-hello/source/releases/v1.4.0/accept", { method: "POST" });
  const glApp = { data: { ...(await view("gl-hello")), who: glAdded.data.who } };
  check("a self-managed GitLab app checks its token with the host", glApp.data.who === "signed in as root" && glApp.data.api === `${glOrigin}/api/v4`, { who: glApp.data.who, api: glApp.data.api });
  check("a GitLab project's release archive (package registry link) deploys", glApp.data.live === "v1.4.0" && (await call("/apps/gl-hello/")).status === 200, { live: glApp.data.live, error: glApp.data.sync_error, r: release(glApp.data, "v1.4.0") });
  check("GitLab's semver prerelease tag counts as a prerelease", release(glApp.data, "v1.2.0-rc.1")?.prerelease === true);
  await call("/api/apps/gl-mirror/source", { method: "PUT", json: { ...lab, location: "team/apps", asset: "mirror.tar.gz" } });
  await call("/api/apps/gl-mirror/source/releases/v1.4.0/accept", { method: "POST" });
  const glMirror = { data: await view("gl-mirror") };
  check("an asset on another host downloads without the token", glMirror.data.live === "v1.4.0", { live: glMirror.data.live, r: release(glMirror.data, "v1.4.0") });
  const glHook = await call(glApp.data.webhook.path, { method: "POST", json: { object_kind: "release" }, headers: { "x-gitlab-event": "Release Hook" } });
  check("GitLab's release hook to the same kind of URL starts a fetch", glHook.status === 202 && glHook.data.fetching === "gl-hello", glHook.data);
  check("one app's token doesn't open another app's webhook", (await call(glApp.data.webhook.path.replace("gl-hello", "greeter"), { method: "POST" })).status === 404);
  check("no token ever reached the storage host", leaks.length === 0, leaks);

  // ---- zero trust: a release that declares a new module is held, the live version keeps running ----
  const approved = (await call("/api/apps/hello/grants")).data.granted;
  check("until now the live release declared what was granted", same(approved, HELLO_APIS), approved);
  publish("v1.5.0", { apis: [...HELLO_APIS, "lib:regex"] });
  await call("/api/apps/hello/source/sync", { method: "POST" });
  const held = await view("hello");
  check("a release declaring a module beyond the grants is held, with the extra module listed, even with auto-deploy on", release(held, "v1.5.0")?.status === "needs-approval" && same(release(held, "v1.5.0")?.extra, ["lib:regex"]) && release(held, "v1.5.0")?.needs_approval === true, release(held, "v1.5.0"));
  check("…and the live version keeps serving", held.live === "v1.4.0" && (await call("/apps/hello/")).status === 200, held.live);
  const heldHello = (await call("/api/projects")).data.projects?.find((p: any) => p.name === "hello");
  check("the projects summary lists the held release and its extra module", heldHello?.source?.needs_approval === "v1.5.0" && same(heldHello?.source?.extra, ["lib:regex"]) && same(heldHello?.granted, HELLO_APIS), heldHello?.source);
  const byHand = await call("/api/apps/hello/source/releases/v1.5.0/deploy", { method: "POST" });
  check("deploying it by hand doesn't get around approval either", byHand.status === 202 && byHand.data.needs_approval === true && (await view("hello")).live === "v1.4.0", byHand.data);
  const acceptedNew = await call("/api/apps/hello/source/releases/v1.5.0/accept", { method: "POST" });
  const afterAccept = await view("hello");
  check("accepting grants exactly that release's declared set and deploys it", acceptedNew.status === 201 && afterAccept.live === "v1.5.0" && same((await call("/api/apps/hello/grants")).data.granted, [...HELLO_APIS, "lib:regex"]), { accepted: acceptedNew.data, live: afterAccept.live });
  publish("v1.6.0", { apis: [...HELLO_APIS, "lib:regex"] });
  await call("/api/apps/hello/source/sync", { method: "POST" });
  check("an upgrade declaring the same modules deploys by itself (auto-deploy)", (await view("hello")).live === "v1.6.0");
  publish("v1.7.0", { apis: HELLO_APIS });
  await call("/api/apps/hello/source/sync", { method: "POST" });
  const fewer = await view("hello");
  check("an upgrade declaring fewer modules deploys by itself, and the grants stay as they were", fewer.live === "v1.7.0" && same((await call("/api/apps/hello/grants")).data.granted, [...HELLO_APIS, "lib:regex"]), { live: fewer.live });
  publish("v1.8.0", { apis: [...HELLO_APIS, "lib:csv"] });
  await call("/api/apps/greeter/source/sync", { method: "POST" });
  const tools = async (name: string, args: unknown) => JSON.parse((await call("/mcp", { method: "POST", json: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } } })).data?.result?.content?.[0]?.text ?? "{}");
  const heldByMcp = await tools("deploy_release", { app: "greeter", tag: "v1.8.0" });
  check("MCP's deploy_release holds a release that needs approval too", heldByMcp.needs_approval === true && same(heldByMcp.extra, ["lib:csv"]), heldByMcp);
  const acceptedByMcp = await tools("accept_release", { app: "greeter", tag: "v1.8.0" });
  const listed = await tools("list_grants", { app: "greeter" });
  check("MCP's accept_release grants and deploys; list_grants shows the grants", acceptedByMcp.live === true && same(listed.granted, [...HELLO_APIS, "lib:csv"]) && listed.offered?.length > 40, { accepted: acceptedByMcp, granted: listed.granted });

  // ---- MCP, and removing ----
  const mcp = await call("/mcp", { method: "POST", json: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "catalog_app", arguments: { app: "greeter" } } } });
  const fromMcp = JSON.parse(mcp.data?.result?.content?.[0]?.text ?? "{}");
  check("MCP's catalog_app shows the app, its live release and its releases", fromMcp.live === "v1.8.0" && fromMcp.update_available === false && fromMcp.releases?.length >= 4, { live: fromMcp.live, update: fromMcp.update_available });
  const kept = await call("/api/apps/greeter/source", { method: "PUT", json: { location: "acme/apps", asset: "greeter-*.tar.gz", auto_deploy: false } });
  check("changing an app's source without a token keeps the stored one", kept.status === 200 && kept.data.token === true && kept.data.sync_error === null, { token: kept.data.token, error: kept.data.sync_error ?? kept.data.error });
  const moved = await call("/api/apps/greeter/source", { method: "PUT", json: { kind: "gitlab", url: glOrigin, location: "team/apps", asset: "greeter-*.tar.gz" } });
  check("a token never follows an app to another host: one app's token doesn't serve another", moved.status === 400 && /needs a token|404/.test(moved.data.error) && (await view("greeter")).kind === "github", moved.data);
  const removed = await call("/api/apps/hello/source", { method: "DELETE" });
  check("removing an app from the catalog keeps it running", removed.status === 204 && (await call("/apps/hello/")).status === 200);

  // ---- other assets: a .zip, a bundle file, and an archive that smuggles in a native library ----
  const bundleText = `--[[neoc-bundle 1\n${JSON.stringify({ name: "Bundled", version: "1.9.0", apis: ["neocloud:http"] })}\n]]\nlocal http = require("neocloud:http")\nhttp.on_request(function() return "from a bundle" end)\n`;
  const bundleKey = `bundled-${made++}`;
  archives.set(bundleKey, new TextEncoder().encode(bundleText));
  clock += 3600_000;
  releases.unshift({
    tag: "v1.9.0", published: new Date(clock).toISOString(),
    assets: [
      { name: "zipped-1.9.0.zip", key: archive("hello", "1.9.0", { zip: true }) },
      { name: "bundled-1.9.0.luau", key: bundleKey },
      { name: "smuggler-1.9.0.tar.gz", key: archive("hello", "1.9.0", { native: true }) },
    ],
  });
  const asset = (app: string, pattern: string) => call(`/api/apps/${app}/source`, { method: "PUT", json: { ...ghe, location: "acme/apps", asset: pattern } });
  await asset("zipped", "zipped-*.zip");
  const heldZip = release(await view("zipped"), "v1.9.0");
  check("a .zip release asset is read like an archive (here held for the modules it declares)", heldZip?.status === "needs-approval" && same(heldZip?.extra, HELLO_APIS), heldZip);
  await call("/api/apps/zipped/source/releases/v1.9.0/accept", { method: "POST" });
  check("…and serves once accepted", (await view("zipped")).live === "v1.9.0" && (await call("/apps/zipped/")).status === 200);
  await asset("bundled", "bundled-*.luau");
  await call("/api/apps/bundled/source/releases/v1.9.0/accept", { method: "POST" });
  const bundledView = await view("bundled");
  check("a bundle file (.luau) release asset deploys, its header giving the version and the modules it declares", bundledView.live === "v1.9.0" && (await call("/apps/bundled/")).data === "from a bundle" && release(bundledView, "v1.9.0")?.version === "1.9.0", release(bundledView, "v1.9.0"));
  await asset("smuggler", "smuggler-*.tar.gz");
  const smuggled = release(await view("smuggler"), "v1.9.0");
  check("an archive holding a native library is refused: the operator installs those", smuggled?.status === "failed" && /installed by the node operator/.test(smuggled?.error) && (await call("/apps/smuggler/")).status !== 200, smuggled);

  // ---- only the newest held release waits ----
  const csvHistory = (await call("/api/apps/greeter/grants-history")).data.history ?? [];
  check("an acceptance made through MCP is recorded as mcp, a release accepted in the console as install", csvHistory.find((e: any) => e.module === "lib:csv")?.by === "mcp" && csvHistory.some((e: any) => e.by === "install"), csvHistory);
  publish("v2.0.0", { apis: [...HELLO_APIS, "lib:hex"] });
  await call("/api/apps/greeter/source/sync", { method: "POST" });
  await call("/api/apps/greeter/source/releases/v2.0.0/deploy", { method: "POST" }); // greeter's auto-deploy is off: a person picks
  publish("v2.1.0", { apis: [...HELLO_APIS, "lib:hex", "lib:diff"] });
  await call("/api/apps/greeter/source/sync", { method: "POST" });
  await call("/api/apps/greeter/source/releases/v2.1.0/deploy", { method: "POST" });
  const twoHeld = await view("greeter");
  check("a newer held release supersedes the older one: only the newest waits", release(twoHeld, "v2.1.0")?.status === "needs-approval" && release(twoHeld, "v2.0.0")?.status === "superseded" && release(twoHeld, "v2.0.0")?.needs_approval === false, { older: release(twoHeld, "v2.0.0")?.status, newer: release(twoHeld, "v2.1.0")?.status });
  const waiting = (await call("/api/projects")).data.projects?.find((p: any) => p.name === "greeter");
  check("the projects summary names the newest held release", waiting?.source?.needs_approval === "v2.1.0", waiting?.source);
  const again = await call("/api/apps/greeter/source/releases/v2.0.0/deploy", { method: "POST" });
  check("a superseded release can still be deployed by hand: it is held again, and stays superseded beside the newer one", again.status === 202 && again.data.needs_approval === true && release(await view("greeter"), "v2.0.0")?.status === "superseded" && release(await view("greeter"), "v2.1.0")?.status === "needs-approval", again.data);
  const oldAccepted = await call("/api/apps/greeter/source/releases/v2.0.0/accept", { method: "POST" });
  check("…and accepting it makes it live", oldAccepted.status === 201 && (await view("greeter")).live === "v2.0.0", oldAccepted.data);
} catch (error) {
  check("the run finished", false, String(error));
} finally {
  if (process.argv.includes("--keep")) {
    console.log(`\nkeeping the node: ${base}/console/  (Ctrl-C to stop)`);
    process.on("SIGINT", () => { stop(); rmSync(work, { recursive: true, force: true }); process.exit(failures === 0 ? 0 : 1); });
    await new Promise(() => {});
  }
  stop();
  await sleep(500);
  rmSync(work, { recursive: true, force: true });
}
console.log(failures === 0 ? "\nall source checks pass" : `\n${failures} source check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
