#!/usr/bin/env python3
"""A6 acceptance: the sealed Skills app on a fresh local node, over its real HTTP routes. Standard library only.

    python3 -I acceptance.py --app skills-0.1.0-rc.1-linux_x64.app.ntar --project <OUT>/skills --port-json <OUT>/port.json \
        --apps-release apps-1.11.1.tar.gz --binary /path/to/neocloud --scratch /tmp/neoc-alpha-a6-<unique> [--port 18147]

Inputs: a real sealed `.app.ntar` (built by `neoc build` from the `port.py` project) and that project with its port.json.
YAML is the `@neoc/yaml` built-in: the app carries no native library and the run needs none. Nothing here builds, unpacks
or repairs the archive: the node is given the file's bytes as they are. The run passes only when every step passes; the
first failed step is reported as `blocked_at` and the rest are not run.

  1  sealed      the file is an `.app.ntar` whose label (format, name, version, target, runtime, abi, entry, allow,
                 builtins) is exactly port.json's `expected_label`, whose `files` hashes equal the ported tree's
                 and every member's bytes, with no native library and `neocloud.json` carried, resource_allowlist intact
  2  deploy      fresh node (own data dir under --scratch, loopback, random token): the pinned `apps` desktop, then
                 the archive as `skills`; 201 and a revision
  3  bundle      the stored revision: entry, the five declared modules, resource_allowlist [kv://apps/registry], every
                 stored file equal to the ported tree's
  4  grant       exactly the five declared modules were pending; grant them (`@neoc/yaml` is the explicit built-in grant)
  5  POST        a unique nonempty description -> 201, x-neocloud-revision equals the deployed revision
  6  GET         by id: x-neocloud-revision, SKILL.md YAML front matter, metadata.description equal; the agent route and
                 the list summary read the same text
  7  persisted   the persisted active revision (GET /api/apps) equals the revision the routes stamped
  8  launcher     the desktop registry lists `skills` with the pinned metadata and its URL opens
  9  withheld     the same archive as `skills-sibling` without `@neoc/yaml`: it cannot create a skill, and the failure
                 names `@neoc/yaml` (response or the app's log)
  10 restart      stop and start on the same data, no deploy: same active revision, revision header on GET and POST,
                 the first skill reads back, a second is created and read back, launcher entry, grants and the
                 sibling's denial hold
Only 127.0.0.1 is contacted. The control token lives in memory and the child's environment only.
"""
import argparse, gzip, hashlib, io, json, os, re, secrets, signal, socket, subprocess, sys, tarfile, time
import urllib.error, urllib.request

APP, SIBLING, DESKTOP = "skills", "skills-sibling", "apps"
SCRATCH_PREFIX = "/tmp/neoc-alpha-a6-"
APPS_SHA256 = "8f7da5b8ffea044af278d3b0895730d984c01d69e639f667901752891bda9096"  # neocloud-apps v1.11.1, as released
ABI = "neoc-module/1 luau/740 mlua/0.12.2"
REGISTRY = "kv://apps/registry"
# as the node holds them: `@neocloud/http` in a manifest is held as `neocloud:http`
HELD = ["@neoc/json", "@neoc/unicode", "@neoc/yaml", "neocloud:http", "neocloud:sql"]
LAUNCHER = {"title": "Skills", "url": "/apps/skills/", "icon": "checkmark_seal", "color": "#6437a8",
            "description": "Review and maintain the skills agents receive."}  # main.luau's registry:put
LIBRARY_SUFFIXES = (".so", ".dylib", ".dll")


class Fail(Exception):
    pass


def expect(cond, what, got=None):
    if not cond:
        raise Fail(f"{what}: got {json.dumps(got, default=str)[:700]}")


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def tree_digest(files):
    return sha256_bytes("".join(f"{n}\0{d}\n" for n, d in sorted(files.items())).encode())


def project_files(root):
    out = {}
    for base, dirs, names in os.walk(root):
        dirs.sort()
        for n in names:
            full = os.path.join(base, n)
            out[os.path.relpath(full, root).replace(os.sep, "/")] = sha256_file(full)
    return out


