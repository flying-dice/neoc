#!/usr/bin/env python3
"""A7 Pages, sealed with its own native `hyper`: the deployed app publishes through the operator's Docker provider.

    python3 -I hyper_pages.py check --scratch DIR --binary NEOCLOUD --neoc NEOC --release TAR.GZ --release-sha HEX
                                    [--cache DIR] [--port 18159] [--report FILE]
    python3 -I hyper_pages.py build --scratch DIR --neoc NEOC --release TAR.GZ --release-sha HEX [--cache DIR]

Linux only (the Hyper release is x86_64 Linux): run it on Linux or WSL, with Docker.

`build`  verifies the Hyper release against the SHA-256 you give, takes from it ONLY its manifest check and the library
         (neoc-hyper.so -> native/hyper.so), verifies the two pinned Pages scaffold files, applies
         patches/pages-hyper.patch to main.luau, adds sealed/{.luaurc,loom.config.luau}, and runs the production
         `neoc build` twice, requiring identical bytes.
`check`  `build`; then, with only processes and containers this script starts (a fresh node, the provider, nginx), all on
         127.0.0.1 and with a protected 0700 TMPDIR and an empty HOME:
           * the deployed sealed app is admitted, its modules wait for grants, and `hyper` is among them;
           * the node admin configures access and the provider (secrets: the provider's loopback origin and bearer);
           * with `hyper` withheld the app loads and refuses every provider call, and nothing is published;
           * with `hyper` granted, the app calls the real provider: an unapproved folder is refused, an approved fixture
             folder is published read-only, nginx serves its real bytes, list and health report it, and removal (by id and
             by name) leaves the original folder byte-for-byte unchanged;
           * a sibling deployed from the same bytes with the same secrets but no `hyper` grant stays refused;
           * revoking `hyper` stops the app; a stopped provider is a typed, reported failure.
"""
import argparse, hashlib, json, os, secrets, shutil, signal, subprocess, sys, tarfile, time
import urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import pages  # noqa: E402  (the shared helpers of this slice: pins, fixtures, provider process, Docker, digests)

APP, SIBLING = "pages", "pages-sibling"
EXPECTED_MODULES = {"neocloud:http", "neocloud:env", "@neoc/hash", "@neoc/hex", "@neoc/hmac", "@neoc/json", "@neoc/tracing", "hyper"}
TARGET, ABI, NATIVE = "x86_64-unknown-linux-gnu", "neoc-module/1 luau/740 mlua/0.12.2", "native/hyper.so"
LIB_DIRS = ["/usr/lib", "/usr/local/lib", "/lib", "/usr/lib/x86_64-linux-gnu", "/usr/local/lib/lua", "/usr/lib/lua"]
NOT_GRANTED = "The native HTTP capability (hyper) has not been granted to this app."
bearer, expect = pages.bearer, pages.expect


def die(message):
    raise SystemExit(message)


# -- build ---------------------------------------------------------------------------------------------------------------
def release_library(release, release_sha):
    """The library and nothing else from the Hyper release, after the release's SHA-256 and manifest check out."""
    pin = pages.PINS["hyper"]
    if release_sha.lower() != pin["sha256"]:
        die(f"--release-sha {release_sha} is not the pinned Hyper release SHA-256 {pin['sha256']} (pins.json)")
    if os.path.basename(release) != pin["asset"]:
        die(f"{os.path.basename(release)} is not the pinned asset {pin['asset']}")
    got = pages.sha256(release)
    if got != pin["sha256"]:
        die(f"release sha256 {got} is not the pinned {pin['sha256']}")
    sidecar = release + ".sha256"
    if os.path.exists(sidecar) and open(sidecar).read().split()[0] != got:
        die(f"{sidecar} disagrees with the release")
    with tarfile.open(release, "r:*") as tar:
        for m in tar.getmembers():
            name = os.path.normpath(m.name).replace(os.sep, "/")
            if name.startswith(("/", "..")) or ".." in name.split("/") or not (m.isfile() or m.isdir()):
                die(f"{release}: unsafe or non-regular member {m.name!r}")
        manifest = json.loads(tar.extractfile("manifest.json").read())
        if manifest.get("name") != "hyper" or manifest.get("target") != TARGET or manifest.get("abi") != ABI:
            die(f"not the Hyper Linux release for ABI {ABI}: {manifest}")
        library = tar.extractfile(manifest["library"]).read()
    if library[:4] != b"\x7fELF":
        die("the library is not an ELF file")
    return library, manifest


