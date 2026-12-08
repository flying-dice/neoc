#!/usr/bin/env python3
"""A6 Hyper acceptance: a sealed app with its own vendored native `hyper`, on a fresh local node, over HTTP.

    python3 -I acceptance.py --app hyper-probe-0.1.0-linux_x64.app.ntar --binary /path/to/neocloud \
        --module-sha HEX --scratch /tmp/neoc-alpha-a6-hyper-<unique> [--port 18148] [--report FILE]

Input: a built `.app.ntar` (build.py makes and seals the project). This script neither builds nor repairs it: the node is
given the file as it is, so a node that cannot admit it, or cannot load the library from it, fails the step that needs it
and the report says `blocked_at`.

The only network is 127.0.0.1: the node, and a fixture server this script starts on a random loopback port. The fixture
records every request it gets and answers `203` with a body holding a per-run marker. The operator hands the app the
fixture's URL (and a closed loopback port's) as secrets, so the sealed bytes do not depend on the run.

Steps (each recorded; exit status 0 only when every one passed):
  0  no hyper library is installed globally: the node runs with an empty HOME and no LUA_CPATH, and no hyper library is in
     the system library folders
  1  read the archive (never loaded): label name/version/target/runtime/ABI/entry/allow, file digests, the library's
     SHA-256 equal to --module-sha, the SHA-256 of the archive
  2  fresh node, deploy as `hyper-probe`; the deploy leaves exactly the three declared modules pending
  3  operator sets the secrets, grants all three; /health serves
  4  GET /fetch: 200, status 203, the fixture's marker, and the fixture recorded exactly that one real GET
  5  GET /fetch?which=dead: a typed error, and the fixture saw nothing more
  6  the served revision is the deployed one; the node's own record of the archive, where it exposes one, equals its digest
  7  a freshly deployed sibling (`hyper-sibling`, the same file, the same secrets, every grant but `hyper`): /health 200
     (live), /fetch denied naming hyper, and the fixture saw no request for it
  8  restart on the same data, no deploy: same revisions, same digest, a new real GET works, the sibling is still denied
"""
import argparse, hashlib, io, json, os, secrets, signal, socket, subprocess, sys, tarfile, threading, time
import urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

APP, SIBLING = "hyper-probe", "hyper-sibling"
NATIVE = "native/hyper.so"
DECLARED = ["neocloud:http", "neocloud:env", "hyper"]  # as the node holds them: `@neocloud/http` is `neocloud:http`
SCRATCH_PREFIX = "/tmp/neoc-alpha-a6-hyper-"
FIXTURE_STATUS = 203
LIB_DIRS = ["/usr/lib", "/usr/local/lib", "/lib", "/usr/lib/x86_64-linux-gnu", "/usr/local/lib/lua", "/usr/lib/lua"]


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