# -- step 1: the sealed archive, checked as data ---------------------------------------------------------------------


def check_sealed(path, info, project, abi=ABI):
    """Raise Fail unless `path` is a sealed `.app.ntar` of exactly the ported tree. Returns what to record.

    `info` is port.json; `project` maps each file of the ported tree to its SHA-256 (rehashed from the folder).
    Nothing is extracted: members are read into memory and hashed."""
    name = os.path.basename(path)
    expect(re.search(r"\.app\.ntar(\.gz)?$", name) is not None, "the input is an .app.ntar (not a package or bundle)", name)
    with open(path, "rb") as f:
        raw = f.read()
    tar_bytes = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    try:
        tar = tarfile.open(fileobj=io.BytesIO(tar_bytes), mode="r:")
    except tarfile.TarError as e:
        raise Fail(f"{name} is not a tar: {e}")
    members, order = {}, []
    with tar:
        for m in tar.getmembers():
            expect(m.isfile(), "every entry is a regular file", m.name)
            expect(not (m.name.startswith(("/", "..")) or ".." in m.name.split("/")), "entry path is confined", m.name)
            members[m.name] = tar.extractfile(m).read()
            order.append(m.name)
    expect(order == sorted(order), "entries are in byte order of their path (a canonical seal)", order[:6])
    expect("ntar.json" in members, "the archive carries its label ntar.json", sorted(members)[:8])
    label = json.loads(members["ntar.json"])
    want = info["expected_label"]
    for field in ("format", "name", "version", "target", "runtime", "abi", "entry", "allow", "builtins"):
        exp = abi if field == "abi" else want[field]
        expect(label.get(field) == exp, f"label.{field} is the ported app's", [label.get(field), exp])
    expect(set(label) == set(want), "the label has exactly the expected fields", sorted(label))
    expect(label["files"] == want["files"], "label.files equals the ported tree's hashes (no file added, dropped or changed)",
           {k: [label["files"].get(k), want["files"].get(k)] for k in sorted(set(label["files"]) | set(want["files"]))
            if label["files"].get(k) != want["files"].get(k)})
    expect(project == want["files"] and tree_digest(project) == info["tree_sha256"],
           "the project folder is the ported tree port.json describes", info["tree_sha256"])
    body = {n: d for n, d in members.items() if n != "ntar.json"}
    expect(sorted(body) == sorted(label["files"]), "the entries are the label's files and ntar.json, nothing else", sorted(body))
    for n, d in sorted(body.items()):
        expect(sha256_bytes(d) == label["files"][n], f"{n}'s bytes match the label's hash", n)
        expect(not n.endswith(LIBRARY_SUFFIXES) and d[:4] not in (b"\x7fELF", b"MZ\x90\x00"),
               "the app carries no native library: YAML is the @neoc/yaml built-in", n)
    manifest = json.loads(body["neocloud.json"])
    expect(manifest.get("resource_allowlist") == [REGISTRY], "neocloud.json resource_allowlist survives the seal", manifest)
    expect(manifest.get("apis") == info["declared_modules"], "neocloud.json apis are the five declared modules", manifest.get("apis"))
    expect(".luaurc" not in body and not any(n.startswith("native/") for n in body), "no alias or native folder is carried", sorted(body))
    return {"file": os.path.abspath(path), "app_sha256": sha256_bytes(raw), "tar_sha256": sha256_bytes(tar_bytes),
            "label_sha256": sha256_bytes(members["ntar.json"]), "bytes": len(raw), "entries": len(order),
            "label": {k: label[k] for k in label if k != "files"}, "files_checked": len(body)}


# -- the node ---------------------------------------------------------------------------------------------------------