def build(scratch, neoc, release, release_sha, cache):
    for sub in ("project", "dist1", "dist2"):
        shutil.rmtree(os.path.join(scratch, sub), ignore_errors=True)
    library, manifest = release_library(release, release_sha)
    lib_sha = pages.sha256_bytes(library)
    proj = os.path.join(scratch, "project", "pages")
    os.makedirs(os.path.join(proj, "native"))
    pages.write(os.path.join(proj, NATIVE), library)
    tree = os.path.join(scratch, "project", "scaffold")
    os.makedirs(tree)
    for name, pin in pages.PINS["files"].items():  # both pinned files are verified; only main.luau is carried, patched
        pages.write(os.path.join(tree, name), pages.fetch_file(pin, cache))
    pages.apply_patch(tree, os.path.join(HERE, "patches", "pages-hyper.patch"))
    pages.write(os.path.join(proj, "main.luau"), pages.read(os.path.join(tree, "main.luau")))
    for name, want in pages.PINS["sealed"]["files"].items():  # ".luaurc", "loom.config.luau", "neocloud.json": pinned bytes
        data = pages.read(os.path.join(HERE, "sealed", name))
        if pages.sha256_bytes(data) != want:
            die(f"sealed/{name} is not the pinned file (sha256 {pages.sha256_bytes(data)}, pin {want})")
        pages.write(os.path.join(proj, name), data)
    built = []
    for n in (1, 2):
        out = os.path.join(scratch, f"dist{n}")
        r = subprocess.run([neoc, "build", "--project", proj, "--target", "linux_x64", "--out", out,
                            "--sha256", f"linux_x64:{NATIVE}={lib_sha}"], capture_output=True, text=True)
        if r.returncode != 0:
            die(f"neoc build failed ({r.returncode}):\n{r.stdout}{r.stderr}")
        archives = [f for f in os.listdir(out) if f.endswith(".app.ntar")]
        if len(archives) != 1:
            die(f"expected one .app.ntar in {out}: {archives}")
        built.append(os.path.join(out, archives[0]))
    digests = [pages.sha256(p) for p in built]
    if digests[0] != digests[1]:
        die(f"two builds of the same project differ: {digests}")
    info = {"archive": built[0], "archive_sha256": digests[0], "library_sha256": lib_sha,
            "release": {"asset": os.path.basename(release), "sha256": release_sha.lower(), "pinned_in": "pins.json", "manifest": manifest},
            "scaffold": {n: p["sha256"] for n, p in pages.PINS["files"].items()},
            "patch_sha256": pages.sha256(os.path.join(HERE, "patches", "pages-hyper.patch")),
            "main_luau_sha256": pages.sha256(os.path.join(proj, "main.luau")),
            "provider_sha256": pages.sha256(os.path.join(HERE, "provider.py")), "image": pages.PINS["image"]}
    with open(os.path.join(scratch, "build.json"), "w") as f:
        json.dump(info, f, indent=2, sort_keys=True)
    print(f"built {os.path.basename(built[0])} {digests[0][:16]} (two builds, identical bytes); library {lib_sha[:16]}")
    return info


# -- the node --------------------------------------------------------------------------------------------------------------
class Node:
    """A fresh production node: an empty HOME, no LUA_*/NEOC_* variables, a protected 0700 TMPDIR, loopback only."""

    def __init__(self, binary, scratch, port):
        self.binary, self.port, self.scratch = binary, port, scratch
        self.url = f"http://127.0.0.1:{port}"
        self.token = secrets.token_hex(16)
        self.data, self.home, self.tmp = (os.path.join(scratch, d) for d in ("data", "home", "tmp"))
        for d in (self.data, self.home, self.tmp):
            os.makedirs(d, exist_ok=True)
            os.chmod(d, 0o700)
        self.log_path = os.path.join(scratch, "node.log")
        env = {k: v for k, v in os.environ.items() if not k.startswith(("NEOCLOUD_", "NEOC_", "LUA_")) and k != "LD_LIBRARY_PATH"}
        env.update(HOME=self.home, TMPDIR=self.tmp, NEOCLOUD_API_TOKEN=self.token, NEOCLOUD_DATA_DIR=self.data,
                   NEOCLOUD_LISTEN=f"127.0.0.1:{port}")
        if "NEOCLOUD_POSTGRES_DIR" in os.environ:
            env["NEOCLOUD_POSTGRES_DIR"] = os.environ["NEOCLOUD_POSTGRES_DIR"]
        self.env, self.proc = env, None

    def start(self):
        self.log = open(self.log_path, "w")
        self.proc = subprocess.Popen([self.binary, "serve"], env=self.env, stdout=self.log, stderr=subprocess.STDOUT)
        deadline = time.time() + 240
        while time.time() < deadline:
            if self.proc.poll() is not None:
                die(f"node exited early ({self.proc.returncode}); see node.log")
            try:
                if self.call("GET", "/api/healthz")[0] == 200:
                    return
            except (urllib.error.URLError, ConnectionError, OSError):
                pass
            time.sleep(0.5)
        die("node did not become healthy in 240 s")

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(30)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        self.log.close()

    def call(self, method, path, body=None, token=None, control=False, ctype="application/json"):
        data = None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode())
        req = urllib.request.Request(self.url + path, data=data, method=method)
        if data is not None:
            req.add_header("Content-Type", ctype)
        if control:
            req.add_header("Authorization", "Bearer " + self.token)
        elif token is not None:
            req.add_header("Authorization", token)
        try:
            with pages.NO_PROXY.open(req, timeout=60) as r:
                status, raw = r.status, r.read()
        except urllib.error.HTTPError as e:
            with e:
                status, raw = e.code, e.read()
        try:
            return status, json.loads(raw) if raw else None
        except ValueError:
            return status, raw.decode("utf-8", "replace")

    def api(self, method, path, body=None, **kw):
        return self.call(method, path, body, control=True, **kw)

    def version(self):
        r = subprocess.run([self.binary, "--version"], capture_output=True, text=True, timeout=30)
        return (r.stdout + r.stderr).strip()


