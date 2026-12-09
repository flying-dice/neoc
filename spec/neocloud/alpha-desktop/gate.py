#!/usr/bin/env python3
"""Alpha A7 whole-desktop gate: ONE fresh NeoCloud node, the desktop first, every planned app revision, then a second fresh state.

    python3 -I gate.py run --root /tmp/neoc-alpha-alpha-desktop-<unique> --binary NEOCLOUD --neoc NEOC --port 18177 \
        --hyper-release TAR.GZ --hyper-sha HEX [--pinned DIR] [--template-cache DIR] [--host-cache DIR] [--pages-cache DIR] \
        [--instances 2] [--port-wait SECONDS] [--report FILE]

This is glue, not a new harness. Every slice keeps its own builder, patches, pins and service probes, and this file imports
them by path (spec/neocloud/a7-collection, a7-access, a7-host, a7-pages, a7-containers-provider, a6-skills, a6-hyper) and
points their node helper at the ONE node started here (`adopt`): they drive the same HTTP/CLI paths, with the node's
credentials, but do not start or stop a node of their own. What the slices did on a node of their own (fresh-state, an exact
inventory of the apps, an exact launcher set, restart) is re-done here over the whole set, not copied from them.

Per instance (a new directory, a new data directory, new random credentials, the same port):

  1  build      every archive from its pins: public releases by SHA-256, the explicit patches, the sealed apps through the
                production `neoc build` (twice, identical bytes), the Hyper release SHA-256 given on the command line
  2  fresh      nothing listens on the port, the data directory does not exist, /api/apps is empty, `neocloud apps` is empty
  3  deploy     the desktop (`apps`) first and the registry is empty; then every planned app, with the grants each slice's
                own flow uses (declared grants for the plain archives; explicit grants for the sealed ones)
  4  service    each app's primary operation, through the slice's own probe
  5  launcher   the desktop registry equals exactly the expected launchers, and each URL opens at its deployed revision
  6  assets     every local script/stylesheet of every page is served byte-identical to the deployed tree
  7  restart    stop and start on the same data: same apps, same revisions, same registry, each app's data reads back
  8  hygiene    no synthetic credential (nor its digest, nor the control token) in the node log, the app logs, the registry,
                the secret listings, the HTTP/CLI traffic of the run or the report

Rows are the REQUIRED A7 operations: a row is `pass`, `fail`, `error` or `blocked` (an input that could not be built or a
step that was not reached because an earlier required step failed). Anything other than `pass` in a required row fails the
gate. What the plan does not require (native provider variants, broader egress modes, service mutation, streaming
transports, other host backends, Docker build/lifecycle, Linux systemd on a host without it) is reported separately as
`capabilities`, each `available`, `unavailable`, `not-offered` or `not-run`, and never changes the exit status.

Status: `running` in every interim checkpoint (with the current step and `started`/`completed` events), then `pass` or `fail`.
Exit status: 0 only when every required row passed in every instance, the instances agree on archive digests, revisions,
grants and outcomes, have different data seeds and PostgreSQL system identifiers, and the candidate binaries are unchanged;
1 otherwise; 2 for a usage error.

Standard library only. Linux only. Everything the gate talks to is on 127.0.0.1 except downloads of public release assets
that a --cache directory does not already hold (each is verified against its pinned SHA-256 either way). Docker is used
only for containers this gate (through the Pages and Containers providers) labels as its own.
"""
import argparse, glob, hashlib, importlib.util, json, os, re, secrets, shutil, signal, socket, subprocess, sys, tempfile
import time, types, urllib.error, urllib.request

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
LIVE_SPEC = os.path.dirname(HERE)  # spec/neocloud, as it is on disk (other workers are still editing it)
SPEC = LIVE_SPEC  # where the slices are imported from: replaced by a coherent snapshot at the start of a run
SLICES = {
    "collect": "a7-collection/collect.py", "access": "a7-access/access.py", "host": "a7-host/host.py",
    "hyper_pages": "a7-pages/hyper_pages.py", "cport": "a7-containers-provider/port.py",
    "skills_port": "a6-skills/port.py", "skills_acc": "a6-skills/acceptance.py",
    "hyper_build": "a6-hyper/build.py", "hyper_acc": "a6-hyper/acceptance.py",
    "cprov": "a7-containers-provider/provider.py",
}
CONTAINERS_SCOPE_LABEL = "neoc.containers.scope"
# the Alpine image the Containers probes use: already local, by digest, never pulled
ALPINE = "alpine@sha256:6baf43584bcb78f2e5847d1de515f23499913ac9f12bdf834811a3145eb11ca1"
RUN_LABEL = "alpha-desktop.run"  # every container this gate creates carries it with this instance's own value
CAP_NAMES = {"a provider as a granted native module": "native-host-provider-in-sandbox", "an egress policy": "http-egress-policy",
             "service registration": "service-mutation-and-limits", "WebSocket": "terminal-streaming-transport",
             "macOS and Windows": "macos-windows-host-provider"}
PAGES_LAUNCHER = {"title": "Pages", "url": "/apps/pages/index.html"}  # required: the exact URL the Pages app registers


class Blocked(Exception):
    """A capability or input that is missing. Reported as `blocked`, never as a pass."""


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def sha256_text(text):
    return hashlib.sha256(text.encode()).hexdigest()


def expect(cond, what, got=None):
    if not cond:
        raise AssertionError(f"{what}: got {json.dumps(got, default=str)[:600]}")


def tool_line(*argv):
    try:
        r = subprocess.run(argv, capture_output=True, text=True, timeout=30)
        return ((r.stdout or r.stderr).strip().splitlines() or [f"exit {r.returncode}"])[0]
    except (OSError, subprocess.TimeoutExpired) as e:
        return f"unavailable: {type(e).__name__}"


def port_open(port):
    with socket.socket() as s:
        s.settimeout(1)
        return s.connect_ex(("127.0.0.1", port)) == 0


def port_owner(port):
    return tool_line("sh", "-c", f"ss -ltnp 2>/dev/null | grep ':{port} ' | head -1") or "unknown"


# -- the slices, imported by path -------------------------------------------------------------------------------------------


class Slices:
    """Each harness is imported on first use, so one that is mid-edit or broken blocks only its own apps."""

    def __init__(self):
        self.loaded, self.errors = {}, {}

    def __getitem__(self, name):
        if name in self.errors:
            raise Blocked(f"slice {name} could not be imported: {self.errors[name]}")
        if name not in self.loaded:
            path = os.path.join(SPEC, SLICES[name])
            try:
                spec = importlib.util.spec_from_file_location("alpha_slice_" + name, path)
                mod = importlib.util.module_from_spec(spec)
                spec.loader.exec_module(mod)
            except BaseException as e:  # SystemExit included: a harness's own top-level check
                self.errors[name] = f"{type(e).__name__}: {e}"
                raise Blocked(f"slice {name} could not be imported: {self.errors[name]}")
            self.loaded[name] = mod
        return self.loaded[name]

    INPUT_DIRS = ["a7-collection", "a7-access", "a7-host", "a7-pages", "a7-containers-provider", "a6-skills", "a6-hyper", "alpha-desktop"]

    def input_files(self, root=None):
        """Every input file of every slice (code, pins, patches, overlays, sealed config) by SHA-256: the gate's inputs are
        other workers' directories, so a change between two instances must be seen, not assumed away."""
        root = root or SPEC
        out = {}
        for d in self.INPUT_DIRS:
            for base, dirs, files in os.walk(os.path.join(root, d)):
                dirs[:] = [x for x in dirs if x != "__pycache__"]
                for n in files:
                    if n.endswith(".pyc"):
                        continue
                    full = os.path.join(base, n)
                    out[os.path.relpath(full, root).replace(os.sep, "/")] = sha256_file(full)
        return dict(sorted(out.items()))

    def digests(self):
        out = {}
        for name, rel in SLICES.items():
            p = os.path.join(SPEC, rel)
            out[rel] = sha256_file(p) if os.path.isfile(p) else None
        for extra in ("a7-pages/pages.py", "a7-pages/provider.py", "a7-host/provider/host_provider.py", "a7-containers-provider/provider.py"):
            p = os.path.join(SPEC, extra)
            out[extra] = sha256_file(p) if os.path.isfile(p) else None
        out["alpha-desktop/gate.py"] = sha256_file(os.path.join(HERE, "gate.py"))
        return out


# -- the one node ----------------------------------------------------------------------------------------------------------


class SharedNode:
    """The one node of an instance: a production `neocloud serve` with an empty HOME, a protected TMPDIR, no LUA_*/NEOC_*
    variables, a new data directory, loopback only and a random control token that lives in memory and the child's
    environment."""

    def __init__(self, binary, state, port):
        self.binary, self.port, self.state = binary, port, state
        self.url = f"http://127.0.0.1:{port}"
        self.token = secrets.token_hex(16)
        self.data, self.home, self.tmp = (os.path.join(state, d) for d in ("data", "home", "tmp"))
        self.log_path = os.path.join(state, "node.log")
        env = {k: v for k, v in os.environ.items() if not k.startswith(("NEOCLOUD_", "NEOC_", "LUA_")) and k != "LD_LIBRARY_PATH"}
        env.update(HOME=self.home, TMPDIR=self.tmp, NEOCLOUD_API_TOKEN=self.token, NEOCLOUD_DATA_DIR=self.data,
                   NEOCLOUD_LISTEN=f"127.0.0.1:{port}")
        if "NEOCLOUD_POSTGRES_DIR" in os.environ:
            env["NEOCLOUD_POSTGRES_DIR"] = os.environ["NEOCLOUD_POSTGRES_DIR"]
        self.env, self.proc, self.starts, self.seen, self.commands = env, None, 0, [], []

    def start(self):
        self.starts += 1
        first = self.starts == 1
        if first:
            if os.path.exists(self.data):
                raise SystemExit(f"{self.data} exists: this is not a fresh state")
            if port_open(self.port):
                raise SystemExit(f"127.0.0.1:{self.port} already accepts connections ({port_owner(self.port)}): not our node")
        for d in (self.data, self.home, self.tmp):
            os.makedirs(d, exist_ok=not first)
            os.chmod(d, 0o700)
        self.commands.append(f"{self.binary} serve  # start {self.starts}; NEOCLOUD_LISTEN=127.0.0.1:{self.port} NEOCLOUD_DATA_DIR={self.data} "
                             "NEOCLOUD_API_TOKEN=<random, in memory> HOME=<empty> TMPDIR=<0700>")
        self.log = open(self.log_path, "a")
        self.proc = subprocess.Popen([self.binary, "serve"], env=self.env, stdout=self.log, stderr=subprocess.STDOUT)
        deadline = time.time() + 240
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise SystemExit(f"node exited early ({self.proc.returncode}); see {self.log_path}")
            try:
                if self.call("GET", "/api/healthz")[0] == 200:
                    return
            except (urllib.error.URLError, ConnectionError, OSError):
                pass
            time.sleep(0.5)
        raise SystemExit("node did not become healthy in 240 s")

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(30)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        if getattr(self, "log", None) and not self.log.closed:
            self.log.close()

    def restart(self):
        self.stop()
        self.start()

    def request(self, method, path, body=None, control=False, ctype="application/json", bearer=None):
        data = None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode())
        req = urllib.request.Request(self.url + path, data=data, method=method)
        if data is not None:
            req.add_header("Content-Type", ctype)
        if control:
            req.add_header("Authorization", "Bearer " + self.token)
        elif bearer:
            req.add_header("Authorization", bearer)
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                status, raw, headers = r.status, r.read(), {k.lower(): v for k, v in r.headers.items()}
        except urllib.error.HTTPError as e:
            status, raw, headers = e.code, e.read(), {k.lower(): v for k, v in e.headers.items()}
        self.seen.append(raw.decode("utf-8", "replace"))
        try:
            return status, (json.loads(raw) if raw else None), headers
        except ValueError:
            return status, raw.decode("utf-8", "replace"), headers

    def call(self, method, path, body=None, **kw):
        return self.request(method, path, body, **kw)[:2]

    def api(self, method, path, body=None, **kw):
        return self.call(method, path, body, control=True, **kw)

    def cli(self, *args, stdin=None):
        env = dict(self.env, NEOCLOUD_URL=self.url, NEOCLOUD_TOKEN=self.token)
        self.commands.append(f"neocloud {' '.join(args)}  # NEOCLOUD_URL={self.url} NEOCLOUD_TOKEN=<random, in memory>")
        r = subprocess.run([self.binary, *args], env=env, capture_output=True, text=True, timeout=300, input=stdin,
                           stdin=None if stdin is not None else subprocess.DEVNULL)
        out = (r.stdout + r.stderr).strip()
        self.seen.append(out)
        return r.returncode, out

    def apps(self):
        s, b = self.api("GET", "/api/apps")
        expect(s == 200 and isinstance(b, dict) and "apps" in b, "GET /api/apps", [s, b])
        apps = b["apps"]
        if isinstance(apps, dict):
            return {k: (v if isinstance(v, str) else v.get("revision")) for k, v in apps.items()}
        return {a.get("app") or a.get("name"): a.get("revision") or a.get("active_revision") for a in apps}