# ---- the loopback fixture ---------------------------------------------------------------------------------------------
class Fixture:
    """A real HTTP server on 127.0.0.1 that records each request and answers with a marker unique to this run."""

    def __init__(self):
        self.marker = "a6-hyper-" + secrets.token_hex(8)
        self.requests = []
        self.lock = threading.Lock()
        fixture = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                with fixture.lock:
                    fixture.requests.append({"method": "GET", "path": self.path,
                                             "headers": {k.lower(): v for k, v in self.headers.items()},
                                             "peer": self.client_address[0]})
                body = f"{fixture.marker}:{self.path}".encode()
                self.send_response(FIXTURE_STATUS)
                self.send_header("content-type", "text/plain")
                self.send_header("x-a6-fixture", fixture.marker)
                self.send_header("content-length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            do_POST = do_PUT = do_DELETE = do_GET

            def log_message(self, *a):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.port = self.server.server_address[1]
        self.url = f"http://127.0.0.1:{self.port}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def seen(self, run=None):
        with self.lock:
            return [r for r in self.requests if run is None or r["path"] == f"/probe/{run}"]

    def stop(self):
        self.server.shutdown()
        self.server.server_close()


def closed_loopback_url():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    return f"http://127.0.0.1:{port}"  # the socket is closed: nothing listens


# ---- the node ---------------------------------------------------------------------------------------------------------
class Node:
    def __init__(self, binary, scratch, port):
        self.binary, self.port, self.scratch = binary, port, scratch
        self.url = f"http://127.0.0.1:{port}"
        self.token = secrets.token_hex(16)
        self.data = os.path.join(scratch, "data")
        self.home = os.path.join(scratch, "home")  # empty: nothing global to find
        self.starts, self.proc = 0, None
        env = {k: v for k, v in os.environ.items()
               if not k.startswith(("NEOCLOUD_", "NEOC_", "LUA_")) and k != "LD_LIBRARY_PATH"}
        env.update(HOME=self.home, NEOCLOUD_API_TOKEN=self.token, NEOCLOUD_DATA_DIR=self.data,
                   NEOCLOUD_LISTEN=f"127.0.0.1:{port}")
        if "NEOCLOUD_POSTGRES_DIR" in os.environ:  # the server binaries are a per-machine cache, not state
            env["NEOCLOUD_POSTGRES_DIR"] = os.environ["NEOCLOUD_POSTGRES_DIR"]
        self.env = env

    def start(self):
        self.starts += 1
        os.makedirs(self.data, exist_ok=True)
        os.makedirs(self.home, exist_ok=True)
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

    def call(self, method, path, body=None, token=False, ctype="application/json"):
        data = None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode())
        req = urllib.request.Request(self.url + path, data=data, method=method)
        if data is not None:
            req.add_header("Content-Type", ctype)
        if token:
            req.add_header("Authorization", "Bearer " + self.token)
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                status, raw = r.status, r.read()
        except urllib.error.HTTPError as e:
            status, raw = e.code, e.read()
        try:
            return status, (json.loads(raw) if raw else None)
        except ValueError:
            return status, raw.decode("utf-8", "replace")

    def api(self, method, path, body=None, **kw):
        return self.call(method, path, body, token=True, **kw)

    def version(self):
        r = subprocess.run([self.binary, "--version"], capture_output=True, text=True, timeout=30)
        return (r.stdout + r.stderr).strip()


def port_free(port):
    with socket.socket() as s:
        return s.connect_ex(("127.0.0.1", port)) != 0


def find_key(value, key):
    """Every value stored under `key`, anywhere in a JSON document."""
    if isinstance(value, dict):
        for k, v in value.items():
            if k == key:
                yield v
            yield from find_key(v, key)
    elif isinstance(value, list):
        for v in value:
            yield from find_key(v, key)


def served_revision(node, app):
    status, body = node.api("GET", "/api/apps")
    expect(status == 200, "GET /api/apps", [status, body])
    apps = body["apps"] if isinstance(body, dict) else body
    if isinstance(apps, dict):
        rev = apps.get(app)
        return rev.get("revision") if isinstance(rev, dict) else rev
    for item in apps:
        if isinstance(item, dict) and item.get("app") == app:
            return item.get("revision") or item.get("active")
    return None


def deploy(node, app, archive):
    with open(archive, "rb") as f:
        data = f.read()
    status, body = node.api("POST", f"/api/apps/{app}/deployments", data, ctype="application/octet-stream")
    expect(status == 201 and isinstance(body, dict) and body.get("revision"),
           f"deploy {os.path.basename(archive)} as {app} (the node must admit the sealed .app.ntar)", [status, body])
    return body


def grant(node, app, modules):
    status, body = node.api("POST", f"/api/apps/{app}/grants", {"modules": modules, "by": "cli"})
    expect(status == 200, f"grant {modules} to {app}", [status, body])
    return body


def configure(node, app, fixture_url, dead_url):
    for name, value in (("HYPER_FIXTURE_URL", fixture_url), ("HYPER_DEAD_URL", dead_url)):
        status, body = node.api("PUT", f"/api/apps/{app}/secrets/{name}", {"value": value})
        expect(status in (200, 204), f"set secret {name} on {app}", [status, body])


def wait_for(fn, what, seconds=180):
    deadline, last = time.time() + seconds, None
    while time.time() < deadline:
        last = fn()
        if last[0]:
            return last[1]
        time.sleep(1)
    raise Fail(f"{what} did not happen in {seconds} s (last {last[1]})")