class Node:
    def __init__(self, binary, scratch, port):
        self.binary, self.port, self.scratch, self.starts, self.proc = binary, port, scratch, 0, None
        self.url = f"http://127.0.0.1:{port}"
        self.token = secrets.token_hex(16)
        self.data = os.path.join(scratch, "data")
        env = {k: v for k, v in os.environ.items() if not k.startswith("NEOCLOUD_")}
        env.update(NEOCLOUD_API_TOKEN=self.token, NEOCLOUD_DATA_DIR=self.data, NEOCLOUD_LISTEN=f"127.0.0.1:{port}")
        if "NEOCLOUD_POSTGRES_DIR" in os.environ:  # the server binaries are a per-machine cache, not state
            env["NEOCLOUD_POSTGRES_DIR"] = os.environ["NEOCLOUD_POSTGRES_DIR"]
        self.env = env

    def start(self):
        self.starts += 1
        os.makedirs(self.data, exist_ok=True)
        log = open(os.path.join(self.scratch, f"node-{self.starts}.log"), "w")
        self.proc = subprocess.Popen([self.binary, "serve"], env=self.env, stdout=log, stderr=subprocess.STDOUT)
        deadline = time.time() + 240
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise Fail(f"node exited early ({self.proc.returncode}); see node-{self.starts}.log")
            try:
                if self.call("GET", "/api/healthz")[0] == 200:
                    return
            except (urllib.error.URLError, ConnectionError, OSError):
                pass
            time.sleep(0.5)
        raise Fail("node did not become healthy in 240 s")

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(30)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()

    def request(self, method, path, body=None, token=False, ctype="application/json"):
        data = None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode())
        req = urllib.request.Request(self.url + path, data=data, method=method)
        if data is not None:
            req.add_header("Content-Type", ctype)
        if token:
            req.add_header("Authorization", "Bearer " + self.token)
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                status, raw, headers = r.status, r.read(), {k.lower(): v for k, v in r.headers.items()}
        except urllib.error.HTTPError as e:
            status, raw, headers = e.code, e.read(), {k.lower(): v for k, v in e.headers.items()}
        try:
            return status, (json.loads(raw) if raw else None), headers
        except ValueError:
            return status, raw.decode("utf-8", "replace"), headers

    def call(self, method, path, body=None, token=False, ctype="application/json"):
        return self.request(method, path, body, token, ctype)[:2]

    def api(self, method, path, body=None, ctype="application/json"):
        return self.call(method, path, body, True, ctype)

    def version(self):
        r = subprocess.run([self.binary, "--version"], capture_output=True, text=True, timeout=30)
        return (r.stdout + r.stderr).strip()


def active(node, app):
    status, body = node.api("GET", "/api/apps")
    expect(status == 200 and isinstance(body, dict) and isinstance(body.get("apps"), dict), "GET /api/apps", [status, body])
    return body["apps"].get(app)


def deploy(node, app, path, query=""):
    with open(path, "rb") as f:
        data = f.read()
    status, body = node.api("POST", f"/api/apps/{app}/deployments{query}", data, "application/octet-stream")
    expect(status == 201 and isinstance(body, dict) and body.get("revision"), f"deploy {os.path.basename(path)} as {app}", [status, body])
    return body


def grant(node, app, modules):
    status, body = node.api("POST", f"/api/apps/{app}/grants", {"modules": modules, "by": "cli"})
    expect(status == 200, f"grant {modules} to {app}", [status, body])
    return body


def wait_serving(node, app, seconds=180):
    deadline, last = time.time() + seconds, None
    while time.time() < deadline:
        last = node.call("GET", f"/apps/{app}/api/health")
        if last[0] == 200:
            return last
        time.sleep(1)
    raise Fail(f"{app} did not serve /api/health 200 in {seconds} s (last {last})")


def split_front(text):
    expect(text.startswith("---\n") and "\n---\n" in text[4:], "SKILL.md starts with YAML front matter", text[:300])
    return text[4:].split("\n---\n", 1)