def adopt(cls, shared):
    """A slice's own node helper, pointed at the shared node: same URL, token, data directory, environment and log; its
    `start`/`stop` act on the shared node, and it keeps its own `seen` list for the credential scan."""
    sub = type("Adopted" + cls.__name__, (cls,), {
        "start": lambda self: shared.start(), "stop": lambda self: shared.stop(),
        "proc": property(lambda self: shared.proc), "log": property(lambda self: shared.log)})
    obj = sub.__new__(sub)
    obj.__dict__.update(binary=shared.binary, port=shared.port, url=shared.url, token=shared.token, data=shared.data,
                        home=shared.home, tmp=shared.tmp, log_path=shared.log_path, env=shared.env, scratch=shared.state,
                        state=shared.state, seen=[], starts=0, logs=[], commands=shared.commands)
    return obj


# -- one instance ------------------------------------------------------------------------------------------------------------

COLLECT_APPS = ["calculator", "notes", "notebooks", "projects", "todos", "keychain", "telemetry", "a7-template-app"]
ACCESS_APPS = ["agents", "dns"]
HOST_APPS = ["processes", "services", "terminal"]
SEALED_APPS = ["skills", "hyper-probe", "pages", "containers"]
PLANNED = ["apps"] + COLLECT_APPS + ACCESS_APPS + HOST_APPS + SEALED_APPS
REQUIRED_STEPS = ("build", "deploy", "service", "assets", "restart")  # per planned app; `launcher` is global and per registering app
# apps with no page of their own to fetch assets from (the others are fetched; a page with no local script says so)
NO_ASSETS = {"hyper-probe", "pages"}