def wait_serving(node, app):
    wait_for(lambda: (lambda r: (r[0] == 200 and r[1] == "ok", r))(node.call("GET", f"/apps/{app}/health")),
             f"{app} serving /health")


def wait_configured(node, app):
    wait_for(lambda: (lambda r: (r[0] == 200 and isinstance(r[1], dict) and r[1].get("fixture") and r[1].get("dead"), r))(
        node.call("GET", f"/apps/{app}/config")), f"{app} reading its operator secrets")


def fetch(node, app, run, which="fixture"):
    return node.call("GET", f"/apps/{app}/fetch?run={run}&which={which}")


def read_archive(path):
    raw = open(path, "rb").read()
    if raw[:2] == b"\x1f\x8b":
        import gzip
        raw = gzip.decompress(raw)
    found = {"digest": sha256_bytes(raw), "bytes": len(raw), "files": {}}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:") as tar:
        for m in tar.getmembers():
            name = m.name[2:] if m.name.startswith("./") else m.name
            if m.isfile():
                data = tar.extractfile(m).read()
                if name == "ntar.json":
                    found["label"] = json.loads(data)
                else:
                    found["files"][name] = sha256_bytes(data)
    return found


def check_real_get(fixture, marker_run, reply):
    status, body = reply
    expect(status == 200 and isinstance(body, dict), "GET /fetch -> 200", [status, body])
    expect(body.get("status") == FIXTURE_STATUS, f"the fixture's status {FIXTURE_STATUS} came back through hyper", body)
    expect(fixture.marker in str(body.get("body")) and f"/probe/{marker_run}" in str(body.get("body")),
           "the fixture's unique marker and path are in the response body", body)
    expect(body.get("fixture") == fixture.marker, "the fixture's response header came back", body)
    seen = fixture.seen(marker_run)
    expect(len(seen) == 1 and seen[0]["method"] == "GET" and seen[0]["headers"].get("x-a6-run") == marker_run
           and seen[0]["peer"] == "127.0.0.1", "the fixture recorded exactly one real GET from this call", seen)
    return {"status": body["status"], "body": body["body"], "fixture_saw": seen[0]["path"]}


def sibling_denied(node, fixture, before):
    status, view = node.api("GET", f"/api/apps/{SIBLING}/grants")
    expect(status == 200 and "hyper" not in view["granted"] and "hyper" in view["pending"],
           "the sibling holds no hyper grant, and it is pending", view)
    health = node.call("GET", f"/apps/{SIBLING}/health")
    expect(health == (200, "ok"), "the sibling's control route is live", health)
    status, body = fetch(node, SIBLING, "denied")
    # the raw error string, not json.dumps of the body (which escapes the quotes around "hyper")
    err = body.get("error") if isinstance(body, dict) else None
    expect(status == 403 and body.get("denied") is True and isinstance(err, str)
           and 'permission denied for module "hyper"' in err and f"isn't granted to {SIBLING}" in err,
           "the sibling's call is refused by the grant check (not by a library that failed to load)", [status, body])
    expect(len(fixture.seen()) == before and not fixture.seen("denied"), "the fixture saw no request for the sibling",
           fixture.seen())
    return {"health": health[0], "status": status, "denial": body.get("error")}