def create_skill(node, label, revision):
    token = secrets.token_hex(6)
    name = f"a6-{label}-{token}"
    # YAML-significant characters on purpose: encoding must quote them and decoding must give them back
    description = f"A6 {label} {token}: colon, \"quotes\", 'single', # hash, [brackets], émoji 🙂"
    status, body, headers = node.request("POST", f"/apps/{APP}/api/skills", {"name": name, "description": description})
    expect(status == 201 and isinstance(body, dict) and "id" in body, "POST /api/skills -> 201 with an id", [status, body])
    expect(headers.get("x-neocloud-revision") == revision, "POST 201 is stamped with the deployed revision",
           [headers.get("x-neocloud-revision"), revision])
    return {"id": body["id"], "name": name, "description": description, "post_revision": headers["x-neocloud-revision"]}


def read_skill(node, skill, revision):
    status, body, headers = node.request("GET", f"/apps/{APP}/api/skills/{skill['id']}")
    expect(status == 200 and isinstance(body, dict), "GET skill by id", [status, body])
    expect(headers.get("x-neocloud-revision") == revision, "GET is stamped with the active revision",
           [headers.get("x-neocloud-revision"), revision])
    expect(body.get("name") == skill["name"], "skill name", body.get("name"))
    entry = next((f for f in body.get("files", []) if f.get("path") == "SKILL.md"), None)
    expect(entry is not None, "SKILL.md is among the skill's files", body.get("files"))
    front, rest = split_front(entry["text"])
    expect(front.startswith("description:"), "the front matter holds the description key", front[:300])
    expect(rest.rstrip().endswith(f"# {skill['name']}"), "the body is the skill's heading", rest[-200:])
    meta = body.get("metadata") or {}
    expect(meta.get("is_front_matter") is True, "metadata.is_front_matter", meta)
    expect(meta.get("description") == skill["description"], "metadata.description equals the POSTed description", meta)
    status, agent = node.call("GET", f"/apps/{APP}/api/agent/skill?name={skill['name']}")
    expect(status == 200 and agent.get("text") == entry["text"], "the agent route returns the same SKILL.md text", [status, agent])
    status, listing = node.call("GET", f"/apps/{APP}/api/skills")
    expect(status == 200 and any(s.get("id") == skill["id"] and s.get("description") == skill["description"]
                                 for s in listing.get("skills", [])), "the list summary reads the same description", listing)
    return {"front_matter": front, "text_sha256": sha256_bytes(entry["text"].encode()), "get_revision": headers["x-neocloud-revision"]}


def launcher(node):
    deadline, last = time.time() + 60, None
    while time.time() < deadline:
        status, reg = node.call("GET", f"/apps/{DESKTOP}/api/apps")
        last = [status, reg]
        if status == 200 and isinstance(reg, list):
            entry = next((e for e in reg if e.get("key") == APP), None)
            if entry is not None:
                value = entry.get("value") or {}
                expect(all(value.get(k) == v for k, v in LAUNCHER.items()), "the registry entry has the pinned launcher metadata", [value, LAUNCHER])
                status, page = node.call("GET", value["url"])
                expect(status == 200 and "<html" in str(page).lower(), "the launcher URL opens the app's page", [status, str(page)[:80]])
                return value
        time.sleep(1)
    raise Fail(f"{APP} is not in the desktop registry after 60 s (registry: {json.dumps(last, default=str)[:400]})")


def withheld(node):
    status, view = node.api("GET", f"/api/apps/{SIBLING}/grants")
    expect(status == 200 and view["pending"] == ["@neoc/yaml"] and "@neoc/yaml" not in view["granted"],
           "the sibling holds every module but @neoc/yaml, which is pending", view)
    status, body = node.call("POST", f"/apps/{SIBLING}/api/skills", {"name": f"x-{secrets.token_hex(4)}", "description": "denied"})
    expect(status >= 400 and not (isinstance(body, dict) and "id" in body), "the sibling cannot create a skill", [status, body])
    shown = json.dumps(body, default=str)
    where = "response" if "@neoc/yaml" in shown else None
    if where is None:
        status_logs, logs = node.api("GET", f"/api/apps/{SIBLING}/logs")
        if status_logs == 200 and "@neoc/yaml" in json.dumps(logs, default=str):
            where = "app log"
    expect(where is not None, "the failure names @neoc/yaml, in the response or the app's log", [status, shown[:400]])
    return {"status": status, "named_in": where, "body": shown[:300]}