class Instance:
    def __init__(self, gate, index):
        self.g, self.index, self.S = gate, index, gate.slices
        self.dir = tempfile.mkdtemp(prefix=f"instance-{index}-", dir=gate.root)
        self.rows, self.t0, self.load0 = [], time.time(), list(os.getloadavg())
        self.inputs0 = gate.snapshot_files
        self.node = SharedNode(gate.binary, os.path.join(self.dir, "state"), gate.port)
        os.makedirs(self.node.state, mode=0o700)
        self.build = {}  # slice -> record
        self.archives = {}  # app -> {path, sha256}
        self.trees = {}  # app -> deployed tree (for the asset check)
        self.revisions, self.grants = {}, {}
        self.launchers = {}  # app -> {title, url} expected in the registry
        self.state = {}  # per-slice live objects for the restart rows
        self.secrets = {}  # label -> synthetic credential, for the hygiene scan
        self.fixtures = []  # things to stop at the end
        self.provider_logs = []
        self.seed = secrets.token_hex(16)  # this instance's own data seed: names, scopes and tags derive from it, never from a constant
        self.caps, self.events = [], []
        self.run_label = self.seed[:16]
        self.started, self.completed = now(), None
        self.launchers["pages"] = dict(PAGES_LAUNCHER)  # required whether or not the build worked

    def partial(self):
        return {"index": self.index, "dir": self.dir, "started": self.started, "elapsed_s": round(time.time() - self.t0, 1),
                "seed": self.seed, "rows": self.rows, "capabilities": self.caps, "events": self.events, "docker": getattr(self, "container_evidence", None),
                "revisions": self.revisions}

    # rows
    def row(self, app, step, outcome, detail):
        r = {"app": app, "step": step, "outcome": outcome, "detail": str(detail)}
        self.rows.append(r)
        print(f"{outcome:<7} {app:<16} {step:<14} {r['detail'][:230]}", flush=True)
        self.g.checkpoint(self)
        return outcome == "pass"

    def cap(self, name, status, detail, evidence=None):
        """A capability the plan does not require: reported, never exit-blocking."""
        c = {"name": name, "status": status, "detail": str(detail)}
        if evidence:
            c["evidence"] = evidence
        self.caps.append(c)
        print(f"cap     {name[:40]:<40} {status:<12} {c['detail'][:150]}", flush=True)

    def rec(self, app, step, fn, *args):
        self.events.append({"t": now(), "event": "started", "app": app, "step": step})
        self.g.checkpoint(self)
        try:
            ok = self.row(app, step, "pass", fn(*args))
        except Blocked as e:
            ok = self.row(app, step, "blocked", e)
        except (AssertionError, SystemExit) as e:
            ok = self.row(app, step, "fail", e)
        except Exception as e:
            if type(e).__name__ == "Blocked":  # a slice's own Blocked
                ok = self.row(app, step, "blocked", e)
            else:
                ok = self.row(app, step, "error", f"{type(e).__name__}: {e}")
        self.events.append({"t": now(), "event": "completed", "app": app, "step": step, "outcome": self.rows[-1]["outcome"]})
        return ok

    def blocked(self, apps, why, steps=("deploy", "service", "assets", "restart")):
        for app in apps:
            for step in steps:
                self.row(app, step, "blocked", why)

    # -- 1 build
    def attempt_build(self, name, apps, fn):
        try:
            rec = fn()
            self.build[name] = {"ok": True, **(rec or {})}
            for app in apps:
                self.row(app, "build", "pass", f"{name}: {self.build[name].get('note', 'built')}")
        except Blocked as e:
            self.build[name] = {"ok": False, "error": str(e)}
            for app in apps:
                self.row(app, "build", "blocked", e)
        except (Exception, SystemExit) as e:
            self.build[name] = {"ok": False, "error": f"{type(e).__name__}: {e}"}
            for app in apps:
                self.row(app, "build", "fail", f"{name}: {type(e).__name__}: {e}")
        if not self.build[name]["ok"]:
            self.blocked(apps, f"blocked: the {name} archives could not be built ({self.build[name]['error'][:200]})", ("deploy", "service", "assets", "restart"))

    def put(self, app, path):
        self.archives[app] = {"path": path, "sha256": sha256_file(path)}

    def build_all(self):
        g, S, d = self.g, self.S, self.dir

        def collect():
            C = S["collect"]
            caches = [c for c in (g.pinned, g.template_cache) if c]
            records, trees = C.build(os.path.join(d, "collect"), caches)
            dist = os.path.join(d, "collect", "dist")
            for app in ["apps"] + COLLECT_APPS:
                self.put(app, os.path.join(dist, records[app]["deploy_as"]))
                self.trees[app] = trees[app]
            self.collect_records = records
            for p in C.PINS["slice"]:
                if p["launcher"] and p["app"] != "containers":  # containers is the sealed provider revision below
                    self.launchers[p["app"]] = dict(p["launcher"])
            self.controls = [(c, os.path.join(dist, c["deploy_as"])) for c in C.PINS["controls"]]
            return {"note": f"{len(records)} archives from pins and patches", "records": records}
        self.attempt_build("collect", ["apps"] + COLLECT_APPS, collect)

        def access():
            A = S["access"]
            os.makedirs(os.path.join(d, "access"))
            digests = A.build(os.path.join(d, "access"), g.pinned)
            for pin in A.PINS["slice"]:
                if pin["app"] in ACCESS_APPS:
                    self.put(pin["app"], os.path.join(d, "access", "dist", pin["deploy_as"]))
                    self.trees[pin["app"]] = os.path.join(d, "access", "src", pin["app"])
                    self.launchers[pin["app"]] = dict(pin["launcher"])
            self.access_controls = [(c, os.path.join(d, "access", "dist", c["deploy_as"])) for c in A.PINS["controls"]]
            return {"note": "agents and dns from pinned releases plus patches", "records": digests}
        self.attempt_build("access", ACCESS_APPS, access)

        def host():
            H = S["host"]
            os.makedirs(os.path.join(d, "host"))
            digests = H.build(os.path.join(d, "host"), g.host_cache)
            for pin in H.PINS["apps"]:
                self.put(pin["app"], os.path.join(d, "host", "dist", pin["deploy_as"]))
                self.trees[pin["app"]] = os.path.join(d, "host", "src", pin["app"])
                self.launchers[pin["app"]] = dict(pin["launcher"])
            return {"note": "processes, services and terminal revisions over the pinned sources", "records": digests}
        self.attempt_build("host", HOST_APPS, host)

        def seal(neoc, project, out, extra=()):
            built = []
            for n in (1, 2):
                dist = f"{out}-{n}"
                r = subprocess.run([neoc, "build", "--project", project, "--target", "linux_x64", "--out", dist, *extra],
                                   capture_output=True, text=True)
                if r.returncode != 0:
                    raise SystemExit(f"neoc build failed ({r.returncode}): {(r.stdout + r.stderr)[-400:]}")
                archives = [f for f in os.listdir(dist) if f.endswith(".app.ntar")]
                expect(len(archives) == 1, "one .app.ntar", archives)
                built.append(os.path.join(dist, archives[0]))
            expect(sha256_file(built[0]) == sha256_file(built[1]), "two builds give identical bytes", [sha256_file(p) for p in built])
            return built[0]

        def skills():
            P = S["skills_port"]
            tar = self.pin_file("skills-0.1.0-rc.1.tar.gz")
            info = P.build(os.path.join(d, "skills-port"), tar)
            project = os.path.join(d, "skills-port", "skills")
            archive = seal(g.neoc, project, os.path.join(d, "skills-dist"))
            self.put("skills", archive)
            self.trees["skills"] = project
            self.skills_info = info
            self.skills_launcher = S["skills_acc"].LAUNCHER
            self.launchers["skills"] = {"title": self.skills_launcher["title"], "url": self.skills_launcher["url"]}
            return {"note": "skills sealed (built-in @neoc/yaml, no native library)", "info": {"tree_sha256": info["tree_sha256"]}}
        self.attempt_build("skills", ["skills"], skills)

        def hyper():
            HB = S["hyper_build"]
            ns = types.SimpleNamespace(release=g.hyper_release, sha256=g.hyper_sha, out=os.path.join(d, "hyper-project"), abi=HB.ABI)
            HB.project(ns)
            info = json.load(open(os.path.join(d, "hyper-project", "project.json")))
            project = os.path.join(d, "hyper-project", "hyper-probe")
            archive = seal(g.neoc, project, os.path.join(d, "hyper-dist"), ("--sha256", f"linux_x64:native/hyper.so={info['module_sha256']}"))
            self.put("hyper-probe", archive)
            self.hyper_module_sha = info["module_sha256"]
            return {"note": f"hyper-probe sealed with native/hyper.so {self.hyper_module_sha[:16]}", "info": {"module_sha256": self.hyper_module_sha}}
        self.attempt_build("hyper-probe", ["hyper-probe"], hyper)

        def pages():
            HP = S["hyper_pages"]
            os.makedirs(os.path.join(d, "pages"), mode=0o700)
            info = HP.build(os.path.join(d, "pages"), g.neoc, g.hyper_release, g.hyper_sha, g.pages_cache)
            self.put("pages", info["archive"])
            self.pages_info = info
            return {"note": f"pages sealed with its own hyper library {info['library_sha256'][:16]}", "info": {"library_sha256": info["library_sha256"]}}
        self.attempt_build("pages", ["pages"], pages)

        def containers():
            CP = S["cport"]
            tar = self.pin_file("containers-0.1.0-recipe-preview.1.tar.gz")
            info = CP.build(os.path.join(d, "containers-port"), tar, g.hyper_release, g.hyper_sha, g.neoc)
            self.put("containers", info["app"])
            self.trees["containers"] = os.path.join(d, "containers-port", "containers")
            self.containers_info = info
            self.launchers["containers"] = dict(S["collect"].PINS["slice"][[p["app"] for p in S["collect"].PINS["slice"]].index("containers")]["launcher"])
            return {"note": "containers sealed with its own hyper library", "info": {"tree_sha256": info["tree_sha256"]}}
        self.attempt_build("containers", ["containers"], containers)

    def pin_file(self, name):
        for base in (self.g.pinned,):
            if base and os.path.isfile(os.path.join(base, name)):
                return os.path.join(base, name)
        raise Blocked(f"{name} is not in --pinned ({self.g.pinned}); fetch the public release asset and verify its pinned SHA-256")

    # -- 2 fresh
    def fresh(self):
        n = self.node
        expect(not port_open(self.g.port), f"port {self.g.port} has no listener", port_owner(self.g.port))
        expect(not os.path.exists(n.data), "the data directory does not exist yet", n.data)
        n.start()
        expect(n.apps() == {}, "/api/apps is empty", n.apps())
        code, listing = n.cli("apps")
        expect(code == 0 and listing.startswith("no apps yet"), "`neocloud apps` says there are no apps yet", listing)
        s, projects = n.api("GET", "/api/projects")
        expect(s == 200 and projects.get("projects") == [], "no projects", projects)
        for app in ("apps", "calculator", "skills", "pages", "hyper-probe"):
            expect(n.call("GET", f"/apps/{app}/")[0] == 404, f"/apps/{app}/ does not exist yet")
        pg = glob.glob(os.path.join(n.data, "postgres", "**", "PG_VERSION"), recursive=True)
        return (f"new data dir {n.data}, port {self.g.port} had no listener, /api/apps empty, `neocloud apps` empty; "
                f"embedded PostgreSQL {[open(p).read().strip() for p in pg]}")

    # -- 3 deploy
    def deploy_cli(self, app, declared=None):
        n = self.node
        code, out = n.cli("deploy", self.archives[app]["path"], "--grant-declared")
        expect(code == 0 and "skipped" not in out, f"deploy {app} --grant-declared (a skipped file is a failure)", out)
        m = re.search(r"is live as ([0-9a-f]+)", out)
        expect(m, "deploy output names the live revision", out)
        s, g = n.api("GET", f"/api/apps/{app}/grants")
        expect(s == 200, "GET grants", [s, g])
        declared_now, granted, pending = sorted(g.get("declared", [])), sorted(g.get("granted", [])), sorted(g.get("pending", []))
        if declared is not None:
            expect(declared_now == sorted(declared), "declared equals the manifest apis", [declared_now, sorted(declared)])
        expect(granted == declared_now and not pending, "granted equals declared, nothing pending", g)
        self.revisions[app], self.grants[app] = m.group(1), {"declared": declared_now, "granted": granted, "pending": pending}
        s, deps = n.api("GET", f"/api/apps/{app}/deployments")
        return f"live as {m.group(1)}; declared={declared_now} granted={granted} pending={pending}"

    def deploy_sealed(self, app, name=None):
        """The sealed archive through the control API as the operator's client does; grants are the operator's next step."""
        name = name or app
        with open(self.archives[app]["path"], "rb") as f:
            data = f.read()
        s, b = self.node.api("POST", f"/api/apps/{name}/deployments", data, ctype="application/octet-stream")
        expect(s == 201 and isinstance(b, dict) and b.get("revision"), f"deploy the sealed archive as {name}", [s, b])
        return b

    def grant(self, name, modules):
        s, b = self.node.api("POST", f"/api/apps/{name}/grants", {"modules": modules, "by": "cli"})
        expect(s == 200, f"grant {modules} to {name}", [s, b])
        return b

    def record_grants(self, name):
        s, g = self.node.api("GET", f"/api/apps/{name}/grants")
        expect(s == 200, "GET grants", [s, g])
        self.grants[name] = {k: sorted(g.get(k, [])) for k in ("declared", "granted", "pending")}
        return g

    def deploy_all(self):
        n = self.node
        # the desktop first
        if "apps" in self.archives and self.rec("apps", "deploy", self.deploy_cli, "apps", self.collect_records["apps"]["manifest_apis"]):
            def empty():
                expect(n.apps() == {"apps": self.revisions["apps"]}, "only the desktop is installed", n.apps())
                s, reg = n.call("GET", "/apps/apps/api/apps")
                expect(s == 200 and reg == [], "the desktop's registry is empty before any other app", [s, reg])
                return "after the desktop install /api/apps lists only apps and its launcher registry is []"
            self.rec("apps", "desktop-first", empty)
        else:
            self.row("apps", "desktop-first", "blocked", "the desktop did not deploy")
        for app in COLLECT_APPS:
            if app in self.archives:
                self.rec(app, "deploy", self.deploy_cli, app, self.collect_records[app]["manifest_apis"])
        for ctl, path in getattr(self, "controls", []):
            self.rec(ctl["app"], "control", self.control_refused, path, ("lib:json", "lib:unicode"), ctl["app"])
        for app in ACCESS_APPS:
            if app in self.archives:
                self.rec(app, "deploy", self.deploy_cli, app)
        for ctl, path in getattr(self, "access_controls", []):
            self.rec(ctl["app"], "control", self.control_refused, path, ("lib:",), ctl["app"])
        for app in HOST_APPS:
            if app in self.archives:
                self.rec(app, "deploy", self.deploy_cli, app)

    def control_refused(self, path, words, app):
        before = self.node.apps()
        code, out = self.node.cli("deploy", path, "--grant-declared")
        expect(code != 0 and all(w in out for w in words), f"the original release is refused naming {words}", [code, out[-300:]])
        expect(self.node.apps() == before, "a refused deploy leaves the node unchanged", self.node.apps())
        return f"unmigrated release (original bytes {sha256_file(path)[:12]}) refused: {out.splitlines()[-1][:150]}"

    # -- 4 service, per slice
    def services_collect(self):
        C = self.S["collect"]
        node_c = adopt(C.Node, self.node)
        ctx = C.Ctx(node_c, self.trees, dict(self.revisions))
        self.state["collect_ctx"] = ctx
        for app in ["apps"] + COLLECT_APPS:
            if app in self.revisions:
                self.rec(app, "service", C.CHECKS[app], ctx)
                if app not in NO_ASSETS:
                    pass  # assets are checked below for every app that has pages
        # the pinned-release check for assets runs per app in assets()

    def services_access(self):
        if not all(a in self.revisions for a in ACCESS_APPS):
            for a in ACCESS_APPS:
                if a not in self.revisions:
                    self.row(a, "service", "blocked", "blocked: the app did not deploy")
        A = self.S["access"]
        node_a = adopt(A.Node, self.node)
        acp, dns = A.AcpTripwire(), A.DnsTripwire()
        self.fixtures += [acp.close, dns.close]
        run = A.Run(node_a, acp, dns)
        self.state["access"] = {"run": run, "node": node_a, "acp": acp, "dns": dns}
        if "agents" in self.revisions:
            self.rec("agents", "service", run.check_agents)
        if "dns" in self.revisions:
            self.rec("dns", "service", run.check_dns)
        self.secrets.update({f"access:{k}": v for k, v in run.tokens.items()})

    def services_host(self):
        present = [a for a in HOST_APPS if a in self.revisions]
        for a in HOST_APPS:
            if a not in present:
                self.row(a, "service", "blocked", "blocked: the app did not deploy")
        if not present:
            return
        H = self.S["host"]
        node_h = adopt(H.Node, self.node)
        provider = H.Provider(os.path.join(self.dir, "host"), "a")
        self.fixtures.append(provider.stop)
        run = H.Run(node_h, provider, os.path.join(self.dir, "host"), None)
        run.revisions.update({a: self.revisions[a] for a in present})
        self.state["host"] = {"run": run, "node": node_h, "provider": provider}
        # the run replaces its provider (provider-down-and-back) and may add an SCM one: stop whatever is current at the end,
        # so no fixture process of this gate outlives it
        self.fixtures.append(lambda: [q.stop() for q in [run.p] + list(run.extra_providers)])
        self.state["host"]["sc"] = None

        def one(app, step, fn, *a):
            self.rec(app, step, fn, *a)
        for app in present:
            one(app, "no-access", run.no_access_configured, app)
            one(app, "credentials", run.credentials_refused, app)
            one(app, "no-provider", run.no_provider, app)
            one(app, "bad-provider", run.provider_refusals, app)
        one("provider", "direct", run.provider_direct_refusals)
        for app in present:
            run.good(app)
        one("host-apps", "no-generic-api", run.no_generic_endpoints)
        if "processes" in present:
            one("processes", "service", run.processes_machine)
            if self.rec("processes", "snapshot", run.processes_snapshot):
                if self.rec("processes", "endings", run.processes_endings):
                    self.rec("processes", "lifecycle", run.processes_lifecycle)
        if "services" in present:
            one("services", "unapproved", run.services_refusals)
            one("services", "scm-config", run.scm_config_refused)
            self.linux_systemd_capability(run, H)
            before = len(run.extra_providers)
            # the REQUIRED Services operation on this host: read-only status of approved services from the Windows Service
            # Control Manager (WSL interop), checked against an independent `sc.exe` read
            one("services", "service", run.services_scm)
            if len(run.extra_providers) > before:
                self.state["host"]["sc"] = run.extra_providers[before]
        if "terminal" in present:
            if self.rec("terminal", "service", run.terminal_session):
                one("terminal", "principal", run.terminal_principal)
            one("terminal", "end-and-lease", run.terminal_end_and_lease)
            one("terminal", "group", run.terminal_group)
        one("provider", "down-and-back", run.provider_down_and_back)
        if "services" in present:
            # down-and-back reconfigured every app to the plain provider: put Services back on the verified SCM one and keep it
            # that way through the node restart
            self.rec("services", "scm-kept", self.keep_scm)
        self.secrets.update({f"host:{i}": c for i, c in enumerate(run.secrets_seen)})
        self.provider_logs += list(run.logs)
        for group, what, why in getattr(H, "NATIVE", []):
            if what.startswith("approved service status"):
                continue  # reported once, as linux-systemd-status
            status = "not-run" if why.startswith("not-run") else "not-offered"
            slug = next((v for k, v in CAP_NAMES.items() if what.startswith(k)), what[:60])
            self.cap(slug, status, f"{what}: {why}"[:700])

    def linux_systemd_capability(self, run, H):
        """Linux systemd status is platform-capability evidence, not a required row: unavailable on a host that did not boot
        with systemd, and checked against `systemctl show` where it did."""
        try:
            detail = run.services_status()
            self.cap("linux-systemd-status", "available", detail)
        except Exception as e:
            if type(e).__name__ == "Blocked":
                self.cap("linux-systemd-status", "unavailable", e)
            else:
                self.row("services", "systemd-status", "fail", f"{type(e).__name__}: {e}")

    SCM_NAMES = ("EventLog", "wuauserv", "a7-no-such-service")

    def scm_status(self, label):
        """Services through the app, from the Windows SCM: every record equals an independent sc.exe read taken now."""
        st = self.state["host"]
        run, H = st["run"], self.S["host"]
        s, b = run.req("services", "GET", "/api/services")
        expect(s == 200 and b.get("manager") == {"kind": "windows-scm", "available": True, "reason": None},
               f"{label}: Services answers from the Windows SCM", [s, b])
        recs = {u["unit"]: u for u in b["services"]}
        expect(sorted(recs) == sorted(self.SCM_NAMES), f"{label}: one record per approved name", sorted(recs))
        out = []
        for name in ("EventLog", "wuauserv"):
            ind, u = H.sc_read(name), recs[name]
            expect(ind and u["ok"] and (u["active"], u["sub"]) == H.SC_STATES[ind["state"]]
                   and u["enabled"] == H.SC_START[ind["start"]] and u["main_pid"] == ind["pid"],
                   f"{label}: {name} equals the independent sc.exe read", [u, ind])
            out.append(f"{name} {u['active']}/{u['sub']} start {u['enabled']} pid {u['main_pid']} (sc.exe state {ind['state']} pid {ind['pid']})")
        expect(recs["EventLog"]["sub"] == "running" and recs["EventLog"]["main_pid"] > 0, f"{label}: EventLog is running", recs["EventLog"])
        expect(recs["wuauserv"]["sub"] == "stopped", f"{label}: wuauserv is stopped", recs["wuauserv"])
        missing = recs["a7-no-such-service"]
        expect(missing["ok"] is False and missing["load"] == "not-found", f"{label}: the missing name is its own failure", missing)
        s, other = run.req("services", "GET", "/api/services/Dnscache")
        expect(s == 403, f"{label}: an unapproved real service is refused", [s, other])
        return f"{label}: " + "; ".join(out) + "; a7-no-such-service not-found; Dnscache 403"

    def keep_scm(self):
        st = self.state["host"]
        sc = st.get("sc")
        if sc is None:
            raise Blocked("the Windows SCM provider was not created (WSL interop unusable), so Services has no verified status source")
        st["run"].configure("services", sc.url, sc.token, lambda s, b: s == 200 and b.get("manager", {}).get("kind") == "windows-scm", "scm-kept")
        return self.scm_status("before restart")

    def services_after_restart(self):
        expect(self.node.apps().get("services") == self.revisions["services"], "services keeps its revision",
               [self.node.apps().get("services"), self.revisions["services"]])
        return f"revision {self.revisions['services']} live again; same scoped SCM provider config, no reconfiguration. " + self.scm_status("after restart")

    def data_seed(self):
        """What makes this state its own: a data seed drawn for the instance, a new data directory, and the PostgreSQL cluster's
        own system identifier (the first 8 bytes of global/pg_control), which differs between two initdb runs."""
        found = glob.glob(os.path.join(self.node.data, "postgres", "**", "global", "pg_control"), recursive=True)
        expect(len(found) == 1, "exactly one PostgreSQL cluster under the data directory", found)
        with open(found[0], "rb") as f:
            self.pg_system_id = str(int.from_bytes(f.read(8), "little"))
        return f"instance seed {self.seed[:12]}..., data dir {self.node.data}, PostgreSQL system identifier {self.pg_system_id}"

    def services_skills(self):
        if "skills" not in self.archives:
            return self.row("skills", "service", "blocked", "blocked: no archive")
        SA = self.S["skills_acc"]
        node_s = adopt(SA.Node, self.node)
        st = self.state["skills"] = {"node": node_s, "SA": SA}

        def seal_and_deploy():
            sealed = SA.check_sealed(self.archives["skills"]["path"], self.skills_info,
                                     SA.project_files(self.trees["skills"]), SA.ABI)
            body = SA.deploy(node_s, "skills", self.archives["skills"]["path"])
            expect(sorted(body.get("pending", [])) == SA.HELD, "exactly the five declared modules were pending", body.get("pending"))
            view = SA.grant(node_s, "skills", body["pending"])
            expect(sorted(view["granted"]) == SA.HELD and not view["pending"], "all five granted, none pending", view)
            SA.wait_serving(node_s, "skills")
            self.revisions["skills"] = body["revision"]
            self.record_grants("skills")
            st["revision"] = body["revision"]
            return (f"sealed label and every file equal the ported tree (archive sha256 {sealed['app_sha256'][:16]}, no native library); "
                    f"live as {body['revision']}; {len(view['granted'])} grants explicit: {sorted(view['granted'])}")
        if not self.rec("skills", "deploy", seal_and_deploy):
            return self.blocked(["skills"], "blocked: the sealed Skills archive did not deploy", ("service", "assets", "restart"))

        def post_and_read():
            st["one"] = SA.create_skill(node_s, "gate", st["revision"])
            SA.read_skill(node_s, st["one"], st["revision"])
            active = SA.active(node_s, "skills")
            expect(active == st["revision"] == st["one"]["post_revision"], "persisted active revision equals the stamped one", [active, st["revision"]])
            return f"POST 201 then GET: YAML front matter in SKILL.md, metadata.description equal; revision {st['revision']} stamped on both"
        self.rec("skills", "service", post_and_read)

        def sibling():
            body = SA.deploy(node_s, "skills-sibling", self.archives["skills"]["path"])
            SA.grant(node_s, "skills-sibling", [m for m in SA.HELD if m != "@neoc/yaml"])
            self.revisions["skills-sibling"] = body["revision"]
            self.record_grants("skills-sibling")
            denied = SA.withheld(node_s)
            return f"sibling from the same archive without @neoc/yaml: denied naming it in the {denied['named_in']}"
        self.rec("skills", "withheld-yaml", sibling)

    def services_hyper(self):
        if "hyper-probe" not in self.archives:
            return self.row("hyper-probe", "service", "blocked", "blocked: no archive")
        HA = self.S["hyper_acc"]
        node_h = adopt(HA.Node, self.node)
        fixture = HA.Fixture()
        self.fixtures.append(fixture.stop)
        dead = HA.closed_loopback_url()
        st = self.state["hyper"] = {"node": node_h, "fixture": fixture, "dead": dead, "HA": HA}

        def deploy():
            found = HA.read_archive(self.archives["hyper-probe"]["path"])
            label = found.get("label")
            expect(label and label.get("name") == HA.APP and label.get("target") == "linux_x64" and "hyper" in label.get("allow", []),
                   "sealed label: name, target, allow names hyper", label)
            expect(found["files"].get(HA.NATIVE) == self.hyper_module_sha and label["files"] == found["files"],
                   "native/hyper.so is the released library and every file matches the label", found["files"].get(HA.NATIVE))
            st["found"] = found
            body = HA.deploy(node_h, HA.APP, self.archives["hyper-probe"]["path"])
            expect(sorted(body.get("pending", [])) == sorted(HA.DECLARED), "exactly the declared modules are pending", body)
            HA.configure(node_h, HA.APP, fixture.url, dead)
            view = HA.grant(node_h, HA.APP, HA.DECLARED)
            expect(sorted(view["granted"]) == sorted(HA.DECLARED) and not view["pending"], "all granted, none pending", view)
            HA.wait_serving(node_h, HA.APP)
            HA.wait_configured(node_h, HA.APP)
            self.revisions[HA.APP] = body["revision"]
            self.record_grants(HA.APP)
            return (f"archive sha256 {found['digest'][:16]}, label runtime {label['runtime']} target {label['target']} abi {label['abi']}, "
                    f"hyper.so sha256 {self.hyper_module_sha[:16]}; live as {body['revision']}; grants {sorted(view['granted'])}")
        if not self.rec("hyper-probe", "deploy", deploy):
            return self.blocked(["hyper-probe"], "blocked: the sealed Hyper app did not deploy", ("service", "assets", "restart"))

        def real_get():
            out = HA.check_real_get(fixture, "g1", HA.fetch(node_h, HA.APP, "g1"))
            st["after_first"] = len(fixture.seen())
            status, body = HA.fetch(node_h, HA.APP, "g2", "dead")
            expect(status == 502 and isinstance(body, dict) and body.get("error") is True and body.get("kind"), "typed error against a closed loopback port", [status, body])
            expect(len(fixture.seen()) == st["after_first"], "the fixture saw nothing more", fixture.seen())
            rev = HA.served_revision(node_h, HA.APP)
            expect(rev == self.revisions[HA.APP], "served revision is the deployed one", [rev, self.revisions[HA.APP]])
            return f"hyper.get -> fixture status {out['status']}, marker {fixture.marker} in the body, the fixture recorded exactly that one GET; closed port -> typed {body['kind']} error; served revision {rev}"
        self.rec("hyper-probe", "service", real_get)

        def sibling():
            body = HA.deploy(node_h, HA.SIBLING, self.archives["hyper-probe"]["path"])
            HA.configure(node_h, HA.SIBLING, fixture.url, dead)
            view = HA.grant(node_h, HA.SIBLING, [m for m in HA.DECLARED if m != "hyper"])
            expect(view["pending"] == ["hyper"], "only hyper is pending on the sibling", view)
            HA.wait_serving(node_h, HA.SIBLING)
            HA.wait_configured(node_h, HA.SIBLING)
            self.revisions[HA.SIBLING] = body["revision"]
            self.record_grants(HA.SIBLING)
            denied = HA.sibling_denied(node_h, fixture, st["after_first"])
            return f"sibling (same archive, every grant but hyper): control route live, call refused by the grant check ({denied['denial'][:90]}), the fixture saw no request"
        self.rec("hyper-probe", "withheld-hyper", sibling)

    def services_pages(self):
        if "pages" not in self.archives:
            return self.row("pages", "service", "blocked", "blocked: no archive")
        HP = self.S["hyper_pages"]
        pg = HP.pages
        node_p = adopt(HP.Node, self.node)
        root, outside = (os.path.join(self.dir, "pages-fixtures", d) for d in ("root", "outside"))
        site = os.path.join(root, "blog")
        for d in (os.path.join(site, "css"), outside):
            os.makedirs(d, exist_ok=True)
        index = f"<!doctype html><title>A7 Pages fixture</title><h1>{secrets.token_hex(8)}</h1>\n".encode()
        css = b"body{font-family:system-ui}\n"
        pg.write(os.path.join(site, "index.html"), index)
        pg.write(os.path.join(site, "css", "site.css"), css)
        pg.write(os.path.join(outside, "index.html"), b"must never be served\n")
        fx = dict(root=os.path.realpath(root), site=os.path.realpath(site), outside=os.path.realpath(outside), index=index, css=css)
        ports = pg.free_ports(4)
        ptoken = secrets.token_hex(24)
        pdir = os.path.join(self.dir, "pages-provider")
        os.makedirs(pdir, mode=0o700)
        provider = pg.ProviderProcess(pdir, fx["root"], ports, ptoken)
        self.fixtures.append(provider.stop)
        run = HP.Run(node_p, provider, fx, ports, self.pages_info)
        run.provider_token = ptoken
        self.secrets.update({"pages:agent": run.agent, "pages:provider": ptoken})
        self.state["pages"] = {"run": run, "provider": provider, "HP": HP, "pg": pg}
        self.provider_logs.append(provider.log_path)
        steps = [("nothing-global", run.nothing_global), ("archive", run.archive), ("deploy", run.deploy),
                 ("grant-all-but-hyper", run.grant_all_but_hyper), ("access-provider-unset", run.access_and_unconfigured),
                 ("hyper-withheld", run.configure_without_hyper), ("grant-hyper", run.grant_hyper),
                 ("provider-credentials", run.provider_credentials), ("unapproved-paths", run.unapproved_paths),
                 ("service", run.publish_and_remove), ("sibling-no-hyper", run.sibling_still_refused),
                 ("revoke-hyper", run.revoke_hyper), ("provider-down", run.provider_down)]
        for i, (name, fn) in enumerate(steps):
            if not self.rec("pages", name, fn) and name != "nothing-global":  # nothing-global is a precondition row, recorded
                for later, _ in steps[i + 1:]:
                    self.row("pages", later, "blocked", f"blocked: step {name} did not pass, so the steps after it were not run")
                break
        for which in (HP.APP, HP.SIBLING):
            if which in run.revisions:
                self.revisions[which] = run.revisions[which]
                try:
                    self.record_grants(which)
                except AssertionError:
                    pass
        # pages' own deployed revision is its live one, even when a later step failed
        try:
            self.revisions["pages"] = self.node.apps().get("pages", self.revisions.get("pages"))
        except AssertionError:
            pass

    def services_containers(self):
        if "containers" not in self.archives:
            return self.row("containers", "service", "blocked", "blocked: no archive")
        scope = "a7-" + self.seed[:8]
        token = secrets.token_hex(24)
        access = secrets.token_hex(32)
        self.secrets.update({"containers:provider": token, "containers:access": access})
        self.run_label = self.seed[:16]
        if not self.rec("containers", "docker-pin", self.docker_pin):
            return self.blocked(["containers"], "blocked: Docker could not be pinned to the verified local socket with the local Alpine digest",
                                ("deploy", "service", "restart"))
        pdir = os.path.join(self.dir, "containers-provider")
        os.makedirs(pdir, mode=0o700)
        port = self.free_port()
        cfg = os.path.join(pdir, "provider.json")
        with open(cfg, "w") as f:
            json.dump({"owner": "alpha-desktop", "scope_label": CONTAINERS_SCOPE_LABEL, "scope": scope, "port": port, "socket": self.dk_socket}, f)
        log = open(os.path.join(pdir, "provider.log"), "w")
        env = dict(os.environ, CONTAINERS_PROVIDER_TOKEN=token)
        proc = subprocess.Popen([sys.executable, "-I", os.path.join(SPEC, "a7-containers-provider", "provider.py"), "serve", "--config", cfg],
                                env=env, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        self.provider_logs.append(log.name)
        names = {"scoped": f"alpha-desktop-{scope}-in", "decoy": f"alpha-desktop-{scope}-decoy"}

        def stop():  # the provider process only: the containers are removed, with proof, by containers_cleanup
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(10)
                except subprocess.TimeoutExpired:
                    proc.kill()
        self.fixtures.append(stop)
        st = self.state["containers"] = {"scope": scope, "port": port, "token": token, "access": access, "proc": proc, "names": names, "log": log.name,
                                         "created": [], "run_label": self.run_label}
        url = f"http://127.0.0.1:{port}"
        deadline = time.time() + 20
        while time.time() < deadline and not port_open(port):
            if proc.poll() is not None:
                return self.row("containers", "service", "blocked", f"the Docker provider did not start: {open(log.name).read()[-300:]}")
            time.sleep(0.2)

        def deploy():
            body = self.deploy_sealed("containers")
            expect("hyper" in body.get("pending", []), "hyper is pending after deploy (granted explicitly)", body)
            declared = body["pending"]
            view = self.grant("containers", declared)
            expect(not view["pending"] and "hyper" in view["granted"], "all declared modules granted, none pending", view)
            self.revisions["containers"] = body["revision"]
            self.record_grants("containers")
            self.wait_app("containers", "/api/health", lambda s, b: s == 200)
            return f"sealed archive sha256 {self.archives['containers']['sha256'][:16]} deployed as {body['revision']}; grants (explicit) {sorted(view['granted'])}"
        if not self.rec("containers", "deploy", deploy):
            return self.blocked(["containers"], "blocked: the sealed Containers app did not deploy", ("service", "assets", "restart"))

        def secret(name, value):
            s, b = self.node.api("PUT", f"/api/apps/containers/secrets/{name}", {"value": value})
            expect(s in (200, 204), f"set secret {name}", [s, b])

        def app(method, path, body=None, bearer="access"):
            h = None if bearer is None else (bearer if bearer.startswith("Bearer ") else "Bearer " + (access if bearer == "access" else bearer))
            return self.node.call(method, f"/apps/containers{path}", body, bearer=h)

        def wait(what, fn, seconds=40):
            end, last = time.time() + seconds, None
            while time.time() < end:
                last = fn()
                if last[0]:
                    return last[1]
                time.sleep(0.3)
            raise AssertionError(f"{what} not observed in {seconds} s (last {json.dumps(last[1], default=str)[:300]})")

        def access_and_provider():
            out = []
            s, b = app("GET", "/api/docker", bearer=None)
            expect(s == 503 and b.get("code") == "access-not-configured", "no access configured: /api/docker 503", [s, b])
            secret("CONTAINERS_ACCESS_SHA256", sha256_text(access))
            wait("access applied", lambda: (lambda r: (not (r[0] == 503 and isinstance(r[1], dict) and r[1].get("code") == "access-not-configured"), r[1]))(app("GET", "/api/docker", bearer=None)))
            for label, bearer in (("no bearer", None), ("wrong bearer", "Bearer " + secrets.token_hex(32)), ("malformed bearer", "Bearer not-hex")):
                for path in ("/api/docker", "/api/containers"):
                    s, b = app("GET", path, bearer=bearer)
                    expect(s == 401, f"{path} with {label} is 401", [s, b])
            out.append("no / wrong / malformed bearer on /api/docker and /api/containers -> 401")
            s, b = app("GET", "/api/docker")
            expect(s == 503 and b.get("code") == "docker-provider-unavailable" and b.get("reason") == "not-configured", "authorized, no provider: 503 not-configured", [s, b])
            out.append("authorized without a provider configured: 503 docker-provider-unavailable (not-configured)")
            secret("CONTAINERS_PROVIDER_URL", url)
            secret("CONTAINERS_PROVIDER_TOKEN", token)
            got = wait("provider reached through hyper", lambda: (lambda r: (r[0] == 200, r[1]))(app("GET", "/api/docker")))
            expect(got["status"] == "ok" and got["docker"]["state"] == "reachable" and got["scope"]["value"] == scope, "the provider's health through the app", got)
            out.append(f"provider configured: /api/docker -> docker {got['docker']['version']} reachable, scope {got['scope']['value']}, operations {got['operations']}")
            return "; ".join(out)
        self.rec("containers", "access-provider", access_and_provider)

        def real_containers():
            for key, labels in (("scoped", ["--label", f"{CONTAINERS_SCOPE_LABEL}={scope}", "--label", "neoc.containers.purpose=alpha-desktop"]),
                                ("decoy", ["--label", f"{CONTAINERS_SCOPE_LABEL}=other-{scope}"])):
                self.create_container(st, key, names[key], labels)
            by_key = {c["key"]: c["id"] for c in st["created"]}
            truth = json.loads(self.dk("inspect", "--type", "container", by_key["scoped"]).stdout)[0]
            s, listed = app("GET", "/api/containers")
            expect(s == 200 and listed["scope"]["value"] == scope, "list with its scope", [s, listed])
            rows = {r["name"]: r for r in listed["containers"]}
            expect(list(rows) == [names["scoped"]], "exactly the scoped container is listed; the decoy and every other container are absent", sorted(rows))
            r = rows[names["scoped"]]
            expect(r["id"] == truth["Id"] == by_key["scoped"] and r["image"] == ALPINE and r["image_id"] == truth["Image"] and r["state"] == "running",
                   "id, image, image id and state equal Docker's own `inspect`", [r, truth["Id"], truth["Image"]])
            expect(r["labels"].get("neoc.containers.purpose") == "alpha-desktop" and r["network_mode"] == "none", "scope labels and network mode", r)
            s, one = app("GET", f"/api/containers/{r['id']}")
            c = one["container"]
            expect(s == 200 and c["id"] == truth["Id"] and c["running"] is True and c["privileged"] is False and c["published_ports"] == 0,
                   "inspect by id: running, unprivileged, no published ports", [s, one])
            decoy_id = json.loads(self.dk("inspect", "--type", "container", by_key["decoy"]).stdout)[0]["Id"]
            expect(decoy_id == by_key["decoy"], "the decoy's id is the one recorded at creation", [decoy_id, by_key["decoy"]])
            s, b = app("GET", f"/api/containers/{decoy_id}")
            expect(s == 404 and b.get("code") == "not-found", "an out-of-scope container's id answers as one that does not exist", [s, b])
            for method, path in (("POST", "/api/containers"), ("DELETE", f"/api/containers/{r['id']}"), ("POST", f"/api/containers/{r['id']}/stop")):
                s, b = app(method, path, {} if method == "POST" else None)
                expect(s in (404, 405, 501), f"{method} {path} is not an operation of this app", [s, b])
            after = self.dk("inspect", "--type", "container", "--format", "{{.State.Status}}", by_key["scoped"]).stdout.strip()
            expect(after == "running", "the refused mutations changed nothing: the container is still running", after)
            st["scoped_id"], st["decoy_id"] = r["id"], decoy_id
            return (f"real Docker: scoped container {r['name']} listed with id {r['id'][:12]} = `docker inspect` (image {r['image'][:19]}..., running, network none), "
                    "the decoy (other scope label) absent from the list and 404 by id; inspect by id: unprivileged, no ports; "
                    "mutations refused and the container unchanged")
        self.rec("containers", "service", real_containers)

        def recipes():
            tag = secrets.token_hex(4)
            s, made_r = app("POST", "/api/recipes", {"name": f"a7/{tag}:latest", "dockerfile": "FROM scratch\n"}, bearer=None)
            expect(s == 201 and "id" in made_r, "save a recipe", [s, made_r])
            s, lst = app("GET", "/api/recipes", bearer=None)
            expect(s == 200 and any(x.get("id") == made_r["id"] for x in lst["recipes"]), "the recipe is listed", [s, lst])
            st["recipe"] = made_r["id"]
            s, b = app("POST", f"/api/recipes/{made_r['id']}/build", {})
            self.cap("docker-build-and-lifecycle", "not-offered" if s == 501 else f"offered ({s})",
                     f"POST /api/recipes/<id>/build -> {s} {b.get('code') if isinstance(b, dict) else b}; the provider lists and inspects scoped containers only "
                     "(no build, create, start, stop or remove). Not part of the A7 required operations")
            return f"recipe {made_r['id']} saved and listed"
        self.rec("containers", "recipes", recipes)

        def provider_down():
            proc.terminate()
            proc.wait(10)
            wait("provider down reported", lambda: (lambda r: (r[0] == 503 and isinstance(r[1], dict) and r[1].get("reason") == "unreachable", r))(app("GET", "/api/containers")))
            return "provider stopped: /api/containers -> 503 docker-provider-unavailable (unreachable), the recipes still answer; the scoped containers are removed by the cleanup"
        st["provider_down"] = provider_down

    # -- Docker, pinned: the verified local Unix socket, an empty client config, a PATH of its own; nothing ambient
    def dk(self, *args, check=True):
        r = subprocess.run([*self.dk_prefix, *args], capture_output=True, text=True, timeout=120, env=self.dk_env, stdin=subprocess.DEVNULL)
        if check and r.returncode != 0:
            raise RuntimeError(f"docker {' '.join(args[:3])} failed ({r.returncode}): {r.stderr.strip()[-300:] or 'no message'}")
        return r

    def owned_ids(self):
        """Full ids of the containers carrying THIS instance's run label. A failing `docker ps` raises: a daemon that cannot be
        asked is never reported as a clean (empty) inventory."""
        r = self.dk("ps", "-aq", "--no-trunc", "--filter", f"label={RUN_LABEL}={self.run_label}")
        ids = r.stdout.split()
        expect(all(re.fullmatch(r"[0-9a-f]{64}", i) for i in ids), "docker ps listed full container ids", ids)
        return ids

    def docker_pin(self):
        P = self.S["cprov"]  # the Containers slice's own endpoint rules and client construction
        sock = P.verified_socket(P.DEFAULT_SOCKET)
        client = P.Docker(P.docker_binary("docker"), sock)
        self.dk_prefix, self.dk_env, self.dk_socket = client.prefix, client.env, sock
        server = self.dk("version", "--format", "{{.Server.Version}}").stdout.strip()
        found = self.dk("image", "inspect", ALPINE, "--format", "{{.Id}} {{json .RepoDigests}}").stdout.strip()
        expect(ALPINE in found, "the pinned Alpine digest is already a local image (it is never pulled)", found)
        before = self.owned_ids()
        expect(before == [], "nothing carries this instance's run label before it creates anything", before)
        self.container_evidence = {"endpoint": client.endpoint(), "client_config": "empty directory, HOME and PATH set by the harness", "image": ALPINE,
                                   "image_id": found.split()[0], "run_label": f"{RUN_LABEL}={self.run_label}", "created": [], "removed": [], "residue": None}
        return (f"Docker {server} at {client.endpoint()} (explicit --host, empty --config {client.config}); {ALPINE} is local ({found.split()[0][:19]}...); "
                f"no container carries {RUN_LABEL}={self.run_label} yet")

    def create_container(self, st, key, name, labels):
        """One owned test container: no pull, no network, read-only, no capabilities; its id is recorded the moment Docker returns it, and
        its identity (id, name, our run label) is read back before anything else uses it."""
        argv = ["run", "-d", "--pull", "never", "--network", "none", "--read-only", "--cap-drop", "ALL", "--security-opt", "no-new-privileges",
                "--memory", "32m", "--pids-limit", "16", "--restart", "no", "--name", name, "--label", f"{RUN_LABEL}={self.run_label}",
                *labels, ALPINE, "sleep", "300"]
        r = self.dk(*argv, check=False)
        cid = r.stdout.strip()
        if r.returncode != 0 or not re.fullmatch(r"[0-9a-f]{64}", cid):
            for left in self.owned_ids():  # a half-made container is still ours: record it so the cleanup removes it
                if left not in {c["id"] for c in st["created"]}:
                    st["created"].append({"key": key, "id": left, "name": name})
                    self.container_evidence["created"].append({"key": key, "id": left, "name": name})
            raise AssertionError(f"docker run for {name} failed ({r.returncode}): {r.stderr.strip()[-300:] or r.stdout.strip()[-300:]}")
        st["created"].append({"key": key, "id": cid, "name": name})
        self.container_evidence["created"].append({"key": key, "id": cid, "name": name})
        raw = json.loads(self.dk("inspect", "--type", "container", cid).stdout)[0]
        expect(raw["Id"] == cid and raw["Name"] == "/" + name and (raw["Config"].get("Labels") or {}).get(RUN_LABEL) == self.run_label
               and raw["Config"]["Image"] == ALPINE, f"the {key} container is the one just created, with this run's label", raw["Name"])

    def containers_cleanup(self):
        """Remove exactly the containers this instance created, each only after its id, name and run label are validated; then show that
        they are gone and that nothing carrying the run label remains. No command failure is read as an empty inventory."""
        st = self.state["containers"]
        created = list(st["created"])
        removed = []
        for c in created:
            r = self.dk("inspect", "--type", "container", c["id"], check=False)
            if r.returncode != 0:
                raise AssertionError(f"owned container {c['id'][:12]} ({c['name']}) is not inspectable before cleanup: {r.stderr.strip()[-200:]}")
            raw = json.loads(r.stdout)[0]
            expect(raw["Id"] == c["id"] and raw["Name"] == "/" + c["name"] and (raw["Config"].get("Labels") or {}).get(RUN_LABEL) == self.run_label,
                   "ownership validated before removal (id, name, run label)", [raw["Id"], raw["Name"]])
            self.dk("rm", "-f", c["id"])
            removed.append(c["id"])
        for c in created:
            r = self.dk("inspect", "--type", "container", c["id"], check=False)
            expect(r.returncode != 0 and "No such" in r.stderr, f"{c['id'][:12]} is gone (the daemon answered 'No such container')", [r.returncode, r.stderr.strip()[-200:]])
        residue = self.owned_ids()
        expect(residue == [], "no container carrying this run's label remains", residue)
        self.container_evidence.update(removed=removed, residue=residue)
        return (f"created and removed exactly {len(removed)} owned container(s) {[i[:12] for i in removed]} (ids recorded at creation, ownership validated "
                f"before each `rm -f`); each now answers 'No such container'; `docker ps -a --filter label={RUN_LABEL}={self.run_label}` exited 0 and listed none")

    def pages_cleanup(self):
        """The Pages provider's own containers (label pages.owner=<this instance's owner>): stop the provider, list through the slice's
        inventory (which raises when `docker ps` fails), validate the label of each, remove, and show none remain."""
        st = self.state["pages"]
        pg, provider = st["pg"], st["provider"]
        owner = provider.owner
        provider.stop()
        ids = pg.inventory(owner)
        for cid in ids:
            code, out, err = pg.docker("inspect", "--type", "container", cid, "--format", "{{json .Config.Labels}}")
            expect(code == 0 and (json.loads(out) or {}).get("pages.owner") == owner, f"{cid[:12]} carries pages.owner={owner} before removal", [code, err])
            code, out, err = pg.docker("rm", "-f", cid)
            expect(code == 0, f"docker rm -f {cid[:12]} succeeded", err)
        left = pg.inventory(owner)
        expect(left == [], "no container of this Pages owner remains", left)
        provider.log.close()
        return f"Pages owner {owner}: {len(ids)} container(s) left for the cleanup {[i[:12] for i in ids]}, each validated then removed; `docker ps -a` for the owner exited 0 and listed none"

    def cleanup_rows(self):
        st = self.state.get("containers")
        if st is not None and "created" in st:
            self.rec("containers", "cleanup", self.containers_cleanup)
        if self.state.get("pages"):
            self.rec("pages", "cleanup", self.pages_cleanup)

    def free_port(self):
        pg = self.S["hyper_pages"].pages
        for p in pg.free_ports(40, 18400, 18499):
            if p != self.g.port:
                return p
        raise SystemExit("no free loopback port in 18400-18499")

    def wait_app(self, app, path, ok, seconds=120):
        end, last = time.time() + seconds, None
        while time.time() < end:
            last = self.node.call("GET", f"/apps/{app}{path}")
            if ok(*last):
                return last
            time.sleep(1)
        raise AssertionError(f"{app}{path} not ready in {seconds} s (last {json.dumps(last, default=str)[:300]})")

    # -- 5 launcher
    def launcher(self):
        n = self.node
        want = {a: v for a, v in self.launchers.items() if a in self.revisions}
        missing = sorted(a for a in self.launchers if a not in self.revisions)
        expect(not missing, f"planned launchers whose app is not deployed {missing}: the exact set cannot pass", missing)
        end = time.time() + 60  # some apps register on first load; the set is read until it is complete or a minute has passed
        while True:
            s, reg = n.call("GET", "/apps/apps/api/apps")
            expect(s == 200 and isinstance(reg, list), "registry listing", [s, reg])
            got = {e["key"]: e["value"] for e in reg}
            view = {k: {"title": v.get("title"), "url": v.get("url")} for k, v in got.items()}
            if view == want or time.time() > end:
                break
            time.sleep(1)
        diff = {"missing": sorted(set(want) - set(view)), "unexpected": sorted(set(view) - set(want)),
                "different": {k: {"expected": want[k], "actual": view[k]} for k in want if k in view and want[k] != view[k]}}
        expect(view == want, "the registry holds exactly the planned launchers, with their title and URL", diff)
        opened = []
        for key, spec in sorted(want.items()):
            s, body, headers = n.request("GET", spec["url"])
            expect(s == 200 and "<html" in str(body).lower(), f"launcher {spec['url']} opens the page", s)
            expect(headers.get("x-neocloud-revision") == self.revisions[key], f"{spec['url']} is served at the deployed revision",
                   [headers.get("x-neocloud-revision"), self.revisions[key]])
            opened.append(f"{spec['title']} {spec['url']} {self.revisions[key]}")
        self.state["registry"] = got
        return f"registry == {len(want)} launchers {sorted(want)}; each opened 200 at its deployed revision: " + "; ".join(opened)

    def pages_index(self):
        """`index.html` is the page and `/` stays the JSON the scaffold answers: the launcher's exact URL opens the page."""
        n = self.node
        s, body, h = n.request("GET", "/apps/pages/")
        expect(s == 200 and "json" in h.get("content-type", "") and body == {"status": "ok"}, "the root is the scaffold's JSON answer", [s, h.get("content-type"), body])
        s, page, h2 = n.request("GET", PAGES_LAUNCHER["url"])
        expect(s == 200 and "html" in h2.get("content-type", "") and "<html" in str(page).lower(), "index.html is an HTML page", [s, h2.get("content-type")])
        expect(h2.get("x-neocloud-revision") == self.revisions["pages"], "index.html is served at the deployed revision", [h2.get("x-neocloud-revision"), self.revisions["pages"]])
        s, reg = n.call("GET", "/apps/apps/api/apps")
        entry = next((e["value"] for e in reg if e["key"] == "pages"), None)
        expect(entry and entry["title"] == PAGES_LAUNCHER["title"] and entry["url"] == PAGES_LAUNCHER["url"], "the registry holds Pages at its exact URL", entry)
        return f"/apps/pages/ -> 200 JSON {body}; {PAGES_LAUNCHER['url']} -> 200 HTML at revision {self.revisions['pages']}; registry entry {entry['title']!r} -> {entry['url']}"

    # -- 6 assets
    def assets(self):
        C = self.S["collect"]
        ctx = self.state.get("collect_ctx") or C.Ctx(adopt(C.Node, self.node), self.trees, dict(self.revisions))
        ctx.trees = self.trees
        for app in sorted(self.revisions):
            if app not in self.trees or app.endswith("-sibling") or app in ("hyper-probe", "pages"):
                continue
            self.rec(app, "assets", C.check_assets, ctx, app)

    # -- 7 restart
    def restart(self):
        n = self.node
        before_apps, before_reg = n.apps(), None
        s, before_reg = n.call("GET", "/apps/apps/api/apps")
        n.restart()
        for app in sorted(self.revisions):
            if not app.endswith("-sibling"):  # a sibling is deployed without a grant on purpose and may not load
                self.wait_app(app, "/", lambda s, b: s < 500, 180)
        after = n.apps()
        expect(after == before_apps, "the same apps at the same revisions after the restart", [after, before_apps])
        s, reg = n.call("GET", "/apps/apps/api/apps")
        expect(s == 200 and reg == before_reg, "the registry is unchanged", [s, reg])
        return f"node stopped and started on the same data: /api/apps ({len(after)} apps) and the registry are identical"

    def restart_rows(self):
        n = self.node
        ctx = self.state.get("collect_ctx")
        for app in ["apps"] + COLLECT_APPS:
            if app in self.revisions and ctx and app in ctx.reread:
                def again(app=app):
                    expect(n.apps().get(app) == self.revisions[app], f"{app} keeps its revision", [n.apps().get(app), self.revisions[app]])
                    ctx.reread[app](ctx.node)
                    return f"revision {self.revisions[app]} live again without a redeploy; its data reads back"
                self.rec(app, "restart", again)
            elif app in self.revisions:
                self.row(app, "restart", "blocked", "its service check did not complete, so there is nothing to read back")
        st = self.state.get("access")
        if st:
            run = st["run"]

            def agents():
                tok = run.tokens["agents-admin"]
                s, b = st["node"].call("GET", "/apps/agents/api/agents", bearer="Bearer " + tok)
                expect(s == 200 and len(b["agents"]) == 1 and b["agents"][0]["kind"] == "remote", "the registered agent reads back", [s, b])
                s, b = st["node"].call("GET", "/apps/agents/api/agents")
                expect(s == 401, "access is still enforced after the restart", s)
                return "the registered agent reads back with the operator's access code; no bearer is still 401; revision unchanged"
            def dns():
                tok = run.tokens["dns-admin"]
                s, b = st["node"].call("GET", "/apps/dns/api/board", bearer="Bearer " + tok)
                expect(s == 200 and len(b["records"]) == 2, "both DNS records read back", [s, b])
                s, b2 = st["node"].call("GET", "/apps/dns/api/board", bearer="Bearer " + run.tokens["dns-agent"])
                expect(s == 401, "the agent bearer still does not open the board", s)
                return "both records read back; the agent bearer is still refused on the board"
            if "agents" in self.revisions and "agents-admin" in run.tokens:
                self.rec("agents", "restart", agents)
            if "dns" in self.revisions and "dns-admin" in run.tokens:
                self.rec("dns", "restart", dns)
        st = self.state.get("host")
        if st:
            run = st["run"]
            H = self.S["host"]
            for app in HOST_APPS:
                if app == "services" and "services" in self.revisions:
                    self.rec("services", "restart", self.services_after_restart)
                    continue
                if app in self.revisions and app in run.codes:
                    def one(app=app):
                        expect(n.apps().get(app) == self.revisions[app], f"{app} keeps its revision", [n.apps().get(app), self.revisions[app]])
                        s, b = run.req(app, "GET", H.PROBES[app])
                        expect(run.reached(app, s, b) if hasattr(run, "reached") else s == 200, f"{app} reaches the provider again, with no redeploy and no reconfiguration", [s, b])
                        return f"revision {self.revisions[app]}; access code and provider secrets persisted: {H.PROBES[app]} -> {s}"
                    self.rec(app, "restart", one)
        st = self.state.get("skills")
        if st and "one" in st:
            SA = st["SA"]

            def one():
                expect(n.apps().get("skills") == st["revision"], "skills keeps its revision", [n.apps().get("skills"), st["revision"]])
                SA.read_skill(st["node"], st["one"], st["revision"])
                two = SA.create_skill(st["node"], "restarted", st["revision"])
                SA.read_skill(st["node"], two, st["revision"])
                if "skills-sibling" in self.revisions:
                    SA.withheld(st["node"])
                return "the first skill reads back, a second round-trips through @neoc/yaml, the sibling is still denied"
            self.rec("skills", "restart", one)
        st = self.state.get("hyper")
        if st and "after_first" in st:
            HA, fixture, node_h = st["HA"], st["fixture"], st["node"]

            def one():
                expect(HA.served_revision(node_h, HA.APP) == self.revisions[HA.APP], "same revision", HA.served_revision(node_h, HA.APP))
                HA.wait_serving(node_h, HA.APP)
                HA.wait_configured(node_h, HA.APP)
                out = HA.check_real_get(fixture, "g3", HA.fetch(node_h, HA.APP, "g3"))
                if HA.SIBLING in self.revisions:
                    HA.wait_serving(node_h, HA.SIBLING)
                    HA.wait_configured(node_h, HA.SIBLING)
                    HA.sibling_denied(node_h, fixture, st["after_first"] + 1)
                return f"a new real GET through hyper after the restart ({out['status']}, marker); the sibling is still denied with no request"
            self.rec("hyper-probe", "restart", one)
        st = self.state.get("pages")
        if st and "pages" in self.revisions:
            run = st["run"]

            def one():
                expect(n.apps().get("pages") == self.revisions["pages"], "pages keeps its revision", [n.apps().get("pages"), self.revisions["pages"]])
                s, b = run.app("GET", "/api/sites", token=None)
                expect(s == 401, "access is still enforced after the restart", s)
                state = run.provider_state()
                expect(state in ("unreachable", "reachable"), "the app still reaches hyper and reports its provider state", run.health())
                return f"revision {self.revisions['pages']}; access still 401 without the bearer; its provider secrets persisted (health provider={state}; the provider was stopped by the provider-down row)"
            self.rec("pages", "restart", one)
        st = self.state.get("containers")
        if st and "scoped_id" in st:
            def one():
                expect(n.apps().get("containers") == self.revisions["containers"], "containers keeps its revision", n.apps().get("containers"))
                s, lst = n.call("GET", "/apps/containers/api/recipes")
                expect(s == 200 and any(x.get("id") == st["recipe"] for x in lst["recipes"]), "the recipe survives the restart", [s, lst])
                s, b = n.call("GET", "/apps/containers/api/containers")
                expect(s == 401, "access is still enforced after the restart", [s, b])
                return "the recipe reads back; access is still enforced; the sealed app reloaded its hyper library under the same grants"
            self.rec("containers", "restart", one)
            try:
                st["provider_down"]()
                self.row("containers", "provider-down", "pass", "provider stopped (after the restart rows): /api/containers -> 503 docker-provider-unavailable (unreachable)")
            except (AssertionError, Exception) as e:
                self.row("containers", "provider-down", "fail", f"{type(e).__name__}: {e}")

    # -- 8 hygiene
    def hygiene(self):
        n = self.node
        needles = {}
        for label, v in self.secrets.items():
            needles[label] = v
            needles[label + " (sha256)"] = sha256_text(v)
        needles["control token"] = n.token
        parts, counts = [], {}
        text = open(n.log_path, errors="replace").read()
        parts.append(("node.log", text))
        for app in sorted(self.revisions):
            s, logs = n.api("GET", f"/api/apps/{app}/logs?limit=1000")
            expect(s == 200 and isinstance(logs, dict) and isinstance(logs.get("lines"), list), f"{app} logs: 200 and {{lines: [...]}}", [s, str(logs)[:200]])
            parts.append((f"{app} logs", json.dumps(logs)))
            s, names = n.api("GET", f"/api/apps/{app}/secrets")
            expect(s == 200 and isinstance(names, dict) and isinstance(names.get("secrets"), list), f"{app} secrets listing", [s, names])
            parts.append((f"{app} secrets", json.dumps(names)))
        s, reg = n.call("GET", "/apps/apps/api/apps")
        parts.append(("registry", json.dumps(reg)))
        parts.append(("shared traffic", "\n".join(n.seen)))
        for key, st in self.state.items():
            node = st.get("node") if isinstance(st, dict) else None
            if node is not None and getattr(node, "seen", None):
                parts.append((f"{key} traffic", "\n".join(x if isinstance(x, str) else " ".join(str(y) for y in x) for x in node.seen)))
        st = self.state.get("collect_ctx")
        for path in self.provider_logs:
            if os.path.isfile(path):
                parts.append((os.path.basename(os.path.dirname(path)) + "/" + os.path.basename(path), open(path, errors="replace").read()))
        leaked = sorted({f"{label} in {where}" for label, v in needles.items() for where, blob in parts if v and v in blob})
        expect(not leaked, "no synthetic credential, digest or the control token in any inspected output", leaked)
        counts = {where: len(blob) for where, blob in parts}
        return (f"{len(needles)} values ({len(self.secrets)} synthetic credentials, their SHA-256 digests, the control token) absent from the node log, "
                f"{len(self.revisions)} apps' logs and secret listings, the registry, every HTTP/CLI output of the run and the providers' logs "
                f"({len(parts)} outputs, {sum(counts.values())} bytes). Not inspected: the node's Postgres files")

    def inputs_snapshot(self):
        """What ran: the snapshot. Whether the live files moved on since is reported, and is not a failure of this run."""
        live = self.S.input_files(LIVE_SPEC)
        self.live_drift = sorted(k for k in set(live) | set(self.inputs0) if live.get(k) != self.inputs0.get(k))
        expect(self.g.snapshot_coherent, "the snapshot of the slice directories was taken coherently", self.g.snapshot_tree)
        return (f"ran from a coherent snapshot of {len(self.inputs0)} input files (tree sha256 {self.g.snapshot_tree[:16]}); "
                f"live files changed since the snapshot: {self.live_drift[:10] or 'none'}")

    def report_hygiene(self):
        text = json.dumps(self.rows, default=str)
        bad = [label for label, v in self.secrets.items() if v in text or sha256_text(v) in text] + (["control token"] if self.node.token in text else [])
        expect(not bad, "the rows hold a synthetic credential, its digest or the control token", bad)
        return f"the {len(self.rows)} rows of this instance hold none of {len(self.secrets) + 1} synthetic values, raw or SHA-256"

    # -- the instance
    def run(self):
        try:
            self.build_all()
            if not self.rec("-", "fresh", self.fresh):
                raise SystemExit("not a fresh node: nothing was deployed")
            self.deploy_all()
            self.rec("-", "data-seed", self.data_seed)
            self.services_collect()
            self.services_access()
            self.services_host()
            self.services_skills()
            self.services_hyper()
            self.services_pages()
            self.services_containers()
            self.rec("apps", "launcher", self.launcher)
            self.rec("pages", "index-vs-root", self.pages_index)
            self.assets()
            self.rec("-", "restart-node", self.restart)
            self.restart_rows()
            self.rec("-", "hygiene", self.hygiene)
        except (Exception, SystemExit) as e:
            self.row("-", "run", "error", f"{type(e).__name__}: {e}")
        finally:
            self.cleanup_rows()
            stop_errors = []
            for stop in reversed(self.fixtures):
                try:
                    stop()
                except Exception as e:
                    stop_errors.append(f"{getattr(stop, '__name__', 'fixture')}: {type(e).__name__}: {e}")
            try:
                self.node.stop()
            except Exception as e:
                stop_errors.append(f"node.stop: {type(e).__name__}: {e}")
            self.row("-", "fixtures-stopped", "fail" if stop_errors else "pass",
                     "; ".join(stop_errors) or f"{len(self.fixtures)} fixtures and the node stopped without error")
        self.rec("-", "report-hygiene", self.report_hygiene)
        self.rec("-", "inputs-snapshot", self.inputs_snapshot)
        # every planned app must have a row for every required step, or it is recorded blocked
        have = {(r["app"], r["step"]) for r in self.rows}
        for app, step in (("containers", "cleanup"), ("pages", "cleanup")):
            if (app, step) not in have:
                self.row(app, step, "blocked", "blocked: the cleanup of this app's owned containers did not run")
        for app in PLANNED:
            for step in REQUIRED_STEPS:
                if step == "assets" and app in NO_ASSETS:
                    continue
                if (app, step) not in have:
                    self.row(app, step, "blocked", "blocked: the run did not reach this step")
        self.completed = now()
        return self.summary()

    def summary(self):
        pg = glob.glob(os.path.join(self.node.data, "postgres", "**", "PG_VERSION"), recursive=True)
        return {"dir": self.dir, "index": self.index, "elapsed_s": round(time.time() - self.t0, 1), "rows": self.rows,
                "loadavg_start_end": [self.load0, list(os.getloadavg())], "seed": self.seed,
                "pg_system_identifier": getattr(self, "pg_system_id", None), "started": self.started, "completed": self.completed,
                "capabilities": self.caps, "events": self.events, "input_tree_sha256": self.g.snapshot_tree,
                "live_drift_since_snapshot": getattr(self, "live_drift", None),
                "revisions": self.revisions, "grants": self.grants,
                "archives": {a: v for a, v in sorted(self.archives.items())},
                "builds": {k: {"ok": v["ok"], **({"error": v["error"]} if not v["ok"] else {})} for k, v in self.build.items()},
                "commands": self.node.commands, "postgres_data_version": [open(p).read().strip() for p in pg],
                "data_dir": self.node.data}


# -- the gate ----------------------------------------------------------------------------------------------------------------


class Gate:
    def __init__(self, a):
        self.root = os.path.abspath(a.root)
        self.binary, self.neoc, self.port = a.binary, a.neoc, a.port
        self.hyper_release, self.hyper_sha = a.hyper_release, a.hyper_sha.lower()
        self.pinned, self.template_cache, self.host_cache, self.pages_cache = a.pinned, a.template_cache, a.host_cache, a.pages_cache
        self.slices = Slices()
        self.snapshot_coherent = None
        self.frozen = a.frozen_spec
        self.expect_sha = {"neocloud": (a.expect_neocloud_sha or "").lower() or None, "neoc": (a.expect_neoc_sha or "").lower() or None}
        self.report, self.report_path, self._last_ck = None, None, 0.0

    def checkpoint(self, inst=None, force=False):
        """An interim report: status `running`, what has finished, and where the current instance is."""
        if self.report is None or (not force and time.time() - self._last_ck < 1.0):
            return
        self._last_ck = time.time()
        self.report["status"] = "running"
        self.report["checkpoint"] = {"at": now(), "current_instance": inst.partial() if inst else None}
        write_report(self.report_path, self.report)

    def preflight(self):
        pre, problems = {}, []
        if not sys.platform.startswith("linux"):
            problems.append("Linux only")
        for label, path in (("neocloud", self.binary), ("neoc", self.neoc), ("hyper release", self.hyper_release)):
            if not os.path.isfile(path):
                problems.append(f"{label} {path}: not a file")
        if problems:
            raise SystemExit("; ".join(problems))
        for label, path in (("neocloud", self.binary), ("neoc", self.neoc)):
            want = self.expect_sha[label]
            if want and sha256_file(path) != want:
                raise SystemExit(f"{label} {path} sha256 {sha256_file(path)} is not the candidate {want}")
        got = sha256_file(self.hyper_release)
        if got != self.hyper_sha:
            raise SystemExit(f"Hyper release sha256 {got} is not the one given {self.hyper_sha}")
        sidecar = self.hyper_release + ".sha256"
        if os.path.exists(sidecar) and open(sidecar).read().split()[0] != got:
            raise SystemExit(f"{sidecar} disagrees with the release")
        pre.update(
            neocloud={"path": self.binary, "sha256": sha256_file(self.binary), "version": tool_line(self.binary, "--version")},
            neoc={"path": self.neoc, "sha256": sha256_file(self.neoc), "version": tool_line(self.neoc, "--version")},
            hyper_release={"path": self.hyper_release, "sha256": got, "sidecar_checked": os.path.exists(sidecar)},
            python=sys.version.split()[0], kernel=" ".join(os.uname()[:3]), patch=tool_line("patch", "--version"), tar=tool_line("tar", "--version"),
            docker=tool_line("docker", "version", "--format", "{{.Server.Version}}"),
            env={"NEOCLOUD_POSTGRES_DIR": os.environ.get("NEOCLOUD_POSTGRES_DIR"), "LD_PRELOAD": os.environ.get("LD_PRELOAD"),
                 "LD_PRELOAD_sha256": sha256_file(os.environ["LD_PRELOAD"]) if os.environ.get("LD_PRELOAD") and os.path.isfile(os.environ["LD_PRELOAD"]) else None},
            snapshot=self.snapshot(),
            slices=self.slices.digests(),
            real_credentials="none: every credential is a random synthetic value held in memory; no external service is contacted except pinned public downloads absent from the caches",
        )
        if not os.environ.get("NEOCLOUD_POSTGRES_DIR"):
            raise SystemExit("NEOCLOUD_POSTGRES_DIR is not set (the embedded PostgreSQL server directory)")
        return pre

    def binaries_unchanged(self, pre):
        return {k: sha256_file(p) == pre[k]["sha256"] for k, p in (("neocloud", self.binary), ("neoc", self.neoc))}

    def snapshot(self):
        """Copy every slice directory into <root>/inputs and import the slices from the copy. The slices are other workers'
        working directories; both instances must run the same bytes, so the copy is taken only when the live files did not
        change while it was being made (up to six tries), and the digest of what ran is recorded."""
        global SPEC
        if self.frozen:  # run from an immutable copy made by run.sh: verify it, do not copy it again
            writable = [k for k in self.slices.input_files(LIVE_SPEC) if os.access(os.path.join(LIVE_SPEC, k), os.W_OK)]
            if writable or os.getuid() == 0:
                raise SystemExit(f"--frozen-spec: the spec copy is not read-only (as uid {os.getuid()}): {writable[:5]}")
            self.snapshot_files = self.slices.input_files(LIVE_SPEC)
            self.snapshot_coherent = True
            self.snapshot_tree = hashlib.sha256(json.dumps(self.snapshot_files, sort_keys=True).encode()).hexdigest()
            return {"dir": LIVE_SPEC, "immutable": True, "coherent": True, "files": len(self.snapshot_files), "tree_sha256": self.snapshot_tree}
        dest = os.path.join(self.root, "inputs")
        ignore = shutil.ignore_patterns("__pycache__", "*.pyc")
        coherent = True
        for attempt in range(1, 7):
            before = self.slices.input_files(LIVE_SPEC)
            shutil.rmtree(dest, ignore_errors=True)
            os.makedirs(dest)
            for d in Slices.INPUT_DIRS:
                shutil.copytree(os.path.join(LIVE_SPEC, d), os.path.join(dest, d), ignore=ignore)
            after = self.slices.input_files(LIVE_SPEC)
            copy = self.slices.input_files(dest)
            if before == after == copy:
                break
            time.sleep(3)
        else:
            coherent = False
        SPEC = dest
        self.snapshot_files = self.slices.input_files(dest)
        self.snapshot_coherent = coherent
        self.snapshot_tree = hashlib.sha256(json.dumps(self.snapshot_files, sort_keys=True).encode()).hexdigest()
        return {"dir": dest, "attempts": attempt, "coherent": self.snapshot_coherent, "files": len(self.snapshot_files), "tree_sha256": self.snapshot_tree}

    def wait_port(self, seconds):
        end = time.time() + seconds
        while port_open(self.port):
            if time.time() > end:
                raise SystemExit(f"127.0.0.1:{self.port} is still in use after {seconds} s by {port_owner(self.port)}: not our node, not touched")
            time.sleep(5)


def compare(instances):
    """What two fresh states built from the same pins must agree on."""
    diffs = []
    a = instances[0]
    for other in instances[1:]:
        for app in sorted(set(a["archives"]) | set(other["archives"])):
            if a["archives"].get(app, {}).get("sha256") != other["archives"].get(app, {}).get("sha256"):
                diffs.append(f"{app}: archive digest differs")
        if a["revisions"] != other["revisions"]:
            diffs.append(f"revisions differ: {sorted(set(a['revisions'].items()) ^ set(other['revisions'].items()))}")
        if a["grants"] != other["grants"]:
            diffs.append("grants differ")
        key = lambda inst: [(r["app"], r["step"], r["outcome"]) for r in inst["rows"]]
        if key(a) != key(other):
            diffs.append("per-app outcomes differ: " + str(sorted(set(key(a)) ^ set(key(other)))[:8]))
        if a["dir"] == other["dir"] or a["data_dir"] == other["data_dir"]:
            diffs.append("the instances share a directory")
        if a["seed"] == other["seed"]:
            diffs.append("the instances share a data seed")
        if not a.get("pg_system_identifier") or a.get("pg_system_identifier") == other.get("pg_system_identifier"):
            diffs.append("the instances' PostgreSQL system identifiers are missing or equal")
    return diffs


def capability_differences(instances):
    """Reported metadata, never part of compare()'s verdict: optional capabilities that differ between instances."""
    key = lambda inst: sorted((c["name"], c["status"]) for c in inst["capabilities"])
    a = instances[0]
    return [{"instance": o["index"], "differs": sorted(set(key(a)) ^ set(key(o)))} for o in instances[1:] if key(a) != key(o)]


def write_report(path, report):
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(report, f, indent=2, sort_keys=True, default=str)
    os.replace(tmp, path)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["run"])
    ap.add_argument("--root", required=True, help="a new directory named /tmp/neoc-alpha-alpha-desktop-<unique>")
    ap.add_argument("--binary", required=True)
    ap.add_argument("--neoc", required=True)
    ap.add_argument("--port", type=int, default=18177)
    ap.add_argument("--hyper-release", required=True)
    ap.add_argument("--hyper-sha", required=True)
    ap.add_argument("--pinned", help="a directory holding the public release assets (verified against the pins either way)")
    ap.add_argument("--template-cache")
    ap.add_argument("--host-cache")
    ap.add_argument("--pages-cache")
    ap.add_argument("--instances", type=int, default=2)
    ap.add_argument("--port-wait", type=int, default=0, help="seconds to wait for the port to be free before refusing")
    ap.add_argument("--report")
    ap.add_argument("--frozen-spec", action="store_true", help="the spec tree this file is in is an immutable copy (read-only); verify, do not copy")
    ap.add_argument("--expect-neocloud-sha", help="the candidate neocloud binary's SHA-256")
    ap.add_argument("--expect-neoc-sha", help="the candidate neoc binary's SHA-256")
    a = ap.parse_args()
    if a.instances < 1:
        print("--instances must be at least 1", file=sys.stderr)
        return 2
    root = os.path.abspath(a.root)
    if not os.path.basename(root).startswith("neoc-alpha-alpha-desktop-") or (os.path.exists(root) and os.listdir(root)):
        print(f"--root must be new, named neoc-alpha-alpha-desktop-*: {root}", file=sys.stderr)
        return 2
    report_path = a.report or os.path.join(root, "report.json")
    if os.path.exists(report_path):
        os.unlink(report_path)  # an earlier report must not stand for this run
    os.makedirs(root, mode=0o700, exist_ok=True)
    gate = Gate(a)
    report = {"command": " ".join(sys.argv), "started": now(), "status": "running", "instances": [], "fatal": None,
              "semantics": "rows are the required A7 operations: any row that is not `pass` fails the gate; `capabilities` are reported and never "
                           "change the status; interim reports say `running`; the final status is `pass` or `fail`"}
    gate.report, gate.report_path = report, report_path
    code = 1
    try:
        report["environment"] = gate.preflight()
        gate.checkpoint(force=True)
        for i in range(1, a.instances + 1):
            gate.wait_port(a.port_wait)
            inst = Instance(gate, i)
            print(f"== instance {i}: {inst.dir}", flush=True)
            gate.checkpoint(inst, force=True)
            report["instances"].append(inst.run())
            gate.checkpoint(force=True)
        rows = [r for inst in report["instances"] for r in inst["rows"]]
        counts = {}
        for r in rows:
            counts[r["outcome"]] = counts.get(r["outcome"], 0) + 1
        diffs = compare(report["instances"]) if len(report["instances"]) > 1 else []
        unchanged = gate.binaries_unchanged(report["environment"])
        if not all(unchanged.values()):
            diffs.append(f"a candidate binary changed during the run: {unchanged}")
        report["binaries_unchanged"] = unchanged
        caps = {}
        for inst in report["instances"]:
            for c in inst["capabilities"]:
                caps.setdefault(c["name"], set()).add(c["status"])
        report["capability_summary"] = {k: sorted(v) for k, v in sorted(caps.items())}
        report["capability_differences"] = capability_differences(report["instances"]) if len(report["instances"]) > 1 else []
        report["counts"], report["differences"] = counts, diffs
        report["status"] = "pass" if counts.get("pass") and set(counts) == {"pass"} and not diffs else "fail"
        code = 0 if report["status"] == "pass" else 1
    except (Exception, SystemExit) as e:
        report["status"], report["fatal"] = "fail", f"{type(e).__name__}: {e}"
        print("fatal:", report["fatal"], file=sys.stderr)
    report.pop("checkpoint", None)
    report["finished"] = now()
    write_report(report_path, report)
    print(f"status {report['status']} counts {report.get('counts')} differences {report.get('differences')} report {report_path}")
    return code


if __name__ == "__main__":
    sys.exit(main())