# -- the checks --------------------------------------------------------------------------------------------------------------
class Run:
    def __init__(self, node, provider, fixtures, ports, build_info):
        self.node, self.provider, self.fx, self.ports, self.info = node, provider, fixtures, ports, build_info
        self.agent = secrets.token_hex(32)  # synthetic: the bearer an agent holds
        self.provider_token = None
        self.pending, self.grants, self.revisions = [], {}, {}
        self.interim = []

    def app(self, method, path, body=None, which=APP, token="agent"):
        h = bearer(self.agent) if token == "agent" else token
        return self.node.call(method, f"/apps/{which}{path}", body, token=h)

    def wait(self, what, fn, seconds=60):
        deadline, last = time.time() + seconds, None
        while time.time() < deadline:
            last = fn()
            if last[0]:
                return last[1]
            time.sleep(0.2)
        raise AssertionError(f"{what} did not happen in {seconds} s (last {json.dumps(last[1], default=str)[:300]})")

    def health(self, which=APP):
        s, h = self.node.call("GET", f"/apps/{which}/api/health")
        return (s, h)

    def provider_state(self, which=APP):
        s, h = self.health(which)
        return h.get("provider") if s == 200 and isinstance(h, dict) else None

    def secret(self, which, name, value, ready):
        s, b = self.node.api("PUT", f"/api/apps/{which}/secrets/{name}", {"value": value})
        expect(s in (200, 204), f"set secret {name} on {which}", [s, b])
        self.wait(f"{which} sees {name}", lambda: (lambda r: (ready(r), r))(self.health(which)))

    def grant(self, which, modules):
        s, b = self.node.api("POST", f"/api/apps/{which}/grants", {"modules": modules, "by": "cli"})
        expect(s == 200, f"grant {modules} to {which}", [s, b])

    def owned(self):
        return pages.inventory(self.provider.owner)

    def add_body(self, **extra):
        return {"name": "x", "folder": self.fx["site"], "port": self.ports[1], **extra}

    def provider_call(self, method, path):
        return pages.Run.provider_call(self, method, path)

    # step 0
    def nothing_global(self):
        found = [os.path.join(d, f) for d in LIB_DIRS if os.path.isdir(d) for f in os.listdir(d) if "hyper" in f.lower() and f.endswith((".so", ".dll"))]
        expect(not found, "no hyper library is installed globally", found)
        expect("LUA_CPATH" not in self.node.env and os.listdir(self.node.home) == [], "empty HOME and no LUA_CPATH", os.listdir(self.node.home))
        mode = oct(os.stat(self.node.tmp).st_mode & 0o777)
        expect(mode == "0o700" and os.stat(self.node.tmp).st_uid == os.getuid(), "TMPDIR is owner-only", mode)
        return f"no hyper*.so in {len(LIB_DIRS)} system library folders; HOME empty; LUA_CPATH unset; TMPDIR {self.node.tmp} mode {mode} owned by this user"

    # step 1
    def archive(self):
        path = self.info["archive"]
        with tarfile.open(path) as tar:
            names = sorted(m.name for m in tar.getmembers() if m.isfile())
            lib = next((tar.extractfile(m).read() for m in tar.getmembers() if m.isfile() and m.name.rstrip("/").endswith(NATIVE)), None)
        expect(lib is not None and pages.sha256_bytes(lib) == self.info["library_sha256"], "the archive carries the released library", names)
        pinned = pages.PINS["sealed"]
        expect(names == sorted(pinned["archive_files"]), "the archive holds exactly the pinned files and no other config", names)
        with tarfile.open(path) as tar:
            carried = tar.extractfile(next(m for m in tar.getmembers() if m.isfile() and m.name == "neocloud.json")).read()
        expect(carried == pages.read(os.path.join(HERE, "sealed", "neocloud.json")) and pages.sha256_bytes(carried) == pinned["files"]["neocloud.json"],
               "the carried neocloud.json is exactly the pinned bytes", pages.sha256_bytes(carried))
        manifest = json.loads(carried)
        expect(manifest.get("resource_allowlist") == ["kv://apps/registry"] and "apis" not in manifest and "bindings" not in manifest,
               "the carried manifest allowlists exactly kv://apps/registry and declares no modules or bindings", manifest)
        return f"{os.path.basename(path)} sha256 {self.info['archive_sha256'][:16]}; files {names}; {NATIVE} sha256 {self.info['library_sha256'][:16]} == release library"

    # step 2
    def deploy(self):
        out = []
        for which in (APP, SIBLING):
            s, b = self.node.api("POST", f"/api/apps/{which}/deployments", pages.read(self.info["archive"]), ctype="application/octet-stream")
            expect(s == 201 and isinstance(b, dict) and b.get("revision"), f"deploy the sealed archive as {which}", [s, b])
            self.revisions[which] = b["revision"]
            s, g = self.node.api("GET", f"/api/apps/{which}/grants")
            expect(s == 200 and not g.get("granted"), f"{which} starts with no grant", g)
            expect(set(g["pending"]) == EXPECTED_MODULES, f"{which}: exactly the declared modules wait, `hyper` among them", g)
            self.pending = sorted(g["pending"])
            out.append(f"{which} rev {b['revision']}")
        return f"{'; '.join(out)}; pending (both) = {self.pending}"

    # step 3
    def grant_all_but_hyper(self):
        for which in (APP, SIBLING):
            self.grant(which, sorted(EXPECTED_MODULES - {"hyper"}))
            s, g = self.node.api("GET", f"/api/apps/{which}/grants")
            expect(g["pending"] == ["hyper"], f"{which}: only `hyper` is still pending", g)
            self.wait(f"{which} serving", lambda w=which: (lambda r: (r[0] == 200 and r[1] == {"status": "ok", "provider": "not-configured"}, r))(self.health(w)))
        s, h = self.node.call("GET", f"/apps/{APP}/")
        expect((s, h) == (200, {"status": "ok"}), "the scaffold's root answer is kept", [s, h])
        return "both apps granted every module but `hyper`; both load and answer /api/health provider=not-configured and / -> {status: ok}"

    # step 4
    def access_and_unconfigured(self):
        out = []
        probes = (("GET", "/api/sites", None), ("POST", "/api/sites", self.add_body()), ("DELETE", "/api/sites/1", None))
        for method, path, body in probes:
            s, b = self.app(method, path, body, token=None)
            expect(s == 503 and "configure access" in b.get("error", ""), f"{method} {path} with no access configured is 503", [s, b])
        out.append("no access configured: list, add, remove -> 503")
        self.secret(APP, "PAGES_AGENT_TOKEN_SHA256", hashlib.sha256(self.agent.encode()).hexdigest(),
                    lambda r: self.app("GET", "/api/sites", token=None)[0] == 401)
        for label, h in (("no bearer", None), ("wrong bearer", bearer(secrets.token_hex(32))), ("malformed bearer", "Bearer not-hex")):
            for method, path, body in probes + (("DELETE", "/api/sites?name=x", None),):
                s, b = self.app(method, path, body, token=h)
                expect(s == 401, f"{method} {path} with {label} is 401", [s, b])
        out.append("no / wrong / malformed bearer on list, add, remove (id and name) -> 401")
        s, b = self.app("GET", "/api/sites")
        expect(s == 200 and b["sites"] == [] and "waiting for the operator" in b["server"]["problem"], "provider unset: list reports it", [s, b])
        s, b = self.app("POST", "/api/sites", self.add_body())
        expect(s == 503 and "waiting for the operator" in b["error"], "provider unset: add is 503", [s, b])
        expect(self.owned() == [], "nothing was created", self.owned())
        out.append("authorized, provider unset: list 200 with the problem, add 503, nothing created")
        return "; ".join(out)

    # step 5
    def configure_without_hyper(self):
        out = []
        for which in (APP, SIBLING):
            self.secret(which, "PAGES_PROVIDER_URL", self.provider.url, lambda r: True)
            self.secret(which, "PAGES_PROVIDER_TOKEN", self.provider_token, lambda r, w=which: self.provider_state(w) == "denied")
        self.secret(SIBLING, "PAGES_AGENT_TOKEN_SHA256", hashlib.sha256(self.agent.encode()).hexdigest(),
                    lambda r: self.app("GET", "/api/sites", which=SIBLING, token=None)[0] == 401)
        for which in (APP, SIBLING):
            s, b = self.app("GET", "/api/sites", which=which)
            expect(s == 200 and b["sites"] == [] and b["server"]["problem"] == NOT_GRANTED, f"{which}: list reports the withheld capability", [s, b])
            for method, path, body in (("POST", "/api/sites", self.add_body()), ("DELETE", "/api/sites/1", None), ("DELETE", "/api/sites?name=x", None)):
                s, b = self.app(method, path, body, which=which)
                expect(s == 403 and b["error"] == NOT_GRANTED, f"{which}: {method} {path} is refused 403 with `hyper` withheld", [s, b])
            expect(self.provider_state(which) == "denied", f"{which}: health says denied", self.health(which))
        expect(self.owned() == [], "nothing was published", self.owned())
        out.append("operator set PAGES_PROVIDER_URL and PAGES_PROVIDER_TOKEN on both apps; with `hyper` withheld both apps load and refuse "
                   "list (200 + problem), add, remove-by-id, remove-by-name (403 'not been granted'); health provider=denied; nothing published")
        s, g = self.node.api("GET", f"/api/apps/{APP}/grants")
        out.append(f"{APP} pending={g['pending']}")
        return "; ".join(out)

    # step 6
    def grant_hyper(self):
        self.grant(APP, ["hyper"])
        s, g = self.node.api("GET", f"/api/apps/{APP}/grants")
        expect(not g["pending"] and "hyper" in g["granted"], "hyper granted, nothing pending", g)
        self.grants[APP] = sorted(g["granted"])
        self.wait("app reaches the provider through hyper", lambda: (lambda s: (s == "reachable", s))(self.provider_state()))
        s, g2 = self.node.api("GET", f"/api/apps/{SIBLING}/grants")
        expect(g2["pending"] == ["hyper"], "the sibling still lacks hyper", g2)
        return f"`hyper` granted to {APP} only: health provider=reachable (a real GET to the provider through the sealed native library); grants={self.grants[APP]}"

    # step 7
    def provider_credentials(self):
        out = []
        self.secret(APP, "PAGES_PROVIDER_URL", "http://192.0.2.7:9", lambda r: True)  # RFC 5737: not tried at all
        self.wait("not-loopback", lambda: (lambda s: (s == "not-loopback", s))(self.provider_state()))
        s, b = self.app("POST", "/api/sites", self.add_body())
        expect(s == 503, "a non-loopback origin is refused by the app", [s, b])
        out.append("non-loopback PAGES_PROVIDER_URL: health 'not-loopback', add 503, no connection attempted")
        self.secret(APP, "PAGES_PROVIDER_URL", self.provider.url, lambda r: True)
        self.secret(APP, "PAGES_PROVIDER_TOKEN", secrets.token_hex(24), lambda r: self.provider_state() == "refused")
        s, b = self.app("GET", "/api/sites")
        expect(s == 200 and "refused this app's credential" in b["server"]["problem"], "a wrong provider credential is reported", [s, b])
        s, b = self.app("POST", "/api/sites", self.add_body())
        expect(s == 503 and "refused this app's credential" in b["error"], "add with a wrong provider credential is 503", [s, b])
        expect(self.owned() == [], "nothing was created", self.owned())
        out.append("wrong provider credential (the real provider answered 401 to hyper): health 'refused', list reports it, add 503, nothing created")
        self.secret(APP, "PAGES_PROVIDER_TOKEN", self.provider_token, lambda r: self.provider_state() == "reachable")
        return "; ".join(out)

    # step 8
    def unapproved_paths(self):
        before = pages.tree_digest(self.fx["outside"])
        out = []
        for label, folder in (("a folder outside the approved root", self.fx["outside"]),
                              ("`..` out of the root", os.path.join(self.fx["root"], "..", "outside")),
                              ("the system temp folder", "/tmp"), ("the root of the disk", "/"), ("a relative path", "blog")):
            s, b = self.app("POST", "/api/sites", self.add_body(folder=folder))
            expect(s in (403, 422) and "error" in b, f"{label} is refused by the provider, through the app", [s, b])
            out.append(f"{label} -> {s} {b['error']!r}")
        for label, extra, status in (("port 80", {"port": 80}, 403), ("an image field", {"image": "alpine"}, 422),
                                     ("a mount field", {"mount": "/:/host"}, 422), ("hostnames", {"hostnames": ["a.home"]}, 422),
                                     ("a folder with no index.html", {"folder": self.fx["root"]}, 422)):
            s, b = self.app("POST", "/api/sites", self.add_body(**extra))
            expect(s == status, f"{label} is refused {status}", [s, b])
        expect(self.owned() == [], "refusals created nothing", self.owned())
        expect(pages.tree_digest(self.fx["outside"]) == before, "the outside folder is unchanged")
        return "refused with nothing created: " + "; ".join(out) + "; port 80 403, image/mount fields 422, hostnames 422, no index.html 422"

    # step 9
    def publish_and_remove(self):
        out, port = [], self.ports[0]
        before = pages.tree_digest(self.fx["site"])
        s, b = self.app("GET", "/api/sites")
        expect(s == 200 and b["sites"] == [] and b["server"]["state"] == "absent" and b["server"]["problem"] is None, "empty list", [s, b])
        out.append("list -> 200 server.absent, sites=[] (relayed from the provider through hyper)")
        name = f"A7 fixture {secrets.token_hex(3)}"
        s, added = self.app("POST", "/api/sites", {"name": name, "folder": self.fx["site"], "port": port})
        expect(s == 201 and added["added"] is True and added["site"]["served"] and added["site"]["index_matches"], "add_site serves the folder", [s, added])
        expect(added["server"]["state"] == "running", "server running", added)
        site_id = added["id"]
        status, body = pages.raw_get(f"http://127.0.0.1:{port}/")
        expect((status, body) == (200, self.fx["index"]), "the published port returns the fixture's index.html bytes (the real marker)", [status, body[:80]])
        marker = self.fx["index"].split(b"<h1>")[1].split(b"</h1>")[0].decode()
        expect(marker.encode() in body, "marker present in the nginx response", marker)
        status, css = pages.raw_get(f"http://127.0.0.1:{port}/css/site.css")
        expect((status, css) == (200, self.fx["css"]), "a nested file is served", [status, css])
        out.append(f"add -> 201 id {site_id}; real nginx at 127.0.0.1:{port} returned the fixture index with marker {marker} ({len(body)} bytes) and /css/site.css")
        s, listed = self.app("GET", "/api/sites")
        row = listed["sites"][0]
        expect(s == 200 and len(listed["sites"]) == 1 and row["name"] == name and row["served"] and row["index_matches"] and row["read_only"]
               and row["port"] == port and listed["server"]["state"] == "running", "list reports the running, read-only site", [s, listed])
        out.append(f"list -> running, served=true, index_matches=true, read_only=true, container {row['container']['name']} image {row['container']['image'][-19:]}")
        cname = row["container"]["name"]
        _, ports_json, _ = pages.docker("inspect", cname, "--format", "{{json .NetworkSettings.Ports}}")
        bound = [(p["HostIp"], p["HostPort"]) for p in json.loads(ports_json)["80/tcp"]]
        expect(bound == [("127.0.0.1", str(port))], "published on loopback only", bound)
        code, _, err = pages.docker("exec", cname, "sh", "-c", "echo x > /usr/share/nginx/html/written.txt")
        expect(code != 0 and "Read-only file system" in err and not os.path.exists(os.path.join(self.fx["site"], "written.txt")),
               "the mount is read-only (the write fails with 'Read-only file system')", [code, err])
        out.append(f"docker inspect: ports {bound}; a write into the web root from inside the container fails")
        s, removed = self.app("DELETE", f"/api/sites/{site_id}")
        expect(s == 200 and removed["removed"] == 1, "remove_site by id", [s, removed])
        expect(self.owned() == [] and pages.raw_get(f"http://127.0.0.1:{port}/", timeout=2)[0] is None, "container and listener are gone", self.owned())
        expect(pages.tree_digest(self.fx["site"]) == before, "the folder is byte-for-byte unchanged (paths, sizes, mtimes, contents)")
        out.append(f"remove by id -> 200 removed=1; container gone, port closed, folder digest unchanged ({before[:12]})")
        s, b = self.app("DELETE", f"/api/sites/{site_id}")
        expect(s == 404, "removing it again is 404", [s, b])
        twin = f"A7 twin & co {secrets.token_hex(3)}"  # a name that needs percent-encoding on the way through hyper
        for p in (self.ports[0], self.ports[1]):
            s, b = self.app("POST", "/api/sites", {"name": twin, "folder": self.fx["site"], "port": p})
            expect(s == 201, "add a namesake", [s, b])
        from urllib.parse import quote
        s, gone = self.app("DELETE", "/api/sites?name=" + quote(twin))
        expect(s == 200 and gone["removed"] == 2 and self.owned() == [], "remove_site by name removes both namesakes", [s, gone])
        s, b = self.app("DELETE", "/api/sites?name=nothing%20here")
        expect(s == 404, "remove by an unknown name is 404", [s, b])
        s, b = self.app("DELETE", "/api/sites")
        expect(s == 422, "remove with neither id nor name is 422", [s, b])
        expect(pages.tree_digest(self.fx["site"]) == before, "the folder is still unchanged")
        out.append("remove by name (percent-encoded) -> removed=2; unknown name 404; neither id nor name 422; folder still unchanged")
        return "; ".join(out)

    # step 10
    def sibling_still_refused(self):
        s, b = self.app("POST", "/api/sites", self.add_body(port=self.ports[2]), which=SIBLING)
        expect(s == 403 and b["error"] == NOT_GRANTED, "the sibling cannot publish", [s, b])
        s, b = self.app("GET", "/api/sites", which=SIBLING)
        expect(s == 200 and b["server"]["problem"] == NOT_GRANTED, "the sibling cannot list", [s, b])
        expect(self.owned() == [], "nothing published by the sibling", self.owned())
        code, h = self.health(SIBLING)
        expect(code == 200 and h == {"status": "ok", "provider": "denied"}, "the sibling is live and says denied", h)
        return f"{SIBLING} (same bytes, same secrets, no `hyper` grant): live, list 200 + problem, add 403, nothing published, health provider=denied"

    # step 11
    def revoke_hyper(self):
        s, g = self.node.api("DELETE", f"/api/apps/{APP}/grants/hyper?by=cli")
        expect(s in (200, 204), "revoke hyper", [s, g])
        last = self.wait("add refused after the revoke", lambda: (lambda r: (r[0] == 403, r))(self.provider_call_through_app()), seconds=90)
        expect(last[0] == 403 and last[1]["error"] == NOT_GRANTED and self.owned() == [], "without the grant the app cannot publish", [last, self.owned()])
        self.grant(APP, ["hyper"])
        self.wait("restored", lambda: (lambda s: (s == "reachable", s))(self.provider_state()))
        return (f"revoked `hyper`: add -> {last[0]} {last[1]['error']!r}, nothing published (interim answers while the pool swapped: {self.interim}); "
                "grant restored, health reachable again")

    def provider_call_through_app(self):
        """One add through the app while the grant is being revoked. The old VM pool may still answer (201), or a slow
        daemon may outlast the app's 8 s call (503) after the provider has already started the site: either way the
        operator removes whatever this run's provider now lists, so the final claim is about the settled state."""
        r = self.app("POST", "/api/sites", self.add_body(port=self.ports[2]))
        if r[0] != 403:
            self.interim.append(r[0])
            s, listed = self.provider_json("GET", "/v1/sites")
            for site in (listed or {}).get("sites", []) if s == 200 else []:
                self.provider_call("DELETE", f"/v1/sites/{site['id']}")
        return r

    def provider_json(self, method, path):
        req = urllib.request.Request(self.provider.url + path, method=method, headers={"Authorization": bearer(self.provider_token)})
        try:
            with pages.NO_PROXY.open(req, timeout=30) as r:
                return r.status, json.loads(r.read() or b"null")
        except urllib.error.HTTPError as e:
            with e:
                return e.code, None

    # step 12
    def provider_down(self):
        s, added = self.app("POST", "/api/sites", self.add_body(port=self.ports[3]))
        expect(s == 201, "add one site before stopping the provider", [s, added])
        self.provider.stop()
        s, b = self.app("GET", "/api/sites")
        expect(s == 200 and b["sites"] == [] and b["server"]["problem"] == "The publication provider is not reachable.", "list reports the provider down", [s, b])
        s, b = self.app("POST", "/api/sites", self.add_body(port=self.ports[2]))
        expect(s == 503 and "not reachable" in b["error"], "add with the provider down is 503", [s, b])
        s, b = self.app("DELETE", f"/api/sites/{added['id']}")
        expect(s == 503, "remove with the provider down is 503", [s, b])
        expect(self.provider_state() == "unreachable", "health says unreachable", self.health())
        return "provider stopped: hyper reports a typed connect error -> list 200 with the problem, add and remove 503, health provider=unreachable (the leftover container is removed by the cleanup)"

    # step 13
    def hygiene(self):
        haystacks = {"node.log": open(self.node.log_path, errors="replace").read(),
                     "provider.log": open(self.provider.log_path, errors="replace").read()}
        for which in (APP, SIBLING):
            s, logs = self.node.api("GET", f"/api/apps/{which}/logs?limit=1000")
            haystacks[f"{which} logs"] = json.dumps(logs)
        secrets_ = {"agent bearer": self.agent, "provider token": self.provider_token}
        for label, secret in secrets_.items():
            for where, text in haystacks.items():
                expect(secret not in text, f"the {label} appears in {where}")
            s, view = self.node.api("GET", f"/api/apps/{APP}/secrets")
            expect(secret not in json.dumps(view), f"the {label} is listed by the secrets API", view)
        return "neither the agent bearer nor the provider token appears in node.log, provider.log, either app's logs or the secrets listing"