# -- the run ----------------------------------------------------------------------------------------------------------


def run(args, info, project):
    report = {"steps": [], "scratch": args.scratch, "port": args.port, "app_input": os.path.abspath(args.app),
              "port_json_tree_sha256": info["tree_sha256"], "skills_release_sha256": info["skills_release"]["sha256"]}
    node, state, started = Node(args.binary, args.scratch, args.port), {}, time.time()

    def step(n, title, fn):
        row = {"step": n, "title": title}
        try:
            row["detail"], row["outcome"] = fn(), "pass"
        except Fail as e:
            row.update(outcome="FAIL", detail=str(e))
        except Exception as e:  # recorded, not hidden
            row.update(outcome="ERROR", detail=f"{type(e).__name__}: {e}")
        report["steps"].append(row)
        print(f"{row['outcome']:<5} {n:>2} {title}: {json.dumps(row['detail'], default=str)[:260]}", flush=True)
        return row["outcome"] == "pass"

    def s1():
        sealed = check_sealed(args.app, info, project, args.abi)
        report["sealed"] = sealed
        report["app_sha256"] = sealed["app_sha256"]
        return sealed

    def s2():
        report["neocloud"] = node.version()
        node.start()
        got = sha256_file(args.apps_release)
        expect(got == APPS_SHA256, "the desktop release is the pinned neocloud-apps v1.11.1", got)
        desk = deploy(node, DESKTOP, args.apps_release, "?grant_declared=true")
        report["desktop_revision"] = desk["revision"]
        deployed = deploy(node, APP, args.app)
        state["pending"], state["revision"] = deployed.get("pending", []), deployed["revision"]
        report["deploy_revision"] = deployed["revision"]
        return {"desktop_revision": desk["revision"], "revision": deployed["revision"], "granted": deployed.get("granted"),
                "pending": state["pending"]}

    def s3():
        status, body = node.api("GET", f"/api/apps/{APP}/deployments/{state['revision']}")
        expect(status == 200, "GET the stored revision", [status])
        bundle = body["bundle"]
        expect(bundle.get("entry") == "main.luau", "stored entry", bundle.get("entry"))
        expect(sorted(bundle.get("apis", [])) == HELD, "stored apis are the five declared modules, as held", bundle.get("apis"))
        expect(bundle.get("resource_allowlist") == [REGISTRY], "stored resource_allowlist is kv://apps/registry", bundle.get("resource_allowlist"))
        stored = bundle["files"]
        expect({"main.luau", "public/index.html", "public/app.js", "public/style.css"} <= set(stored), "stored files include the handler and the page", sorted(stored))
        for path, text in stored.items():
            expect(path in project and sha256_bytes(text.encode()) == project[path], f"stored {path} is the ported tree's bytes", path)
        expect('require("@neoc/yaml")' in stored["main.luau"], "the stored handler requires @neoc/yaml", None)
        return {"files_stored": len(stored), "apis": sorted(bundle["apis"]), "resource_allowlist": bundle["resource_allowlist"]}

    def s4():
        expect(sorted(state["pending"]) == HELD, "exactly the five declared modules were pending", state["pending"])
        view = grant(node, APP, state["pending"])
        expect(sorted(view["granted"]) == HELD and not view["pending"], "all five granted, none pending", view)
        wait_serving(node, APP)
        report["grants"] = sorted(view["granted"])
        return {"granted": report["grants"]}

    def s5():
        state["one"] = create_skill(node, "first", state["revision"])
        return state["one"]

    def s6():
        return read_skill(node, state["one"], state["revision"])

    def s7():
        report["persisted_active_revision"] = active(node, APP)
        expect(report["persisted_active_revision"] == state["revision"] == state["one"]["post_revision"],
               "persisted active revision = deployed = the revision the POST was stamped with",
               [report["persisted_active_revision"], state["revision"], state["one"]["post_revision"]])
        return report["persisted_active_revision"]

    def s8():
        return launcher(node)

    def s9():
        deployed = deploy(node, SIBLING, args.app)
        grant(node, SIBLING, [m for m in HELD if m != "@neoc/yaml"])
        report["sibling_revision"] = deployed["revision"]
        return withheld(node)

    def s10():
        node.stop()
        node.start()  # the same data directory, no deploy
        wait_serving(node, APP)
        again = active(node, APP)
        expect(again == state["revision"], "the persisted active revision survives the restart", [again, state["revision"]])
        status, revisions = node.api("GET", f"/api/apps/{APP}/deployments")
        expect(status == 200 and len(revisions["revisions"]) == 1, "nothing was redeployed: one revision", revisions)
        status, view = node.api("GET", f"/api/apps/{APP}/grants")
        expect(sorted(view["granted"]) == HELD and not view["pending"], "the grants survive the restart", view)
        first = read_skill(node, state["one"], again)
        two = create_skill(node, "restarted", again)
        later = read_skill(node, two, again)
        entry = launcher(node)
        denied = withheld(node)
        report["active_revision_after_restart"] = again
        return {"revision": again, "first_skill_again": first, "second_skill": two, "second_front_matter": later["front_matter"],
                "launcher": entry, "sibling_after_restart": denied}

    steps = [(1, "sealed .app.ntar is exactly the ported tree", s1), (2, "fresh node: deploy the desktop, then the archive", s2),
             (3, "stored revision: modules, allowlist, files", s3), (4, "grant the declared modules", s4),
             (5, "POST a unique description -> 201, revision header", s5), (6, "GET by id: front matter, metadata, revision header", s6),
             (7, "persisted active revision equals the stamped one", s7), (8, "launcher metadata and URL", s8),
             (9, "sibling without @neoc/yaml fails naming it", s9), (10, "restart without redeploying", s10)]
    ok = True
    try:
        for n, title, fn in steps:
            ok = ok and step(n, title, fn)
            if not ok:
                break
    finally:
        node.stop()
    report["passed"] = ok and len(report["steps"]) == len(steps)
    bad = next((r for r in report["steps"] if r["outcome"] != "pass"), None)
    report["blocked_at"] = None if report["passed"] else {"step": bad["step"], "title": bad["title"], "detail": bad["detail"]}
    report["elapsed_s"] = round(time.time() - started, 1)
    return report