def run(args):
    report = {"app": os.path.abspath(args.app), "steps": [], "scratch": args.scratch, "port": args.port}
    started = time.time()
    node = Node(args.binary, args.scratch, args.port)
    fixture = Fixture()
    dead = closed_loopback_url()
    report["fixture"] = {"url": fixture.url, "marker": fixture.marker, "dead_url": dead}
    state = {}

    def step(n, title, fn):
        row = {"step": n, "title": title}
        try:
            row["detail"] = fn()
            row["outcome"] = "pass"
        except Fail as e:
            row.update(outcome="FAIL", detail=str(e))
        except Exception as e:  # recorded, not hidden
            row.update(outcome="ERROR", detail=f"{type(e).__name__}: {e}")
        report["steps"].append(row)
        print(f"{row['outcome']:<5} {n} {title}: {json.dumps(row['detail'], default=str)[:300]}", flush=True)
        return row["outcome"] == "pass"

    def s0():
        stray = []
        for d in LIB_DIRS:
            for base, _, names in os.walk(d) if os.path.isdir(d) else []:
                stray += [os.path.join(base, n) for n in names
                          if n.lower() in ("hyper.so", "libhyper.so", "hyper.dylib") or n.lower().startswith("libneoc_vm_vnd_hyper")]
        expect(not stray, "a hyper library is installed globally", stray)
        expect(not any(k.startswith(("LUA_", "NEOC_")) for k in node.env), "the node env has no LUA_*/NEOC_*", sorted(node.env))
        return {"home": node.home, "searched": LIB_DIRS, "lua_cpath": None}

    def s1():
        found = read_archive(args.app)
        label = found.get("label")
        expect(label is not None, "the archive has ntar.json", sorted(found["files"]))
        expect(label.get("name") == APP and label.get("target") == "linux_x64" and label.get("entry") == "main.luau",
               "label name/target/entry", label)
        expect("hyper" in label.get("allow", []), "label allow names hyper", label.get("allow"))
        expect(NATIVE in found["files"] and found["files"][NATIVE] == args.module_sha.lower(),
               "native/hyper.so SHA-256 is the released artifact's", found["files"].get(NATIVE))
        expect(label["files"].get(NATIVE) == found["files"][NATIVE], "the label's digest of the library matches its bytes", label["files"])
        expect(label["files"] == found["files"], "every file matches the label", [label["files"], found["files"]])
        report.update(app_sha256=found["digest"], app_bytes=found["bytes"], module_sha256=found["files"][NATIVE], label=label)
        return {"app_sha256": found["digest"], "module_sha256": found["files"][NATIVE], "name": label["name"],
                "version": label["version"], "target": label["target"], "runtime": label["runtime"], "abi": label["abi"]}

    def s2():
        report["neocloud"] = node.version()
        node.start()
        deployed = deploy(node, APP, args.app)
        pending = deployed.get("pending", [])
        expect(sorted(pending) == sorted(DECLARED), "the deploy leaves exactly the declared modules pending", deployed)
        report["deploy_revision"], state["deploy_body"] = deployed["revision"], deployed
        return {"revision": deployed["revision"], "pending": pending}

    def s3():
        configure(node, APP, fixture.url, dead)
        view = grant(node, APP, DECLARED)
        expect(sorted(view["granted"]) == sorted(DECLARED) and not view["pending"], "all granted, none pending", view)
        wait_serving(node, APP)
        wait_configured(node, APP)
        report["grants"] = sorted(view["granted"])
        return {"granted": report["grants"]}

    def s4():
        out = check_real_get(fixture, "r1", fetch(node, APP, "r1"))
        state["after_first"] = len(fixture.seen())
        return out

    def s5():
        status, body = fetch(node, APP, "r2", "dead")
        expect(status == 502 and isinstance(body, dict) and body.get("error") is True and body.get("kind"),
               "a typed error from the closed loopback port", [status, body])
        expect(len(fixture.seen()) == state["after_first"], "the fixture saw nothing more", fixture.seen())
        return {"kind": body["kind"], "message": body.get("message")}

    def digest_record(base_digest):
        """What the node says of the archive it holds. Each control route is read; a `digest` key, or the archive's
        SHA-256 appearing anywhere in an answer, counts as the node exposing it. Absence is recorded, not failed."""
        routes = [f"/api/apps/{APP}", f"/api/apps/{APP}/deployments", f"/api/apps/{APP}/revisions", "/api/apps"]
        answers = {"deploy": state["deploy_body"]}
        for route in routes:
            status, body = node.api("GET", route)
            answers[route] = {"status": status, "body": body}
        mine = [d for d in find_key(list(answers.values()), "digest") if isinstance(d, str)]
        in_text = sorted(k for k, v in answers.items() if base_digest in json.dumps(v, default=str))
        if mine:
            expect(all(d == base_digest for d in mine), "the node's recorded digest is the archive's", mine)
        return {"node_exposes_digest": bool(mine) or bool(in_text), "digests": sorted(set(mine)),
                "archive_sha_found_in": in_text, "routes_read": {r: answers[r]["status"] for r in routes}}

    def s6():
        report["served_revision"] = served_revision(node, APP)
        expect(report["served_revision"] == report["deploy_revision"], "the served revision is the deployed one",
               [report["served_revision"], report["deploy_revision"]])
        report["node_digest_record"] = digest_record(report["app_sha256"])
        return {"revision": report["served_revision"], **report["node_digest_record"]}

    def s7():
        deployed = deploy(node, SIBLING, args.app)
        report["sibling_revision"] = deployed["revision"]
        configure(node, SIBLING, fixture.url, dead)
        view = grant(node, SIBLING, [m for m in DECLARED if m != "hyper"])
        expect(view["pending"] == ["hyper"], "only hyper is pending on the sibling", view)
        wait_serving(node, SIBLING)
        wait_configured(node, SIBLING)
        return sibling_denied(node, fixture, state["after_first"])

    def s8():
        node.stop()
        node.start()  # same data directory, no deploy
        wait_serving(node, APP)
        wait_serving(node, SIBLING)
        revision = served_revision(node, APP)
        expect(revision == report["served_revision"], "the same revision is served after the restart", [revision, report["served_revision"]])
        expect(served_revision(node, SIBLING) == report["sibling_revision"], "the sibling keeps its revision")
        digest = digest_record(report["app_sha256"])
        wait_configured(node, APP)
        again = check_real_get(fixture, "r3", fetch(node, APP, "r3"))
        wait_configured(node, SIBLING)
        denied = sibling_denied(node, fixture, state["after_first"] + 1)
        report["served_revision_after_restart"] = revision
        return {"revision": revision, **digest, "get_after_restart": again, "sibling": denied}

    ok = True
    for n, title, fn in ((0, "no globally installed hyper library", s0), (1, "read the archive: label, library and app SHA-256", s1),
                         (2, "fresh node: admit the sealed .app.ntar", s2),
                         (3, "operator secrets and grants", s3), (4, "hyper.get reaches the loopback fixture (real GET, marker, 203)", s4),
                         (5, "typed error against a closed loopback port", s5), (6, "served revision and the node's record of the digest", s6),
                         (7, "fresh sibling without the hyper grant: live control route, denied call, no upstream request", s7),
                         (8, "restart, same digest and revision, GET works again, sibling still denied", s8)):
        ok = ok and step(n, title, fn)
    node.stop()
    fixture.stop()
    report["fixture_requests"] = fixture.requests
    report["passed"] = ok and all(r["outcome"] == "pass" for r in report["steps"])
    blocked = next((r for r in report["steps"] if r["outcome"] != "pass"), None)
    report["blocked_at"] = None if report["passed"] else {"step": blocked["step"], "title": blocked["title"], "detail": blocked["detail"]}
    report["elapsed_s"] = round(time.time() - started, 1)
    return report


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--app", required=True, help="the built .app.ntar (or .app.ntar.gz)")
    ap.add_argument("--binary", required=True, help="the neocloud binary")
    ap.add_argument("--module-sha", required=True, help="the SHA-256 of the released Hyper library (native/hyper.so)")
    ap.add_argument("--scratch", required=True, help=f"a new directory named {SCRATCH_PREFIX}<something>")
    ap.add_argument("--port", type=int, default=18148)
    ap.add_argument("--report")
    a = ap.parse_args()
    scratch = os.path.abspath(a.scratch)
    if not scratch.startswith(SCRATCH_PREFIX) or os.path.exists(scratch):
        ap.error(f"--scratch must be a new path under {SCRATCH_PREFIX}*")
    if not os.path.isfile(a.app):
        ap.error(f"--app {a.app} is not a file")
    if not port_free(a.port):
        ap.error(f"port {a.port} is already in use: this run needs a node of its own")
    a.scratch = scratch
    os.makedirs(scratch)
    report = run(a)
    path = a.report or os.path.join(scratch, "report.json")
    with open(path, "w") as f:
        json.dump(report, f, indent=2, sort_keys=True, default=str)
    print("PASSED" if report["passed"] else f"NOT PASSED: blocked at {report['blocked_at']['step']}: {report['blocked_at']['title']}")
    print("report:", path)
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