def run_checks(scratch, binary, port, build_info):
    root, outside = (os.path.join(scratch, "fixtures", d) for d in ("root", "outside"))
    site = os.path.join(root, "blog")
    for d in (os.path.join(site, "css"), outside):
        os.makedirs(d, exist_ok=True)
    index = f"<!doctype html><title>A7 Pages fixture</title><h1>{secrets.token_hex(8)}</h1>\n".encode()
    css = b"body{font-family:system-ui}\n"
    pages.write(os.path.join(site, "index.html"), index)
    pages.write(os.path.join(site, "css", "site.css"), css)
    pages.write(os.path.join(outside, "index.html"), b"must never be served\n")
    fixtures = dict(root=os.path.realpath(root), site=os.path.realpath(site), outside=os.path.realpath(outside), index=index, css=css)
    ports = pages.free_ports(4)
    ptoken = secrets.token_hex(24)
    provider = pages.ProviderProcess(scratch, fixtures["root"], ports, ptoken)
    node = Node(binary, scratch, port)
    run = Run(node, provider, fixtures, ports, build_info)
    run.provider_token = ptoken
    results, started, versions = [], time.time(), {}

    def record(step, fn):
        row = {"step": step}
        try:
            row.update(outcome="pass", detail=fn())
        except (AssertionError, SystemExit) as e:
            row.update(outcome="fail", detail=str(e))
        except Exception as e:
            row.update(outcome="error", detail=f"{type(e).__name__}: {e}")
        results.append(row)
        print(f"{row['outcome']:<5} {step:<30} {row['detail'][:400]}")
        return row["outcome"] == "pass"

    try:
        node.start()
        versions.update(neocloud=node.version(), docker=pages.docker("version", "--format", "{{.Server.Version}}")[1], python=sys.version.split()[0])
        steps = [("no global hyper, protected TMPDIR", run.nothing_global), ("sealed archive", run.archive), ("deploy and pending grants", run.deploy),
                 ("grant all but hyper", run.grant_all_but_hyper), ("access, provider unset", run.access_and_unconfigured),
                 ("provider configured, hyper withheld", run.configure_without_hyper), ("grant hyper", run.grant_hyper),
                 ("provider credentials", run.provider_credentials), ("unapproved paths refused", run.unapproved_paths),
                 ("publish, list, remove", run.publish_and_remove), ("sibling without hyper", run.sibling_still_refused),
                 ("revoke hyper", run.revoke_hyper), ("provider down", run.provider_down), ("hygiene", run.hygiene)]
        for name, fn in steps:
            if not record(name, fn):
                break
        s, apps = node.api("GET", "/api/apps")
        listing = json.dumps(apps)[:600]
    finally:
        node.stop()
        provider.cleanup()
    return {"versions": versions, "port": port, "elapsed_s": round(time.time() - started, 1), "results": results, "grants": run.grants,
            "revisions": run.revisions, "pending_at_deploy": run.pending, "apps_listing": listing,
            "provider": {"url": provider.url, "owner": provider.owner, "roots": [fixtures["root"]], "ports": ports, "image": pages.PINS["image"]},
            "node_tmpdir": node.tmp, "leftover_containers": pages.inventory(provider.owner)}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["build", "check"])
    ap.add_argument("--scratch", required=True)
    ap.add_argument("--neoc", required=True)
    ap.add_argument("--release", required=True)
    ap.add_argument("--release-sha", default=None, help="optional; must equal pins.json hyper.sha256 (default: the pin)")
    ap.add_argument("--cache")
    ap.add_argument("--binary")
    ap.add_argument("--port", type=int, default=18159)
    ap.add_argument("--report")
    a = ap.parse_args()
    if os.path.exists(a.scratch) and os.listdir(a.scratch):
        ap.error("--scratch must be a new, empty directory")
    os.makedirs(a.scratch, exist_ok=True)
    os.chmod(a.scratch, 0o700)
    info = build(a.scratch, a.neoc, a.release, a.release_sha or pages.PINS["hyper"]["sha256"], a.cache)
    if a.command == "build":
        return 0
    if not a.binary:
        ap.error("check needs --binary")
    report = run_checks(a.scratch, a.binary, a.port, info)
    report["build"] = info
    path = a.report or os.path.join(a.scratch, "report.json")
    with open(path, "w") as f:
        json.dump(report, f, indent=2, sort_keys=True)
    print("report:", path)
    return 0 if all(r["outcome"] == "pass" for r in report["results"]) and len(report["results"]) == 14 and not report["leftover_containers"] else 1


if __name__ == "__main__":
    sys.exit(main())