def load_inputs(a):
    with open(a.port_json) as f:
        info = json.load(f)
    return info, project_files(a.project)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--app", required=True, help="the sealed .app.ntar (or .app.ntar.gz)")
    ap.add_argument("--project", required=True, help="the ported project folder (port.py's DIR/skills)")
    ap.add_argument("--port-json", required=True)
    ap.add_argument("--apps-release", required=True, help="the pinned neocloud-apps v1.11.1 asset (the desktop's registry)")
    ap.add_argument("--binary", required=True)
    ap.add_argument("--scratch", required=True, help=f"a new directory named {SCRATCH_PREFIX}<something>")
    ap.add_argument("--port", type=int, default=18147)
    ap.add_argument("--abi", default=ABI)
    ap.add_argument("--report")
    a = ap.parse_args()
    scratch = os.path.abspath(a.scratch)
    if not scratch.startswith(SCRATCH_PREFIX) or os.path.exists(scratch):
        ap.error(f"--scratch must be a new path under {SCRATCH_PREFIX}*")
    for f in (a.app, a.port_json, a.apps_release):
        if not os.path.isfile(f):
            ap.error(f"{f} is not a file")
    with socket.socket() as s:
        if s.connect_ex(("127.0.0.1", a.port)) == 0:
            ap.error(f"port {a.port} is already in use: this run needs a node of its own")
    a.scratch = scratch
    os.makedirs(scratch)
    info, project = load_inputs(a)
    report = run(a, info, project)
    path = a.report or os.path.join(scratch, "report.json")
    with open(path, "w") as f:
        json.dump(report, f, indent=2, sort_keys=True, default=str)
    print("PASSED" if report["passed"] else f"NOT PASSED: blocked at {report['blocked_at']['step']}: {report['blocked_at']['title']}")
    print("report:", path)
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
