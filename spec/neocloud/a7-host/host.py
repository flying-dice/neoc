#!/usr/bin/env python3
"""A7 host slice: Processes, Services and Terminal, against a real operator-configured loopback Linux provider.

    python3 -I host.py build --scratch DIR [--cache DIR]
    python3 -I host.py check --scratch DIR --binary NEOCLOUD [--port 18177] [--cache DIR] [--report FILE]
    python3 -I host.py compare REPORT1 REPORT2      # two clean instances must agree on digests, revisions, grants, outcomes
    python3 -I host.py serve --scratch DIR --binary NEOCLOUD [--port 18177] [--cache DIR]   # for a browser; Ctrl-C ends it

`build`  verifies every pinned input (the three source commits by per-file SHA-256, the desktop release asset, and the
         Framework7 package by the integrity its package-lock pins), lays the reviewable overlay in `revisions/` over each
         app's `app/` tree, vendors Framework7 into `public/vendor/`, and writes deterministic archives to DIR/dist.
`check`  starts `provider/host_provider.py` as the operator would (own config, own random bearer, loopback, unprivileged)
         and a fresh node, deploys the pinned stub of each app (baseline observation), then the host revision, and runs
         three separately stated groups of results:

           refusal   the app and provider say no: no access configured, wrong or malformed credentials, no provider, a
                     provider that is not loopback, one that refuses the app's credential, one that is not running, an
                     unapproved service, an unmanaged or stale process, a window that is not the session's, ...
           service   the app doing its job against the live provider: a real machine reading and process snapshot, ending
                     an owned fixture process by identity (both ways), a real PTY session on the operator's fixture command
                     (input, output, resize, reconnect, exit, teardown, lease expiry), and the launcher/registry/assets.
           native    what this slice does not do and why, each as `blocked` or `not-run`, never as a pass.

A 503 'provider unavailable' is a refusal result and is reported as one; it is never counted as the service working.
Standard library only; Linux only (the provider reads /proc and opens PTYs). Everything the script talks to is on
127.0.0.1 except the pinned downloads (build without --cache). Archives are untrusted data: extracted into new empty
directories by a reader that refuses unsafe members; nothing in them is executed by this script.
"""
import argparse, re, base64, gzip, hashlib, io, json, os, secrets, shutil, signal, socket, subprocess, sys, tarfile, threading, time
import urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
PINS = json.load(open(os.path.join(HERE, "pins.json")))
BOOT_ID = open("/proc/sys/kernel/random/boot_id").read().strip()
TICKS = os.sysconf("SC_CLK_TCK")


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


# -- build ---------------------------------------------------------------------------------------------------------------


def get(name, url, cache, into):
    path = os.path.join(into, name)
    cached = os.path.join(cache, name) if cache else None
    if cached and os.path.exists(cached):
        shutil.copyfile(cached, path)
    else:
        with urllib.request.urlopen(url, timeout=120) as r, open(path, "wb") as f:
            shutil.copyfileobj(r, f)
    return path


def safe_extract(archive, dest):
    root = os.path.realpath(dest)
    with tarfile.open(archive, "r:gz") as tar:
        for m in tar.getmembers():
            name = os.path.normpath(m.name)
            if name.startswith(("/", "..")) or os.path.isabs(name) or ".." in name.split(os.sep):
                raise SystemExit(f"{archive}: unsafe member {m.name!r}")
            if not (m.isfile() or m.isdir()):
                raise SystemExit(f"{archive}: refusing non-regular member {m.name!r}")
            target = os.path.realpath(os.path.join(root, name))
            if target != root and not target.startswith(root + os.sep):
                raise SystemExit(f"{archive}: member {m.name!r} escapes the destination")
            if m.isdir():
                os.makedirs(target, exist_ok=True)
            else:
                os.makedirs(os.path.dirname(target), exist_ok=True)
                with tar.extractfile(m) as src, open(target, "wb") as out:
                    shutil.copyfileobj(src, out)


def tree_files(tree):
    out = {}
    for base, dirs, files in os.walk(tree):
        dirs.sort()
        for n in files:
            full = os.path.join(base, n)
            out[os.path.relpath(full, tree).replace(os.sep, "/")] = full
    return dict(sorted(out.items()))


def repack(tree, out):
    """Deterministic .tar.gz: sorted names, zeroed owner and times, fixed modes, no gzip timestamp."""
    names = []
    for base, dirs, files in os.walk(tree):
        dirs.sort()
        for n in dirs + files:
            names.append(os.path.relpath(os.path.join(base, n), tree).replace(os.sep, "/"))
    names.sort()
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for n in names:
            full = os.path.join(tree, n)
            info = tarfile.TarInfo(n)
            info.mtime = 0
            if os.path.isdir(full):
                info.type, info.mode = tarfile.DIRTYPE, 0o755
                tar.addfile(info)
            else:
                data = open(full, "rb").read()
                info.size, info.mode = len(data), 0o644
                tar.addfile(info, io.BytesIO(data))
    with open(out, "wb") as f:
        with gzip.GzipFile(filename="", fileobj=f, mode="wb", mtime=0, compresslevel=9) as gz:
            gz.write(raw.getvalue())


def build(scratch, cache):
    for sub in ("dl", "src", "dist", "vendor"):
        shutil.rmtree(os.path.join(scratch, sub), ignore_errors=True)
        os.makedirs(os.path.join(scratch, sub))
    digests = {"apps": {}}
    # Framework7: the missing public/vendor/ files, by the integrity the apps' package-lock pins
    f7 = PINS["framework7"]
    tgz = get(f"framework7-{f7['version']}.tgz", f7["url"], cache, os.path.join(scratch, "dl"))
    integrity = "sha512-" + base64.b64encode(hashlib.sha512(open(tgz, "rb").read()).digest()).decode()
    if integrity != f7["integrity"]:
        raise SystemExit(f"framework7: integrity {integrity} does not match the pin {f7['integrity']}")
    with tarfile.open(tgz) as t:
        for name in f7["files"]:
            data = t.extractfile("package/" + name).read()
            open(os.path.join(scratch, "vendor", name), "wb").write(data)
    digests["framework7"] = {"integrity": integrity, "files": {n: sha256_file(os.path.join(scratch, "vendor", n)) for n in f7["files"]}}
    # the desktop, as released
    d = PINS["desktop"]
    asset = get(d["asset"], f"https://github.com/{PINS['owner']}/{d['repo']}/releases/download/{d['tag']}/{d['asset']}", cache, os.path.join(scratch, "dl"))
    if sha256_file(asset) != d["sha256"]:
        raise SystemExit(f"{d['asset']}: sha256 does not match the pin")
    shutil.copyfile(asset, os.path.join(scratch, "dist", d["deploy_as"]))
    digests["desktop"] = {"asset": d["asset"], "sha256": d["sha256"]}
    shared = os.path.join(HERE, "revisions", "_shared")
    for pin in PINS["apps"]:
        app = pin["app"]
        arc = get(pin["archive"], pin["archive_url"], cache, os.path.join(scratch, "dl"))
        extracted = os.path.join(scratch, "src", app + "-extract")
        os.makedirs(extracted)
        safe_extract(arc, extracted)
        (top,) = os.listdir(extracted)
        base_tree = os.path.join(extracted, top, pin["subdir"])
        got = {n: sha256_file(p) for n, p in tree_files(base_tree).items()}
        if got != pin["files_sha256"]:
            raise SystemExit(f"{app}: the source at {pin['source'][:12]} differs from its per-file pin: {sorted(set(got.items()) ^ set(pin['files_sha256'].items()))}")

        def lay(tree, overlay):
            shutil.rmtree(tree, ignore_errors=True)
            shutil.copytree(base_tree, tree)
            os.makedirs(os.path.join(tree, "public", "vendor"))
            for n in f7["files"]:
                shutil.copyfile(os.path.join(scratch, "vendor", n), os.path.join(tree, "public", "vendor", n))
            if overlay:
                for src_dir in (shared, os.path.join(HERE, "revisions", app)):
                    for n, p in tree_files(src_dir).items():
                        dest = os.path.join(tree, n)
                        os.makedirs(os.path.dirname(dest), exist_ok=True)
                        shutil.copyfile(p, dest)

        pinned_tree, rev_tree = os.path.join(scratch, "src", app + "-pinned"), os.path.join(scratch, "src", app)
        lay(pinned_tree, False)
        lay(rev_tree, True)
        repack(pinned_tree, os.path.join(scratch, "dist", pin["pinned_deploy_as"]))
        repack(rev_tree, os.path.join(scratch, "dist", pin["deploy_as"]))
        for tree in (pinned_tree, rev_tree):  # the node skips a non-UTF-8 text file with only a warning: refuse it here
            for n, p in tree_files(tree).items():
                if not n.startswith("public/vendor/") or n.endswith(".js") or n.endswith(".css"):
                    try:
                        open(p, "rb").read().decode("utf-8")
                    except UnicodeDecodeError as e:
                        raise SystemExit(f"{app}: {n} is not UTF-8 ({e})")
        overlay_files = {n: sha256_file(p) for n, p in {**tree_files(shared), **tree_files(os.path.join(HERE, "revisions", app))}.items()}
        digests["apps"][app] = {
            "source": pin["source"], "archive_sha256_observed": sha256_file(arc),
            "pinned_stub_sha256": sha256_file(os.path.join(scratch, "dist", pin["pinned_deploy_as"])),
            "revision_sha256": sha256_file(os.path.join(scratch, "dist", pin["deploy_as"])),
            "overlay": overlay_files,
            "replaced_pinned_files": sorted(n for n in overlay_files if n in pin["files_sha256"]),
        }
        print(f"built {pin['deploy_as']:<18} {digests['apps'][app]['revision_sha256'][:16]}  (overlay {len(overlay_files)} files)")
    digests["provider"] = {n: sha256_file(os.path.join(HERE, "provider", n)) for n in ("host_provider.py", "fixture-terminal.sh")}
    json.dump(digests, open(os.path.join(scratch, "digests.json"), "w"), indent=2, sort_keys=True)
    return digests


# -- the provider, as an operator starts it ----------------------------------------------------------------------------------


def identity_of(pid):
    """What the provider calls a process: boot id (8), PID, start time in ticks, read independently from /proc."""
    raw = open(f"/proc/{pid}/stat", "rb").read().decode()
    rest = raw[raw.rindex(")") + 2:].split()
    return f"{BOOT_ID[:8]}-{pid}-{rest[19]}"


def zombie(pid):
    try:
        raw = open(f"/proc/{pid}/stat", "rb").read().decode()
    except OSError:
        return False
    return raw[raw.rindex(")") + 2:].split()[0] == "Z"


def pgid_ppid(pid):
    raw = open(f"/proc/{pid}/stat", "rb").read().decode()
    rest = raw[raw.rindex(")") + 2:].split()
    return int(rest[2]), int(rest[1])


WIN = "/mnt/c/Windows/System32"
SC_STATES = {1: ("inactive", "stopped"), 2: ("activating", "start-pending"), 3: ("deactivating", "stop-pending"), 4: ("active", "running"),
             5: ("activating", "continue-pending"), 6: ("active", "pause-pending"), 7: ("active", "paused")}
SC_START = {2: "auto", 3: "manual", 4: "disabled"}


def sc_read(name):
    """The harness's own, independent read of a Windows service (sc.exe queryex and qc: queries only): None when it does not exist."""
    q = subprocess.run([f"{WIN}/sc.exe", "queryex", name], capture_output=True, text=True, timeout=30, stdin=subprocess.DEVNULL)
    if "1060" in q.stdout + q.stderr:
        return None
    state = int(re.search(r"STATE\s*:\s*(\d+)", q.stdout).group(1))
    pid = int(re.search(r"PID\s*:\s*(\d+)", q.stdout).group(1))
    qc = subprocess.run([f"{WIN}/sc.exe", "qc", name], capture_output=True, text=True, timeout=30, stdin=subprocess.DEVNULL)
    start = int(re.search(r"START_TYPE\s*:\s*(\d+)", qc.stdout).group(1))
    return {"state": state, "pid": pid, "start": start}


def stopped_scm_service():
    """Choose a real stopped control without changing the host's services."""
    candidates = ("RemoteRegistry", "RetailDemo", "Fax", "wuauserv")
    for name in candidates:
        status = sc_read(name)
        if status and status["state"] == 1:
            return name
    raise Blocked("no installed, stopped SCM control among " + ", ".join(candidates))


def alive(pid):
    try:
        raw = open(f"/proc/{pid}/stat", "rb").read().decode()
    except OSError:
        return False
    return raw[raw.rindex(")") + 2:].split()[0] != "Z"


def default_fixtures(flag):
    return [
        {"label": "a7-sleeper", "argv": ["/bin/sleep", "600"]},
        {"label": "a7-stubborn", "argv": ["/bin/sh", "-c", "trap '' TERM; while :; do sleep 1; done"]},
        {"label": "a7-watcher", "argv": ["/bin/sleep", "601"], "control": False},
        {"label": "a7-race", "argv": ["/bin/sleep", "602"]},
        # ends by itself, when the harness creates `flag`
        {"label": "a7-quick", "argv": ["/bin/sh", "-c", f"while [ ! -e {flag} ]; do sleep 0.2; done"]},
    ]


class Provider:
    def __init__(self, scratch, label, token=None, port=0, services=None, fixtures=None, config_override=None):
        self.dir = os.path.join(scratch, "provider-" + label)
        os.makedirs(self.dir, mode=0o700)
        self.token = token or secrets.token_hex(32)  # memory, the child's config digest and the app's secret only
        self.cwd = os.path.join(self.dir, "cwd")
        os.makedirs(self.cwd)
        self.fixture_cmd = os.path.join(HERE, "provider", "fixture-terminal.sh")
        self.quick_flag = os.path.join(self.dir, "quick.flag")
        cfg = {
            "port": port, "token_sha256": sha256_bytes(self.token.encode()), "process_scope": "tree",
            "fixtures": {"processes": default_fixtures(self.quick_flag) if fixtures is None else fixtures},
            "services": services or {"manager": "systemd", "allow": ["cron.service", "a7-fixture.service"]},
            "terminal": {"command": ["/bin/sh", self.fixture_cmd], "cwd": self.cwd, "max_sessions": 2, "max_input": 4096,
                         "max_buffer": 65536, "lease_seconds": 6},
        }
        cfg.update(config_override or {})
        self.config_path = os.path.join(self.dir, "provider.json")
        fd = os.open(self.config_path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "w") as f:
            json.dump(cfg, f)
        self.ready_path = os.path.join(self.dir, "ready.json")
        self.log_path = os.path.join(self.dir, "provider.log")
        self.log = open(self.log_path, "w")
        self.proc = subprocess.Popen([sys.executable, "-I", os.path.join(HERE, "provider", "host_provider.py"), "--config", self.config_path,
                                      "--ready-file", self.ready_path], stdout=self.log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        deadline = time.time() + 20
        while not os.path.exists(self.ready_path):
            if self.proc.poll() is not None or time.time() > deadline:
                raise SystemExit("provider did not start: " + open(self.log_path).read())
            time.sleep(0.1)
        self.ready = json.load(open(self.ready_path))
        self.port, self.pid = self.ready["port"], self.ready["pid"]
        self.url = f"http://127.0.0.1:{self.port}"
        self.fixtures = {label: int(pid) for pid, (label, _) in self.ready["fixtures"].items()}

    def stats(self):
        """The provider's own request counters (SIGUSR1 prints them to its log)."""
        before = open(self.log_path).read().count("stats:")
        os.kill(self.pid, signal.SIGUSR1)
        for _ in range(50):
            text = open(self.log_path).read()
            if text.count("stats:") > before:
                return json.loads(text.rsplit("stats:", 1)[1].splitlines()[0])
            time.sleep(0.1)
        raise AssertionError("provider printed no stats")

    def direct(self, method, path, bearer="default", headers=None):
        req = urllib.request.Request(self.url + path, method=method, data=b"{}" if method == "POST" else None)
        if bearer == "default":
            req.add_header("Authorization", "Bearer " + self.token)
        elif bearer:
            req.add_header("Authorization", bearer)
        for k, v in (headers or {}).items():
            req.add_header(k, v)
        try:
            with urllib.request.urlopen(req, timeout=10) as r:
                return r.status, json.loads(r.read() or b"null")
        except urllib.error.HTTPError as e:
            return e.code, json.loads(e.read() or b"null")

    def stop(self):
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(15)
            except subprocess.TimeoutExpired:
                self.proc.kill()
        self.log.close()


# -- the node ---------------------------------------------------------------------------------------------------------------


class Node:
    def __init__(self, binary, scratch, port):
        self.binary, self.port = binary, port
        self.url = f"http://127.0.0.1:{port}"
        self.token = secrets.token_hex(16)
        self.data = os.path.join(scratch, "data")
        self.log_path = os.path.join(scratch, "node.log")
        env = {k: v for k, v in os.environ.items() if not k.startswith("NEOCLOUD_")}
        env.update(NEOCLOUD_API_TOKEN=self.token, NEOCLOUD_DATA_DIR=self.data, NEOCLOUD_LISTEN=f"127.0.0.1:{port}")
        if "NEOCLOUD_POSTGRES_DIR" in os.environ:
            env["NEOCLOUD_POSTGRES_DIR"] = os.environ["NEOCLOUD_POSTGRES_DIR"]
        self.env, self.proc = env, None
        self.seen = []  # every JSON answer the harness received, for the credential scan

    def start(self):
        os.makedirs(self.data, exist_ok=True)
        self.proc = subprocess.Popen([self.binary, "serve"], env=self.env, stdout=open(self.log_path, "a"), stderr=subprocess.STDOUT)
        deadline = time.time() + 180
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise SystemExit(f"node exited early ({self.proc.returncode}); see node.log")
            try:
                if self.call("GET", "/api/healthz")[0] == 200:
                    return
            except (urllib.error.URLError, ConnectionError, OSError):
                pass
            time.sleep(0.5)
        raise SystemExit("node did not become healthy in 180 s")

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(30)
            except subprocess.TimeoutExpired:
                self.proc.kill()

    def call(self, method, path, body=None, bearer=None, control=False, headers=None, raw=False):
        data = None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode())
        req = urllib.request.Request(self.url + path, data=data, method=method)
        if data is not None:
            req.add_header("Content-Type", "application/json")
        if control:
            req.add_header("Authorization", "Bearer " + self.token)
        elif bearer is not None:
            req.add_header("Authorization", bearer)
        for k, v in (headers or {}).items():
            req.add_header(k, v)
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                status, payload, hdrs = r.status, r.read(), dict(r.headers)
        except urllib.error.HTTPError as e:
            status, payload, hdrs = e.code, e.read(), dict(e.headers)
        if (hdrs.get("Content-Type") or hdrs.get("content-type") or "").startswith("application/json") and len(self.seen) < 20000:
            self.seen.append((method, path, payload[:65536].decode("utf-8", "replace")))
        if raw:
            return status, payload, hdrs
        try:
            return status, json.loads(payload) if payload else None
        except ValueError:
            return status, payload.decode("utf-8", "replace")

    def cli(self, *args, stdin=None):
        env = dict(self.env, NEOCLOUD_URL=self.url, NEOCLOUD_TOKEN=self.token)
        r = subprocess.run([self.binary, *args], env=env, capture_output=True, text=True, timeout=300, input=stdin)
        return r.returncode, (r.stdout + r.stderr).strip()


class Blocked(Exception):
    """A check that cannot be made on this host. Reported as `blocked`, never as a pass."""


def expect(cond, what, got=None):
    if not cond:
        raise AssertionError(f"{what}: got {json.dumps(got, default=str)[:500]}")


def b64(text):
    return base64.b64encode(text.encode()).decode()


def unb64(text):
    return base64.b64decode(text).decode("utf-8", "replace")


# -- the checks -------------------------------------------------------------------------------------------------------------

APPS = ("processes", "services", "terminal")
CODES = {"processes": "process-provider-unavailable", "services": "service-provider-unavailable", "terminal": "pty-provider-unavailable"}
STUB_PATH = {"processes": "/api/processes", "services": "/api/services", "terminal": "/api/session"}
PROBES = {"processes": "/api/machine", "services": "/api/services", "terminal": "/api/session"}


class Run:
    def __init__(self, node, provider, scratch, cache_note):
        self.node, self.p, self.scratch = node, provider, scratch
        self.codes = {}  # app -> access code (synthetic, memory only)
        self.secrets_seen = [provider.token]
        self.swap_ms = {}
        self.revisions, self.grants, self.logs = {}, {}, [provider.log_path]
        self.run_id = secrets.token_hex(8)
        self.window = {a: f"win-{self.run_id}-{a}" for a in APPS}
        self.inventories = []
        self.extra_providers = []

    # app helpers
    def url(self, app, path):
        return f"/apps/{app}{path}"

    def req(self, app, method, path, body=None, code=True, window=None, headers=None):
        h = dict(headers or {})
        bearer = None
        if code is True:
            bearer = "Bearer " + self.codes[app]
        elif code:
            bearer = code
        if window:
            h["x-window"] = window
        return self.node.call(method, self.url(app, path), body, bearer=bearer, headers=h)

    def set_secret(self, app, name, value):
        """Set a secret the way an operator does (value on stdin), then wait for the app's hot-swapped pool."""
        rc, out = self.node.cli("secret", "set", app, name, stdin=value)
        expect(rc == 0, f"secret set {app} {name}", out)

    def settle(self, app, until, label):
        started, last = time.time(), None
        while time.time() - started < 30:
            last = self.req(app, "GET", PROBES[app])
            if until(*last):
                self.swap_ms.setdefault(app, {})[label] = round((time.time() - started) * 1000)
                return last
            time.sleep(0.1)
        raise AssertionError(f"{app}: {label} not applied within 30 s: {last}")

    def configure(self, app, url, token, until, label):
        self.set_secret(app, "PROVIDER_URL", url)
        self.set_secret(app, "PROVIDER_TOKEN", token)
        return self.settle(app, until, label)

    def inventory(self, stage, expected):
        """The control inventory: exactly these apps are on the node (the control API), and an app never deployed is absent."""
        s, b = self.node.call("GET", "/api/apps", control=True)
        expect(s == 200 and isinstance(b, dict) and isinstance(b.get("apps"), dict), f"{stage}: /api/apps shape", [s, b])
        got = sorted(b["apps"])
        expect(got == sorted(expected), f"{stage}: the node holds exactly the expected apps", got)
        s, b = self.node.call("GET", "/apps/a7-never-deployed/api/health")
        expect(s == 404, f"{stage}: a control app that was never deployed is absent (404)", [s, b])
        self.inventories.append({"stage": stage, "apps": got})
        return f"{stage}: apps {got}; a7-never-deployed -> 404"

    def fresh_state(self, before):
        """Nothing of an earlier run is here: this run's scratch, data directory and port were new, and the node starts empty."""
        out = [f"run_id {self.run_id}", f"scratch {self.scratch} created by this run", f"data directory {before['data']} did not exist before the node started",
               f"port {self.node.port} had no listener", f"provider pid {self.p.pid} started by this run, boot id {BOOT_ID[:8]}"]
        out.append(self.inventory("initial", []))
        return "; ".join(out)

    # ---- refusal group -------------------------------------------------------------------------------------------------
    def no_access_configured(self, app):
        out = []
        routes = {"processes": [("GET", "/api/processes"), ("GET", "/api/machine"), ("POST", "/api/processes/00000000-1-1/terminate")],
                  "services": [("GET", "/api/services"), ("GET", "/api/services/cron.service")],
                  "terminal": [("GET", "/api/session"), ("POST", "/api/session")]}[app]
        s, h = self.node.call("GET", self.url(app, "/api/health"))
        expect(s == 200 and h.get("status") == "ok", f"{app} health is public", [s, h])
        out.append("health 200 (public)")
        for method, path in routes:
            s, b = self.node.call(method, self.url(app, path), {} if method == "POST" else None, headers={"x-window": self.window[app]})
            expect(s == 503 and b.get("code") == "access-not-configured", f"{app} {method} {path} before access is configured", [s, b])
            out.append(f"{method} {path} -> 503 access-not-configured")
        return "; ".join(out)

    def credentials_refused(self, app):
        code = secrets.token_hex(32)
        self.codes[app] = code
        self.secrets_seen.append(code)
        rc, o = self.node.cli("secret", "set", app, "ADMIN_TOKEN_SHA256", stdin=sha256_bytes(code.encode()))
        expect(rc == 0, "secret set ADMIN_TOKEN_SHA256", o)
        path = PROBES[app]
        started = time.time()
        while time.time() - started < 30:
            s, b = self.node.call("GET", self.url(app, path), bearer="Bearer " + code)
            if not (isinstance(b, dict) and b.get("code") == "access-not-configured"):
                break
            time.sleep(0.1)
        self.swap_ms.setdefault(app, {})["admin"] = round((time.time() - started) * 1000)
        out = []
        for label, bearer in (("no bearer", None), ("wrong bearer", "Bearer " + secrets.token_hex(32)), ("malformed bearer", "Bearer not-hex")):
            s, b = self.node.call("GET", self.url(app, path), bearer=bearer)
            expect(s == 401 and b.get("code") == "unauthorized", f"{app} {label}", [s, b])
            out.append(f"{label} -> 401")
        return f"access code configured (applied after {self.swap_ms[app]['admin']} ms); " + ", ".join(out)

    def no_provider(self, app):
        s, b = self.req(app, "GET", PROBES[app])
        expect(s == 503 and b.get("code") == CODES[app] and "No host provider is configured" in b.get("error", ""), f"{app} with no provider configured", [s, b])
        return f"{PROBES[app]} authorized, no PROVIDER_URL/PROVIDER_TOKEN -> 503 {b['code']}: {b['error']}"

    @staticmethod
    def reached(app, s, b):
        """The app reached the main (Linux) provider and it answered. For Services: 200 from systemd, or on a host with no booted
        service manager the provider's own 503 `service-manager-unavailable` (the app says so with `provider_error`); an answer from the
        Windows SCM provider is not this state."""
        if app == "services":
            if s == 200:
                return isinstance(b, dict) and b.get("manager", {}).get("kind") == "systemd"
            return s == 503 and isinstance(b, dict) and b.get("provider_error") == "service-manager-unavailable"
        return s == 200

    def good(self, app):
        """The working configuration, reached from whatever state the app is in."""
        self.configure(app, self.p.url, self.p.token, lambda s, b: self.reached(app, s, b), "good")

    def provider_refusals(self, app):
        """Each bad configuration is reached from a working one, so the swap is observed (200 -> refusal), then the provider's own
        counters are read before and after more requests: a refused address is refused before anything is sent."""
        out = []
        cases = [("a documentation address (RFC 5737)", "http://192.0.2.1:9"),
                 ("localhost by name", f"http://localhost:{self.p.port}"),
                 ("loopback with a path", f"http://127.0.0.1:{self.p.port}/v1"),
                 ("loopback with userinfo", f"http://user@127.0.0.1:{self.p.port}"),
                 ("https", f"https://127.0.0.1:{self.p.port}")]
        for label, url in cases:
            self.good(app)
            self.set_secret(app, "PROVIDER_URL", url)
            r = self.settle(app, lambda s, b: not self.reached(app, s, b), "bad-" + label.split()[0])
            expect(r[0] == 503 and r[1]["code"] == CODES[app] and "loopback" in r[1]["error"], f"{app} {label}", r)
            before = self.p.stats()
            for _ in range(3):
                s, b = self.req(app, "GET", PROBES[app])
                expect(s == 503 and "loopback" in b["error"], f"{app} {label} stays refused", [s, b])
            after = self.p.stats()
            expect(after == before, f"{app} {label}: the provider saw nothing", [before, after])
            out.append(f"{label} -> 503 not-loopback (provider counters unchanged)")
        self.good(app)
        dead = socket.socket()
        dead.bind(("127.0.0.1", 0))
        port = dead.getsockname()[1]
        dead.close()
        r = self.configure(app, f"http://127.0.0.1:{port}", self.p.token, lambda s, b: not self.reached(app, s, b), "dead-port")
        expect(r[0] == 503 and r[1]["code"] == CODES[app] and "not answering" in r[1]["error"], f"{app} dead port", r)
        out.append(f"closed loopback port -> 503 '{r[1]['error']}'")
        self.good(app)
        wrong = secrets.token_hex(32)
        self.secrets_seen.append(wrong)
        before = self.p.stats()
        r = self.configure(app, self.p.url, wrong, lambda s, b: not self.reached(app, s, b), "wrong-token")
        expect(r[0] == 502 and r[1].get("code") == "provider-rejected-credentials", f"{app} wrong provider credential", r)
        after = self.p.stats()
        expect(after["refused_auth"] > before["refused_auth"], "the provider counted the refused credential", [before, after])
        out.append("right place, wrong credential -> 502 provider-rejected-credentials (provider refused_auth +%d)" % (after["refused_auth"] - before["refused_auth"]))
        return "; ".join(out)

    def provider_direct_refusals(self):
        out = []
        s, b = self.p.direct("GET", "/v1/machine", bearer=None)
        expect(s == 401, "no bearer", [s, b])
        s, b = self.p.direct("GET", "/v1/machine", bearer="Bearer " + secrets.token_hex(32))
        expect(s == 401, "wrong bearer", [s, b])
        s, b = self.p.direct("GET", "/v1/machine", bearer="Bearer short")
        expect(s == 401, "malformed bearer", [s, b])
        out.append("provider: no / wrong / malformed bearer -> 401")
        for path in ("/v1/exec", "/v1/run", "/v1/shell", "/v1/agents", "/v1/command", "/v1/processes/start"):
            for method in ("GET", "POST"):
                s, b = self.p.direct(method, path)
                expect(s == 404, f"provider {method} {path}", [s, b])
        out.append("provider: /v1/{exec,run,shell,agents,command,processes/start} GET and POST -> 404")
        s, b = self.p.direct("GET", "/v1/machine", headers={"X-Forwarded-For": "203.0.113.9"})
        expect(s == 200, "loopback client with a forwarded header is still the loopback client", [s, b])
        # bound to loopback only
        listening = [l.split() for l in open("/proc/net/tcp").read().splitlines()[1:]]
        mine = [l[1] for l in listening if l[3] == "0A" and int(l[1].split(":")[1], 16) == self.p.port]
        expect(mine == ["0100007F:%04X" % self.p.port], "the provider listens on 127.0.0.1 only", mine)
        out.append(f"provider listening sockets: {mine} (127.0.0.1 only)")
        expect(os.geteuid() != 0 and self.p.ready["uid"] == os.geteuid(), "the provider runs as the unprivileged test account", self.p.ready)
        out.append(f"provider uid {self.p.ready['uid']} (not root)")
        return "; ".join(out)

    def no_generic_endpoints(self):
        out = []
        for app in APPS:
            for method, path in (("POST", "/api/exec"), ("POST", "/api/run"), ("POST", "/api/command"), ("POST", "/api/shell"), ("POST", "/api/start"),
                                 ("GET", "/api/agents"), ("POST", "/api/agent/session"), ("GET", "/api/agent/processes"), ("POST", "/api/session/run")):
                s, b = self.req(app, method, path, {} if method == "POST" else None, window=self.window[app])
                expect(s in (404, 422) and not (isinstance(b, dict) and "id" in b), f"{app} {method} {path}", [s, b])
        out.append(f"{len(APPS)} apps x 9 paths (/api/{{exec,run,command,shell,start}}, /api/agents, /api/agent/*, /api/session/run) -> 404 or 422, none ran anything")
        s, b = self.req("terminal", "POST", "/api/session", {"command": "id"}, window=self.window["terminal"])
        expect(s == 422 and b.get("code") == "no-options", "a session takes no command", [s, b])
        out.append("POST /api/session with {command} -> 422 no-options")
        s, b = self.req("terminal", "POST", "/api/session", {"command": "id"}, code=False, window=self.window["terminal"])
        expect(s == 401, "unauthenticated", [s, b])
        out.append("unauthenticated POST /api/session -> 401")
        return "; ".join(out)

    # ---- service group: Processes ------------------------------------------------------------------------------------------
    def processes_machine(self):
        s, m = self.req("processes", "GET", "/api/machine")
        expect(s == 200, "machine", [s, m])
        meminfo = {l.split(":")[0]: int(l.split(":")[1].split()[0]) for l in open("/proc/meminfo")}
        un = os.uname()
        expect(m["boot_id"] == BOOT_ID and m["kernel"] == un.release and m["cpus"] == os.cpu_count() and m["mem_total_kb"] == meminfo["MemTotal"],
               "machine facts equal what /proc says", m)
        expect(0 < m["mem_available_kb"] <= m["mem_total_kb"] and len(m["load"]) == 3 and m["uptime_s"] > 0, "readings are plausible", m)
        return f"GET /api/machine -> 200: kernel {m['kernel']}, {m['cpus']} CPUs, MemTotal {m['mem_total_kb']} kB (= /proc/meminfo), boot_id = this boot, load {m['load'][0]:.2f}"

    def processes_snapshot(self):
        s, snap = self.req("processes", "GET", "/api/processes")
        expect(s == 200 and snap["scope"] == {"uid": os.geteuid(), "tree": True}, "snapshot with its scope", [s, snap.get("scope") if isinstance(snap, dict) else snap])
        rows = {r["pid"]: r for r in snap["processes"]}
        out = []
        for label, pid in self.p.fixtures.items():
            expect(pid in rows, f"fixture {label} (pid {pid}) is listed", sorted(rows))
            expect(rows[pid]["id"] == identity_of(pid), f"{label} identity equals the one read from /proc independently", [rows[pid]["id"], identity_of(pid)])
            expect(rows[pid]["managed"] == (label != "a7-watcher"), f"{label} managed flag", rows[pid])
        expect(self.p.pid in rows and rows[self.p.pid]["name"].startswith("python"), "the provider itself is in its tree", sorted(rows))
        out.append(f"{len(rows)} processes in the provider's tree; fixtures {sorted(self.p.fixtures.values())} listed with /proc-verified identities; managed only for the controllable ones (the observe-only watcher is not)")
        # the scope: nothing outside the provider's tree
        for pid in rows:
            if pid == self.p.pid or not alive(pid):
                continue
            chain, cur = [], pid
            for _ in range(32):
                raw = open(f"/proc/{cur}/stat", "rb").read().decode()
                cur = int(raw[raw.rindex(")") + 2:].split()[1])
                chain.append(cur)
                if cur == self.p.pid or cur <= 1:
                    break
            expect(self.p.pid in chain, f"pid {pid} descends from the provider", chain)
        outsider = subprocess.Popen(["/bin/sleep", "300"], stdin=subprocess.DEVNULL)
        try:
            for who, pid in (("this harness", os.getpid()), ("an unrelated sleep started by the harness", outsider.pid), ("the node", self.node.proc.pid)):
                expect(pid not in rows, f"{who} (pid {pid}) is not in the snapshot", pid)
            order = [(-r["cpu_ticks"], r["pid"]) for r in snap["processes"]]
            expect(order == sorted(order), "busiest first, ties by lower PID", order[:6])
            out.append("every row descends from the provider; the harness, the node and an unrelated sleep are absent; sorted busiest first, ties by lower PID")
            self.outsider = outsider
            self.rows = rows
        except Exception:
            outsider.kill()
            raise
        return "; ".join(out)

    def processes_endings(self):
        out = []
        sleeper, stubborn, watcher = (self.p.fixtures[k] for k in ("a7-sleeper", "a7-stubborn", "a7-watcher"))
        ids = {k: identity_of(v) for k, v in self.p.fixtures.items()}
        base = "/api/processes/"
        # refusals first
        s, b = self.req("processes", "POST", base + ids["a7-sleeper"] + "/terminate", {})
        expect(s == 422 and b["code"] == "confirm-required" and alive(sleeper), "no confirmation", [s, b])
        s, b = self.req("processes", "POST", base + ids["a7-sleeper"] + "/terminate", {"confirm": False})
        expect(s == 422 and alive(sleeper), "confirm false", [s, b])
        s, b = self.req("processes", "POST", base + "not-an-identity/terminate", {"confirm": True})
        expect(s == 422 and b["code"] == "bad-identity", "malformed identity", [s, b])
        out.append("no / false confirmation -> 422 and the process lives; malformed identity -> 422")
        s, b = self.req("processes", "POST", base + ids["a7-watcher"] + "/terminate", {"confirm": True})
        expect(s == 403 and b["error"] == "not-managed" and alive(watcher), "observe-only fixture", [s, b])
        s, b = self.req("processes", "POST", base + identity_of(self.outsider.pid) + "/force-terminate", {"confirm": True})
        expect(s == 403 and b["error"] == "not-managed" and alive(self.outsider.pid), "an arbitrary owned process", [s, b])
        s, b = self.req("processes", "POST", base + identity_of(os.getpid()) + "/force-terminate", {"confirm": True})
        expect(s == 403 and alive(os.getpid()), "this harness's own pid", [s, b])
        s, b = self.req("processes", "POST", base + identity_of(self.node.proc.pid) + "/terminate", {"confirm": True})
        expect(s == 403 and alive(self.node.proc.pid), "the node's pid", [s, b])
        out.append("observe-only fixture, an unrelated sleep, the harness and the node, each with a correct identity and confirm:true -> 403 not-managed, all still alive")
        pid, start = ids["a7-sleeper"].split("-")[1:]
        s, b = self.req("processes", "POST", base + f"{BOOT_ID[:8]}-{pid}-{int(start) + 1}/terminate", {"confirm": True})
        expect(s == 409 and b["error"] == "stale-identity" and alive(sleeper), "a PID with the wrong start time", [s, b])
        s, b = self.req("processes", "POST", base + f"deadbeef-{pid}-{start}/terminate", {"confirm": True})
        expect(s == 409 and alive(sleeper), "another boot", [s, b])
        out.append("right PID, wrong start time -> 409 stale-identity; another boot id -> 409; process still alive")
        self.outsider.kill()
        self.outsider.wait()
        # the endings, for real
        s, b = self.req("processes", "POST", base + ids["a7-sleeper"] + "/terminate", {"confirm": True})
        expect(s == 200 and b["signal"] == "SIGTERM" and b["ended"] and b["exit"] == -signal.SIGTERM and not alive(sleeper), "terminate", [s, b])
        s, b = self.req("processes", "POST", base + ids["a7-sleeper"] + "/terminate", {"confirm": True})
        expect(s == 409, "ending it twice", [s, b])
        out.append(f"TERMINATE a7-sleeper (pid {sleeper}) -> 200 SIGTERM, exit -15, pid gone from /proc; again -> 409 stale-identity")
        s, b = self.req("processes", "POST", base + ids["a7-stubborn"] + "/terminate", {"confirm": True})
        expect(s == 200 and b["signal"] == "SIGTERM" and b["ended"] is False and alive(stubborn), "terminate is not silently escalated", [s, b])
        s, b = self.req("processes", "POST", base + ids["a7-stubborn"] + "/force-terminate", {"confirm": True})
        expect(s == 200 and b["signal"] == "SIGKILL" and b["ended"] and not alive(stubborn), "force terminate", [s, b])
        out.append(f"a7-stubborn (ignores SIGTERM, pid {stubborn}): TERMINATE -> 200 ended=false, still alive; FORCE TERMINATE -> 200 SIGKILL ended, pid gone (never silently escalated)")
        s, snap = self.req("processes", "GET", "/api/processes")
        gone = {sleeper, stubborn} & {r["pid"] for r in snap["processes"]}
        expect(not gone and watcher in {r["pid"] for r in snap["processes"]}, "the snapshot reflects the endings", sorted(gone))
        out.append("the next snapshot lacks both, and still lists the observe-only watcher")
        return "; ".join(out)

    def processes_lifecycle(self):
        """The same fixture ended from several requests at once, and one that ends by itself: each ended exactly once, reaped, never a zombie."""
        out = []
        base = "/api/processes/"
        race, quick = self.p.fixtures["a7-race"], self.p.fixtures["a7-quick"]
        ident = identity_of(race)
        results, lock = [], threading.Lock()

        def hit(how):
            r = self.req("processes", "POST", base + ident + "/" + how, {"confirm": True})
            with lock:
                results.append((how, r[0], r[1]))

        threads = [threading.Thread(target=hit, args=(how,)) for how in ("terminate", "force-terminate") * 4]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        statuses = sorted(s for _, s, _ in results)
        expect(all(s in (200, 409) for s in statuses) and statuses.count(200) == 1, "exactly one of eight concurrent endings acted", results)
        expect(not os.path.exists(f"/proc/{race}"), "the raced fixture is gone and reaped (no zombie, no /proc entry)", race)
        winner = next(how for how, s, _ in results if s == 200)
        out.append(f"8 concurrent TERMINATE/FORCE requests for one identity (pid {race}): statuses {statuses} (exactly one 200, by {winner}); the pid has no /proc entry, so it was reaped exactly once")
        # one that ends by itself (sleep 3): reaped by the provider under its lock, not left a zombie, its identity stale afterwards
        open(self.p.quick_flag, "w").close()  # the fixture's own condition for ending
        deadline = time.time() + 15
        while alive(quick) and time.time() < deadline:
            time.sleep(0.2)
        expect(not alive(quick), "the self-ending fixture ended", quick)
        s, snap = self.req("processes", "GET", "/api/processes")
        expect(s == 200 and quick not in {r["pid"] for r in snap["processes"]}, "the snapshot does not list an ended fixture", s)
        expect(not os.path.exists(f"/proc/{quick}"), "the self-ended fixture was reaped by the provider (no zombie)", quick)
        s, b = self.req("processes", "POST", base + f"{BOOT_ID[:8]}-{quick}-{int(ident.split('-')[2]) - 1}/terminate", {"confirm": True})
        expect(s == 409, "an identity that matches no owned child (right pid number, wrong start) is stale", [s, b])
        zombies = [p for p in os.listdir("/proc") if p.isdigit() and zombie(int(p)) and pgid_ppid(int(p))[1] == self.p.pid]
        expect(not zombies, "no zombie child of the provider", zombies)
        out.append("a7-quick ended by itself (its flag appeared): not listed afterwards, no /proc entry (reaped), no zombie child of the provider")
        return "; ".join(out)

    # ---- service group: Services -------------------------------------------------------------------------------------------
    def services_refusals(self):
        out = []
        s, b = self.req("services", "GET", "/api/services/ssh.service")
        expect(s == 403 and b["error"] == "service-not-approved", "an unapproved unit", [s, b])
        out.append("GET /api/services/ssh.service (not on the operator's allowlist) -> 403 service-not-approved")
        for bad in ("a%20b.service", "x;rm.service"):
            s, b = self.req("services", "GET", "/api/services/" + bad)
            expect(s == 422 and b["code"] == "bad-service", f"bad name {bad}", [s, b])
        out.append("a name with a space or ';' -> 422 bad-service")
        for method, path in (("POST", "/api/services"), ("PUT", "/api/services/cron.service"), ("POST", "/api/services/cron.service/start"),
                             ("DELETE", "/api/services/cron.service"), ("POST", "/api/services/cron.service/stop")):
            s, b = self.req("services", method, path, {} if method != "DELETE" else None)
            expect(s == 404, f"services {method} {path}", [s, b])
        out.append("POST/PUT/DELETE and start/stop on a service -> 404 (read-only)")
        return "; ".join(out)

    @staticmethod
    def check_unit_record(u, expect_ok):
        """A unit record must carry real loaded/active/sub, or a named failure: never just a name."""
        expect(isinstance(u.get("ok"), bool) and u["ok"] == expect_ok, f"{u.get('unit')} ok flag", u)
        if expect_ok:
            expect(u["load"] == "loaded" and u["active"] in ("active", "inactive", "activating", "deactivating", "failed")
                   and isinstance(u["sub"], str) and u["sub"], f"{u['unit']}: real loaded/active/sub", u)
        else:
            expect(isinstance(u.get("error"), str) and u["error"] and u.get("load") != "loaded" and u.get("active") is None,
                   f"{u['unit']}: a named failure with its load state", u)

    def services_status(self):
        """Approved service status through the host's systemd. WSL here did not boot with systemd: explicitly blocked."""
        s, b = self.req("services", "GET", "/api/services")
        if s == 503 and b.get("provider_error") == "service-manager-unavailable":
            not_dir = not os.path.isdir("/run/systemd/system")
            booted = subprocess.run(["systemctl", "is-system-running"], capture_output=True, text=True, timeout=10).stdout.strip()
            s2, b2 = self.req("services", "GET", "/api/services/cron.service")
            expect(not_dir and s2 == 503 and b2.get("provider_error") == "service-manager-unavailable", "the single-unit route reports the same absence", [s2, b2])
            raise Blocked(f"approved systemd status cannot be read on this host: GET /api/services and /api/services/cron.service -> 503 {b['code']} ({b['error']}); "
                          f"independently, /run/systemd/system is not a directory and `systemctl is-system-running` says {booted!r}. "
                          "WSL settings were not changed and nothing is simulated. The systemd backend has not run against a unit.")
        # a host that did boot systemd: assert the provider's records against `systemctl show` read independently
        expect(s == 200 and b["manager"]["available"] and b["manager"]["kind"] == "systemd", "services status", [s, b])
        units = {u["unit"]: u for u in b["services"]}
        expect(sorted(units) == sorted(["cron.service", "a7-fixture.service"]), "exactly the approved units, one record each", sorted(units))
        for name, u in units.items():
            show = {}
            for line in subprocess.run(["systemctl", "show", "--no-pager", "--property=LoadState,ActiveState,SubState", "--", name],
                                       capture_output=True, text=True, timeout=10).stdout.splitlines():
                k, _, v = line.partition("=")
                show[k] = v
            if show.get("LoadState") == "loaded":
                self.check_unit_record(u, True)
                expect((u["load"], u["active"], u["sub"]) == (show["LoadState"], show["ActiveState"], show["SubState"]), f"{name} matches systemctl", [u, show])
            else:
                self.check_unit_record(u, False)
        expect(b["failed"] == sum(1 for u in units.values() if not u["ok"]), "the failure count", b)
        return "systemd records equal an independent `systemctl show`: " + json.dumps(units)[:300]

    def services_scm(self):
        """Approved service status from the Windows Service Control Manager of this machine, through a scoped, read-only
        provider (WSL interop, `Get-CimInstance Win32_Service`), compared with an independent `sc.exe` read, before and after."""
        try:
            stopped = stopped_scm_service()
            names = {n: sc_read(n) for n in ("EventLog", stopped, "a7-no-such-service")}
        except (OSError, AttributeError, subprocess.TimeoutExpired) as e:
            raise Blocked(f"Windows interop is not usable from this WSL ({type(e).__name__}: {e})")
        expect(names["EventLog"] and names[stopped] and names["a7-no-such-service"] is None,
               "the independent read finds the real services and not the fake", names)
        self.scm_stopped = stopped
        sc = Provider(self.scratch, "scm", services={"manager": "windows-scm", "allow": list(names)}, fixtures=[])
        self.extra_providers.append(sc)
        self.logs.append(sc.log_path)
        self.secrets_seen.append(sc.token)
        self.configure("services", sc.url, sc.token, lambda s, b: s == 200 and b.get("manager", {}).get("kind") == "windows-scm", "scm")
        try:
            out = []
            s, b = self.req("services", "GET", "/api/services")
            expect(s == 200 and b["manager"] == {"kind": "windows-scm", "available": True, "reason": None}, "SCM manager answers", [s, b])
            recs = {u["unit"]: u for u in b["services"]}
            expect(sorted(recs) == sorted(names), "one record per approved name, failures included", sorted(recs))
            for name in ("EventLog", stopped):
                u, ind = recs[name], names[name]
                self.check_unit_record(u, True)
                expect((u["active"], u["sub"]) == SC_STATES[ind["state"]], f"{name}: active/sub equal the independent sc.exe state {ind['state']}", [u, ind])
                expect(u["enabled"] == SC_START[ind["start"]] and u["main_pid"] == ind["pid"], f"{name}: start mode and PID equal sc.exe", [u, ind])
                out.append(f"{name}: {u['load']}/{u['active']}/{u['sub']}, start {u['enabled']}, pid {u['main_pid']} (sc.exe: state {ind['state']}, pid {ind['pid']})")
            expect(recs["EventLog"]["sub"] == "running" and recs["EventLog"]["main_pid"] > 0, "EventLog is running with a real PID", recs["EventLog"])
            expect(recs[stopped]["sub"] == "stopped", f"{stopped} is an installed, stopped service", recs[stopped])
            missing = recs["a7-no-such-service"]
            self.check_unit_record(missing, False)
            expect(missing["load"] == "not-found" and b["failed"] == 1, "the missing name is its own failure; the others still answer", [missing, b["failed"]])
            out.append(f"a7-no-such-service: ok=false load={missing['load']} error={missing['error']!r}; failed={b['failed']}, the other two still answered")
            s, one = self.req("services", "GET", "/api/services/EventLog")
            expect(s == 200 and one["unit"] == "EventLog" and one["ok"] and one["sub"] == "running", "single-unit route", [s, one])
            s, one = self.req("services", "GET", "/api/services/a7-no-such-service")
            expect(s == 200 and one["ok"] is False and one["load"] == "not-found", "single-unit failure is exposed", [s, one])
            s, b2 = self.req("services", "GET", "/api/services/Dnscache")
            expect(s == 403 and b2["error"] == "service-not-approved", "an unapproved real service name is refused", [s, b2])
            for method, path in (("POST", "/api/services/EventLog/stop"), ("POST", f"/api/services/{stopped}/start"), ("PUT", f"/api/services/{stopped}"), ("DELETE", "/api/services/EventLog")):
                s, b3 = self.req("services", method, path, {} if method != "DELETE" else None)
                expect(s == 404, f"{method} {path} does not exist", [s, b3])
            out.append("GET one real unit 200; one missing unit 200 ok=false; Dnscache (a real service, not approved) 403; start/stop/put/delete 404")
            after = {n: sc_read(n) for n in names}
            expect(after == names, "no service changed state, PID or start type across the checks", [names, after])
            out.append("independent sc.exe reads of all three names are identical before and after: nothing was modified")
            return "Windows SCM via WSL interop (the Windows host's services, not WSL's systemd), no elevation requested: " + "; ".join(out)
        finally:
            self.good("services")

    def scm_config_refused(self):
        """A service allowlist that could carry a PowerShell fragment, or a manager the provider does not know, stops the provider at start."""
        out = []
        for label, services in (("a quote and a command", {"manager": "windows-scm", "allow": ["x'; Stop-Service y; '"]}),
                                ("a space", {"manager": "windows-scm", "allow": ["Print Spooler"]}),
                                ("a systemd name on the SCM backend", {"manager": "windows-scm", "allow": ["cron.service/../x"]}),
                                ("an unknown manager", {"manager": "sc-exe-anything", "allow": ["EventLog"]})):
            d = os.path.join(self.scratch, "bad-" + secrets.token_hex(4))
            os.makedirs(d, mode=0o700)
            cfg = {"token_sha256": sha256_bytes(secrets.token_bytes(8)), "services": services, "terminal": {"command": ["/bin/true"], "cwd": d}}
            path = os.path.join(d, "p.json")
            json.dump(cfg, open(path, "w"))
            r = subprocess.run([sys.executable, "-I", os.path.join(HERE, "provider", "host_provider.py"), "--config", path], capture_output=True, text=True,
                               timeout=20, stdin=subprocess.DEVNULL)
            expect(r.returncode != 0 and ("services" in r.stderr or "manager" in r.stderr), f"provider refuses {label}", [r.returncode, r.stderr[-200:]])
            out.append(f"{label} -> provider exits {r.returncode}")
        return "; ".join(out)

    # ---- service group: Terminal -------------------------------------------------------------------------------------------
    def drain(self, sid, window, after, until, timeout=8):
        buf, off, end = "", after, time.time() + timeout
        while time.time() < end:
            s, b = self.req("terminal", "GET", f"/api/session/{sid}/output?after={off}", window=window)
            expect(s == 200, "output", [s, b])
            buf += unb64(b["data"])
            off = b["next"]
            if until(buf):
                return buf, off, b
            if b["state"] != "running":
                return buf, off, b
        raise AssertionError(f"output never satisfied the check: {buf!r}")

    def send(self, sid, window, text):
        s, b = self.req("terminal", "POST", f"/api/session/{sid}/input", {"data": b64(text)}, window=window)
        expect(s == 200 and b["accepted"] == len(text.encode()), "input accepted", [s, b])

    def terminal_session(self):
        w = self.window["terminal"]
        out = []
        s, b = self.req("terminal", "GET", "/api/session")
        expect(s == 200 and b == {"available": True}, "availability", [s, b])
        s, b = self.req("terminal", "POST", "/api/session")
        expect(s == 400 and b["code"] == "bad-window", "a session needs a window", [s, b])
        s, b = self.req("terminal", "POST", "/api/session", window=w)
        expect(s == 201 and b["reconnected"] is False, "open", [s, b])
        sid = b["id"]
        self.sid = sid
        buf, off, _ = self.drain(sid, w, 0, lambda t: "a7-fixture ready" in t)
        out.append("POST /api/session (x-window) -> 201; the fixture says 'a7-fixture ready' through the PTY")
        self.send(sid, w, "size\n")
        buf, off, _ = self.drain(sid, w, off, lambda t: "size: 24 80" in t)
        out.append("input 'size' -> output 'size: 24 80' (a real tty answers stty)")
        s, b = self.req("terminal", "POST", f"/api/session/{sid}/resize", {"rows": 40, "cols": 100}, window=w)
        expect(s == 200, "resize", [s, b])
        self.send(sid, w, "size\n")
        buf, off, _ = self.drain(sid, w, off, lambda t: "size: 40 100" in t)
        out.append("resize 40x100 -> 'size: 40 100'")
        self.send(sid, w, "uid\n")
        buf, off, _ = self.drain(sid, w, off, lambda t: f"uid: {os.geteuid()}" in t)
        expect("uid: 0" not in buf, "never root", buf)
        out.append(f"'uid' -> uid: {os.geteuid()} (the provider's own unprivileged account)")
        self.send(sid, w, "hello\n")
        buf, off, _ = self.drain(sid, w, off, lambda t: "echo:hello" in t)
        s, b = self.req("terminal", "POST", "/api/session", window=w)
        expect(s == 200 and b["reconnected"] is True and b["id"] == sid, "reconnect gets the same session", [s, b])
        replay, _, _ = self.drain(sid, w, 0, lambda t: "echo:hello" in t)
        expect("a7-fixture ready" in replay, "reconnect replays what was said", replay)
        out.append("POST /api/session again for the same window -> 200 reconnected, same id; output from offset 0 replays the whole session")
        # limits
        s, b = self.req("terminal", "POST", f"/api/session/{sid}/input", {"data": b64("x" * 5000)}, window=w)
        expect(s == 413, "oversized input", [s, b])
        s, b = self.req("terminal", "POST", f"/api/session/{sid}/input", {"data": "***"}, window=w)
        expect(s == 422 and b["code"] == "bad-input", "non-base64 input", [s, b])
        s, b = self.req("terminal", "POST", f"/api/session/{sid}/resize", {"rows": 0, "cols": 80}, window=w)
        expect(s == 422, "resize 0 rows", [s, b])
        s, b = self.req("terminal", "POST", f"/api/session/{sid}/resize", {"rows": 24.5, "cols": 80}, window=w)
        expect(s == 422, "fractional rows", [s, b])
        out.append("5000-byte input -> 413 (provider bound 4096); non-base64 -> 422; 0 rows and 24.5 rows -> 422")
        # scoping: another window, another principal, no credential
        other = "win-" + secrets.token_hex(8)
        for method, path, body in (("GET", f"/api/session/{sid}/output?after=0", None), ("POST", f"/api/session/{sid}/input", {"data": b64("uid\n")}),
                                   ("POST", f"/api/session/{sid}/resize", {"rows": 10, "cols": 10}), ("DELETE", f"/api/session/{sid}", None)):
            s, b = self.req("terminal", method, path, body, window=other)
            expect(s == 404, f"another window: {method} {path}", [s, b])
        s, b = self.req("terminal", "GET", f"/api/session/{sid}/output?after=0", code=False, window=w)
        expect(s == 401, "no credential", [s, b])
        out.append("another window: output, input, resize and DELETE of this session -> 404 (no hint it exists); no credential -> 401")
        # one window one session; a third window is refused at the cap (two sessions)
        s, b = self.req("terminal", "POST", "/api/session", window=other)
        expect(s == 201, "second window opens its own", [s, b])
        sid2 = b["id"]
        s, b = self.req("terminal", "POST", "/api/session", window="win-" + secrets.token_hex(8))
        expect(s == 429, "the cap", [s, b])
        out.append("a second window opens its own session (201); a third is refused at the configured cap of 2 (429)")
        s, b = self.req("terminal", "DELETE", f"/api/session/{sid2}", window=other)
        expect(s == 200 and b["closed"], "close the second", [s, b])
        return "; ".join(out)

    def terminal_principal(self):
        """Changing the operator's access code changes the principal: the old principal's window is no longer reachable."""
        w, sid = self.window["terminal"], self.sid
        old = self.codes["terminal"]
        new = secrets.token_hex(32)
        self.secrets_seen.append(new)
        rc, o = self.node.cli("secret", "set", "terminal", "ADMIN_TOKEN_SHA256", stdin=sha256_bytes(new.encode()))
        expect(rc == 0, "secret set", o)
        self.codes["terminal"] = new
        started = time.time()
        while time.time() - started < 30:
            s, b = self.node.call("GET", self.url("terminal", "/api/session"), bearer="Bearer " + new)
            if s == 200:
                break
            time.sleep(0.1)
        s, b = self.node.call("GET", self.url("terminal", f"/api/session/{sid}/output?after=0"), bearer="Bearer " + old, headers={"x-window": w})
        expect(s == 401, "the old code is refused", [s, b])
        s, b = self.req("terminal", "GET", f"/api/session/{sid}/output?after=0", window=w)
        expect(s == 404, "the new principal, same window id, cannot see the old principal's session", [s, b])
        s, b = self.req("terminal", "POST", "/api/session", window=w)
        expect(s == 201 and b["id"] != sid, "the new principal opens its own", [s, b])
        mine = b["id"]
        self.req("terminal", "DELETE", f"/api/session/{mine}", window=w)
        before = self.p.stats()["sessions_reaped"]
        time.sleep(9)  # nothing can poll the old principal's session now: the provider's lease reaps it (6 s)
        expect(self.p.stats()["sessions_reaped"] > before, "the orphaned session was reaped", before)
        return ("access code changed: the old code -> 401; the new code with the same window id -> 404 on the old session and 201 on a session of its own "
                "(sessions are scoped by principal and window); the old principal's session, unreachable, was reaped by the provider's lease")

    def terminal_end_and_lease(self):
        out = []
        # the old principal's session is still on the provider: only its lease or its teardown ends it. Count the PTY children now.
        def shells():
            n = 0
            for pid in os.listdir("/proc"):
                if pid.isdigit():
                    try:
                        if b"fixture-terminal.sh" in open(f"/proc/{pid}/cmdline", "rb").read():
                            n += 1
                    except OSError:
                        pass
            return n

        w = self.window["terminal"]
        s, b = self.req("terminal", "POST", "/api/session", window=w)
        sid = b["id"]
        buf, off, _ = self.drain(sid, w, 0, lambda t: "ready" in t)
        self.send(sid, w, "exit\n")
        buf, off, last = self.drain(sid, w, off, lambda t: "bye" in t)
        deadline = time.time() + 5
        while last["state"] == "running" and time.time() < deadline:
            time.sleep(0.2)
            last = self.req("terminal", "GET", f"/api/session/{sid}/output?after={off}", window=w)[1]
        expect(last["state"] == "exited" and last["exit"] == 3, "the fixture's exit code comes through", last)
        s, b = self.req("terminal", "POST", f"/api/session/{sid}/input", {"data": b64("uid\n")}, window=w)
        expect(s == 409, "no input after exit", [s, b])
        s, b = self.req("terminal", "DELETE", f"/api/session/{sid}", window=w)
        expect(s == 200, "teardown after exit", [s, b])
        s, b = self.req("terminal", "GET", f"/api/session/{sid}/output?after=0", window=w)
        expect(s == 404, "gone after teardown", [s, b])
        out.append("input 'exit' -> 'bye', state=exited, exit 3; input after exit -> 409; DELETE -> 200; the session is then 404")
        # teardown leaves no child
        s, b = self.req("terminal", "POST", "/api/session", window=w)
        sid = b["id"]
        self.drain(sid, w, 0, lambda t: "ready" in t)
        n_open = shells()
        s, _ = self.req("terminal", "DELETE", f"/api/session/{sid}", window=w)
        time.sleep(0.5)
        expect(shells() < n_open, "DELETE removed the fixture process", [n_open, shells()])
        out.append(f"fixture processes on the host: {n_open} while open, {shells()} after DELETE")
        # lease: stop polling and the provider reaps it (lease_seconds = 6)
        s, b = self.req("terminal", "POST", "/api/session", window=w)
        sid = b["id"]
        self.drain(sid, w, 0, lambda t: "ready" in t)
        n_open = shells()
        reaped_before = self.p.stats()["sessions_reaped"]
        time.sleep(9)
        expect(shells() < n_open, "the lease expired and the provider reaped it", [n_open, shells()])
        s, b = self.req("terminal", "GET", f"/api/session/{sid}/output?after=0", window=w)
        expect(s == 404, "reaped session is gone", [s, b])
        reaped = self.p.stats()["sessions_reaped"]
        expect(reaped > reaped_before, "provider counted a reaped session", [reaped_before, reaped])
        out.append(f"no poll for 9 s (lease 6 s): fixture process gone, session 404, provider sessions_reaped={reaped}")
        return "; ".join(out)

    def terminal_group(self):
        """Process-group teardown is exact and complete; resize is the kernel's own SIGWINCH; close racing input is safe."""
        out = []
        wa, wb = f"win-{self.run_id}-ga", f"win-{self.run_id}-gb"
        outsider = subprocess.Popen(["/bin/sleep", "303"], stdin=subprocess.DEVNULL)
        try:
            def open_bg(w):
                s, b = self.req("terminal", "POST", "/api/session", window=w)
                expect(s == 201, "open", [s, b])
                sid = b["id"]
                buf, off, _ = self.drain(sid, w, 0, lambda t: "ready" in t)
                self.send(sid, w, "bg\n")
                buf, off, _ = self.drain(sid, w, off, lambda t: re.search(r"bg: \d+", t) is not None)
                pid = int(re.search(r"bg: (\d+)", buf).group(1))
                pgid, leader = pgid_ppid(pid)
                expect(alive(pid) and alive(leader) and pgid == leader, "the background child is in its session's group", [pid, pgid, leader])
                return sid, off, pid, leader

            sa, offa, bga, leadera = open_bg(wa)
            sb, offb, bgb, leaderb = open_bg(wb)
            expect(leadera != leaderb and pgid_ppid(bga)[0] != pgid_ppid(bgb)[0], "two sessions, two groups", [leadera, leaderb])
            out.append(f"two sessions each started a background `sleep 300` (ignoring SIGHUP) in their own group (leaders {leadera}, {leaderb}; children {bga}, {bgb})")
            # resize: only TIOCSWINSZ; the fixture traps SIGWINCH and reports the size it then sees
            s, b = self.req("terminal", "POST", f"/api/session/{sa}/resize", {"rows": 31, "cols": 77}, window=wa)
            expect(s == 200, "resize", [s, b])
            buf, offa, _ = self.drain(sa, wa, offa, lambda t: "winch: 31 77" in t)
            out.append("resize 31x77 -> the fixture's SIGWINCH trap reports 'winch: 31 77' (the kernel delivered it; the provider sends no signal of its own)")
            # closing A ends A's whole group, and only A's
            s, b = self.req("terminal", "DELETE", f"/api/session/{sa}", window=wa)
            expect(s == 200, "close A", [s, b])
            time.sleep(0.3)
            expect(not os.path.exists(f"/proc/{leadera}") and not os.path.exists(f"/proc/{bga}"), "A's leader is reaped and A's background child is gone", [leadera, bga])
            expect(alive(bgb) and alive(leaderb) and alive(outsider.pid), "B's group and an unrelated sleep were not touched", [bgb, leaderb, outsider.pid])
            out.append("DELETE A (SIGHUP is ignored by the child, so SIGKILL to the group did it): A's leader reaped (no /proc entry) and A's background child gone; B's group and an unrelated sleep untouched")
            # B's leader exits by itself: the provider keeps it unreaped (a zombie pins the group) until its lease ends the group
            self.send(sb, wb, "exit\n")
            buf, offb, last = self.drain(sb, wb, offb, lambda t: "bye" in t)
            deadline = time.time() + 5
            while last["state"] == "running" and time.time() < deadline:
                time.sleep(0.2)
                last = self.req("terminal", "GET", f"/api/session/{sb}/output?after={offb}", window=wb)[1]
            expect(last["state"] == "exited" and last["exit"] == 3, "B's leader exit status is read without reaping it", last)
            expect(zombie(leaderb) and alive(bgb), "the exited leader is held unreaped and the group's other member is still running", [leaderb, bgb])
            out.append(f"B's leader exited by itself (status 3 read via waitid WNOWAIT): leader {leaderb} is held as an unreaped zombie, child {bgb} still runs")
            time.sleep(9)  # no polling: the lease ends the group
            expect(not os.path.exists(f"/proc/{leaderb}") and not os.path.exists(f"/proc/{bgb}"), "the lease ended the group and reaped the leader", [leaderb, bgb])
            expect(alive(outsider.pid), "still, an unrelated sleep is untouched", outsider.pid)
            out.append("after the lease (6 s, no poll): leader reaped and child killed; the unrelated sleep is still alive")
            # a close racing input and output on the same session
            wc = f"win-{self.run_id}-gc"
            s, b = self.req("terminal", "POST", "/api/session", window=wc)
            sc_id = b["id"]
            self.drain(sc_id, wc, 0, lambda t: "ready" in t)
            seen, lock, stop = [], threading.Lock(), threading.Event()

            def hammer(kind):
                while not stop.is_set():
                    if kind == "input":
                        r = self.req("terminal", "POST", f"/api/session/{sc_id}/input", {"data": b64("echo\n")}, window=wc)
                    elif kind == "resize":
                        r = self.req("terminal", "POST", f"/api/session/{sc_id}/resize", {"rows": 20, "cols": 60}, window=wc)
                    else:
                        r = self.req("terminal", "GET", f"/api/session/{sc_id}/output?after=0", window=wc)
                    with lock:
                        seen.append((kind, r[0]))
                    if r[0] in (404, 409):
                        return

            threads = [threading.Thread(target=hammer, args=(k,)) for k in ("input", "input", "resize", "output")]
            for t in threads:
                t.start()
            time.sleep(0.4)
            s, b = self.req("terminal", "DELETE", f"/api/session/{sc_id}", window=wc)
            expect(s == 200, "close during traffic", [s, b])
            stop.set()
            for t in threads:
                t.join(15)
            codes = sorted({c for _, c in seen})
            expect(all(c in (200, 404, 409) for c in codes) and len(seen) > 8, "every racing request got a clean answer (no 5xx)", seen[-6:])
            s, m = self.p.direct("GET", "/v1/machine")
            expect(s == 200, "the provider still answers", s)
            out.append(f"close racing {len(seen)} input/resize/output requests on one session: statuses {codes}, no 5xx, provider still answering")
            return "; ".join(out)
        finally:
            outsider.kill()
            outsider.wait()

    # ---- service group: launcher, assets, restart ----------------------------------------------------------------------------
    def launcher(self):
        s, reg = self.node.call("GET", "/apps/apps/api/apps")
        expect(s == 200 and isinstance(reg, list), "registry", [s, reg])
        entries = {e["key"]: e["value"] for e in reg}
        out = []
        for pin in PINS["apps"]:
            e = entries.get(pin["app"])
            expect(e and e["title"] == pin["launcher"]["title"] and e["url"] == pin["launcher"]["url"], f"{pin['app']} registry entry", e)
            s, body, hdr = self.node.call("GET", e["url"], raw=True)
            expect(s == 200 and b"<html" in body.lower(), f"{e['url']} opens", s)
            rev = self.revisions[pin["app"]]
            expect(hdr.get("x-neocloud-revision") == rev, f"{pin['app']} page is served at the deployed revision", [hdr.get("x-neocloud-revision"), rev])
            out.append(f"{e['title']} {e['url']} opens 200 at {rev}")
        return "; ".join(out)

    def assets(self):
        import re
        out = 0
        for pin in PINS["apps"]:
            app = pin["app"]
            tree = os.path.join(self.scratch, "src", app, "public")
            s, body, _ = self.node.call("GET", self.url(app, "/"), raw=True)
            for ref in re.findall(rb'(?:src|href)="(\./[^"]+\.(?:js|css))"', body):
                rel = ref.decode()[2:]
                s, data, hdr = self.node.call("GET", self.url(app, "/" + rel), raw=True)
                expect(s == 200 and data == open(os.path.join(tree, rel), "rb").read(), f"{app} {rel}", [s, hdr.get("content-type")])
                expect(("javascript" in hdr.get("content-type", "")) == rel.endswith(".js"), f"{app} {rel} content type", hdr.get("content-type"))
                out += 1
        return f"{out} local script/stylesheet references across 3 pages: each 200, correct content type, bytes equal to the deployed file (Framework7 vendor files included)"

    def provider_down_and_back(self):
        out = []
        p = self.p
        token = p.token
        p.stop()
        for app in APPS:
            s, b = self.req(app, "GET", PROBES[app])
            expect(s == 503 and b["code"] == CODES[app] and "not answering" in b["error"], f"{app} with the provider stopped", [s, b])
        out.append("provider stopped: all three apps -> 503 'not answering' (a real absence, not a stub)")
        self.p = Provider(self.scratch, "b", token=token)
        self.logs.append(self.p.log_path)
        for app in APPS:
            self.configure(app, self.p.url, token, lambda s, b: self.reached(app, s, b), "reconfigured")
        s, snap = self.req("processes", "GET", "/api/processes")
        expect(s == 200 and self.p.fixtures["a7-sleeper"] in {r["pid"] for r in snap["processes"]}, "new provider's fixtures", s)
        out.append(f"a new provider (port {self.p.port}, same credential, fresh fixtures) is configured the same way: all three apps -> 200 again")
        return "; ".join(out)

    def restart_node(self):
        before = dict(self.revisions)
        self.node.stop()
        self.node.start()
        out = []
        for app in APPS:
            s, body, hdr = self.node.call("GET", self.url(app, "/"), raw=True)
            expect(s == 200 and hdr.get("x-neocloud-revision") == before[app], f"{app} same revision after restart", [s, hdr.get("x-neocloud-revision"), before[app]])
        s, snap = self.req("processes", "GET", "/api/processes")
        expect(s == 200, "processes after restart, no redeploy and no reconfiguration", [s, snap])
        s, b = self.req("terminal", "GET", "/api/session")
        expect(s == 200, "terminal after restart", [s, b])
        s, reg = self.node.call("GET", "/apps/apps/api/apps")
        expect({e["key"] for e in reg} >= set(APPS), "registry persisted", reg)
        out.append(self.inventory("after-restart", ["apps"] + list(APPS)))
        out.append("node restarted on the same data directory: the three apps are live at the same revisions; access code, provider secrets and registry persisted; processes and terminal answer 200")
        return "; ".join(out)

    def hygiene(self):
        """Every resource read must have answered successfully with its real shape, and none may hold a test credential, raw or hashed."""
        creds = list(dict.fromkeys(self.secrets_seen))
        needles = {}
        for i, c in enumerate(creds):
            needles[f"credential {i} (raw)"] = c
            needles[f"credential {i} (sha256)"] = sha256_bytes(c.encode())
        hay = {}
        hay["node.log"] = open(self.node.log_path, errors="replace").read()
        expect(len(hay["node.log"]) > 1000, "node.log is not empty", len(hay["node.log"]))
        for path in self.logs:
            text = open(path, errors="replace").read()
            expect("[provider] listening on 127.0.0.1" in text, f"{os.path.basename(os.path.dirname(path))} log is the provider's", text[:200])
            expect("[provider] error" not in text and "Traceback" not in text, "no provider error or traceback", text[-300:])
            hay[path] = text
        s, reg = self.node.call("GET", "/apps/apps/api/apps")
        expect(s == 200 and isinstance(reg, list) and {e["key"] for e in reg} >= set(APPS), "registry answered with its list", [s, reg])
        hay["registry"] = json.dumps(reg)
        for app in APPS + ("apps",):
            s, logs = self.node.call("GET", f"/api/apps/{app}/logs", control=True)
            expect(s == 200 and isinstance(logs, dict) and isinstance(logs.get("lines"), list), f"{app} logs answered with lines", [s, logs])
            hay[f"{app} logs"] = json.dumps(logs)
            s, names = self.node.call("GET", f"/api/apps/{app}/secrets", control=True)
            expect(s == 200 and isinstance(names, dict) and isinstance(names.get("secrets"), list), f"{app} secrets answered with names", [s, names])
            if app in APPS:
                expect(sorted(names["secrets"]) == ["ADMIN_TOKEN_SHA256", "PROVIDER_TOKEN", "PROVIDER_URL"], f"{app} holds exactly the three operator secrets, listed by name", names)
            else:
                expect(names["secrets"] == [], "the desktop holds no secret", names)
            hay[f"{app} secrets"] = json.dumps(names)
        hay["every JSON answer the harness received"] = "\n".join(f"{m} {p} {body}" for m, p, body in self.node.seen)
        expect(len(self.node.seen) > 200, "the answer sink holds the run's answers", len(self.node.seen))
        for name, text in hay.items():
            hit = [label for label, needle in needles.items() if needle in text]
            expect(not hit, f"{name} holds a test credential", hit)
        total = sum(len(t) for t in hay.values())
        return (f"{len(creds)} test credentials, each raw and as SHA-256 ({len(needles)} needles), absent from node.log, {len(self.logs)} provider logs, the registry, "
                f"5 app log answers, 5 secret-name answers and {len(self.node.seen)} JSON answers received during the run ({total} bytes); every read answered 200 with its expected shape; "
                "the three apps list exactly ADMIN_TOKEN_SHA256, PROVIDER_TOKEN and PROVIDER_URL by name; no provider error or traceback")


NATIVE = [
    ("native", "a provider as a granted native module inside the app's sandbox",
     "not-run: NeoCloud loads no native module until an app carries one in its `.app.ntar` (NEOC-768, decision 040), and the A4 sealed-app/runtime integration is in progress. "
     "This slice reaches the host through a loopback operator process and `@neoc/http` instead. Remaining seam: `native_provider` grant + ABI check + library load for these three apps' `.app.ntar`, "
     "after which `provider.luau` calls the module instead of `@neoc/http` and the loopback rule becomes a sandbox boundary."),
    ("native", "an egress policy that scopes `@neoc/http` to the provider's address",
     "not-run: the grant `@neoc/http` is `any host` (apis.rs, README 'Not yet built'). The loopback-only rule in these apps is enforced by the app's own code (`provider.luau`), "
     "verified by the refusal rows, but a different revision of the same app with the same grant could call elsewhere. Needs a per-app host allowlist in the sandbox (a shared runtime file, not edited here)."),
    ("native", "approved service status through systemd",
     "see the `services` row in the service group: blocked on this host (no booted systemd, WSL settings untouched). The systemd backend (`systemctl show`, load/active/sub asserted per unit against an independent read) "
     "is implemented and has never run against a unit here. The Windows SCM backend is verified separately (`services-scm`), for the Windows host's own services."),
    ("native", "service registration and lifecycle control (Services), per-process priority/limits (Processes)",
     "not-run: out of this slice by instruction (status only; no privilege escalation)."),
    ("native", "WebSocket/streaming transport for Terminal; clipboard confirmations, touch keys, scrollback beyond 64 KiB",
     "not-run: NeoCloud has no streaming responses or WebSockets for apps yet; sessions use long-polled output (2 s) over @neoc/http. The UI files were syntax-checked, not exercised in a browser."),
    ("native", "macOS and Windows providers",
     "not-run: the provider reads /proc and opens a PTY with the pty module; Linux only."),
]


def run_checks(scratch, binary, port):
    provider = Provider(scratch, "a")
    node = Node(binary, scratch, port)
    run = Run(node, provider, scratch, None)
    results, started = [], time.time()

    def record(group, app, step, fn, *args):
        row = {"group": group, "app": app, "step": step}
        try:
            row.update(outcome="pass", detail=fn(*args))
        except Blocked as e:
            row.update(outcome="blocked", detail=str(e))
        except (AssertionError, SystemExit) as e:
            row.update(outcome="fail", detail=str(e))
        except Exception as e:
            row.update(outcome="error", detail=f"{type(e).__name__}: {e}")
        results.append(row)
        print(f"{row['outcome']:<8} {group:<8} {app:<10} {step:<14} {row['detail'][:230]}")
        return row["outcome"] == "pass"

    versions, deployed = {}, []
    before = {"data": node.data}
    with socket.socket() as probe:  # fresh state: the data directory is new and nothing listens on the node's port
        probe.settimeout(1)
        if probe.connect_ex(("127.0.0.1", port)) == 0 or os.path.exists(node.data):
            raise SystemExit(f"not a fresh state: port {port} is in use or {node.data} exists")
    try:
        node.start()
        versions["neocloud"] = node.cli("--version")[1]
        versions["python"] = sys.version.split()[0]
        versions["kernel"] = os.uname().release
        versions["provider_uid"] = provider.ready["uid"]

        def deploy(archive, app, label):
            rc, out = node.cli("deploy", os.path.join(scratch, "dist", archive), "--grant-declared")
            expect(rc == 0 and "skipped" not in out, f"deploy {archive} (a skipped file is a failure)", out)
            s, g = node.call("GET", f"/api/apps/{app}/grants", control=True)
            expect(s == 200 and not g.get("pending"), "no pending grants", g)
            return out, g

        record("service", "all", "fresh-state", run.fresh_state, before)
        # the desktop first, then each app's pinned stub (a baseline observation), then the host revision
        def desktop():
            out, g = deploy(PINS["desktop"]["deploy_as"], "apps", "apps")
            s, reg = node.call("GET", "/apps/apps/api/apps")
            expect(s == 200 and not reg, "the registry starts empty", reg)
            return f"{out.splitlines()[-1]}; registry empty; {run.inventory('desktop', ['apps'])}"

        record("service", "apps", "deploy", desktop)
        for pin in PINS["apps"]:
            app = pin["app"]

            def stub():
                out, g = deploy(pin["pinned_deploy_as"], app, "stub")
                s, b = node.call("GET", f"/apps/{app}{STUB_PATH[app]}")
                expect(s == 503 and b.get("code") == CODES[app], "the pinned stub's explicit 503", [s, b])
                return f"pinned {pin['source'][:12]} deployed ({out.splitlines()[-1]}); its data route answers 503 {b['code']}: a baseline observation only"

            record("refusal", app, "pinned-stub", stub)

            def revision():
                out, g = deploy(pin["deploy_as"], app, "revision")
                s, deps = node.call("GET", f"/api/apps/{app}/deployments", control=True)
                s2, body, hdr = node.call("GET", f"/apps/{app}/", raw=True)
                expect(s2 == 200, "home", s2)
                run.revisions[app] = hdr.get("x-neocloud-revision")
                run.grants[app] = g
                run.inventory(f"after-{app}", ["apps"] + [p["app"] for p in PINS["apps"] if p["app"] in deployed or p["app"] == app])
                return f"{out.splitlines()[-1]}; revision {run.revisions[app]}; declared {sorted(g.get('declared', []))} granted {sorted(g.get('granted', []))} pending {g.get('pending')}"

            if record("service", app, "deploy", revision):
                deployed.append(app)
        # refusal group, per app, in the order an operator meets them
        for app in deployed:
            record("refusal", app, "no-access", run.no_access_configured, app)
            record("refusal", app, "credentials", run.credentials_refused, app)
            record("refusal", app, "no-provider", run.no_provider, app)
            record("refusal", app, "bad-provider", run.provider_refusals, app)
        record("refusal", "provider", "direct", run.provider_direct_refusals)
        for app in deployed:
            run.good(app)
        record("refusal", "all", "no-generic-api", run.no_generic_endpoints)
        # service group
        if "processes" in deployed:
            record("service", "processes", "machine", run.processes_machine)
            if record("service", "processes", "snapshot", run.processes_snapshot):
                if record("service", "processes", "endings", run.processes_endings):
                    record("service", "processes", "lifecycle", run.processes_lifecycle)
        if "services" in deployed:
            record("refusal", "services", "unapproved", run.services_refusals)
            record("service", "services", "status", run.services_status)
            record("refusal", "services", "scm-config", run.scm_config_refused)
            record("service", "services", "services-scm", run.services_scm)
        if "terminal" in deployed:
            if record("service", "terminal", "session", run.terminal_session):
                record("refusal", "terminal", "principal", run.terminal_principal)
            record("service", "terminal", "end-and-lease", run.terminal_end_and_lease)
            record("service", "terminal", "group", run.terminal_group)
        record("service", "apps", "launcher", run.launcher)
        record("service", "all", "assets", run.assets)
        record("refusal", "provider", "down-and-back", run.provider_down_and_back)
        record("service", "all", "restart", run.restart_node)
        record("service", "all", "hygiene", run.hygiene)
        record("service", "all", "inventory-end", lambda: run.inventory("end", ["apps"] + list(APPS)))
        for group, what, why in NATIVE:
            results.append({"group": group, "app": "-", "step": what, "outcome": "not-run" if why.startswith("not-run") else "see-row", "detail": why})
            print(f"{'not-run':<8} native   {what}")
    finally:
        node.stop()
        for p in [run.p, provider] + run.extra_providers:
            try:
                p.stop()
            except Exception:
                pass
        if getattr(run, "outsider", None) and run.outsider.poll() is None:
            run.outsider.kill()
    report = {"versions": versions, "port": port, "elapsed_s": round(time.time() - started, 1), "results": results,
              "revisions": run.revisions, "grants": run.grants, "secret_swap_ms": run.swap_ms, "inventories": run.inventories,
              "run": {"run_id": run.run_id, "scratch": scratch, "data": node.data, "node_pid": node.proc.pid if node.proc else None,
                      "provider_pid": provider.pid, "provider_port": provider.port, "boot_id": BOOT_ID},
              "provider_a": {"port": provider.port, "fixtures": provider.fixtures}}
    # the finished report itself holds no test credential, raw or hashed
    text = json.dumps(report)
    leaked = [c for c in run.secrets_seen if c in text or sha256_bytes(c.encode()) in text]
    if leaked:
        report["results"].append({"group": "service", "app": "all", "step": "report-hygiene", "outcome": "fail", "detail": "the report holds a test credential"})
    else:
        report["results"].append({"group": "service", "app": "all", "step": "report-hygiene", "outcome": "pass",
                                  "detail": f"the report ({len(text)} bytes) holds none of {len(set(run.secrets_seen))} test credentials, raw or SHA-256"})
    print(f"{report['results'][-1]['outcome']:<8} service  all        report-hygiene {report['results'][-1]['detail']}")
    return report


def serve(scratch, binary, port):
    """Everything `check` sets up, left running for a browser: the provider, a node with the three revisions deployed, access
    configured. Prints one JSON line (URL, the synthetic access code, the provider's fixture pids) and waits for SIGTERM."""
    provider = Provider(scratch, "a")
    node = Node(binary, scratch, port)
    run = Run(node, provider, scratch, None)
    try:
        node.start()
        for archive in (PINS["desktop"]["deploy_as"],) + tuple(p["deploy_as"] for p in PINS["apps"]):
            rc, out = node.cli("deploy", os.path.join(scratch, "dist", archive), "--grant-declared")
            if rc != 0 or "skipped" in out:
                raise SystemExit(f"deploy {archive}: {out}")
        for app in APPS:
            code = secrets.token_hex(32)
            run.codes[app] = code
            node.cli("secret", "set", app, "ADMIN_TOKEN_SHA256", stdin=sha256_bytes(code.encode()))
            run.good(app)
        print(json.dumps({"url": node.url, "codes": run.codes, "fixtures": provider.fixtures}), flush=True)
        signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(KeyboardInterrupt()))
        while True:
            time.sleep(1)
    except KeyboardInterrupt:
        pass
    finally:
        node.stop()
        provider.stop()


def compare(first, second):
    """Two `check` reports from two clean instances must agree on every input digest, revision, grant and outcome."""
    a, b = (json.load(open(p)) for p in (first, second))
    same = {
        "digests": a["digests"] == b["digests"], "revisions": a["revisions"] == b["revisions"], "grants": {k: [sorted(v["declared"]), sorted(v["granted"]), v.get("pending")] for k, v in a["grants"].items()}
                 == {k: [sorted(v["declared"]), sorted(v["granted"]), v.get("pending")] for k, v in b["grants"].items()},
        "outcomes": [(r["group"], r["app"], r["step"], r["outcome"]) for r in a["results"]] == [(r["group"], r["app"], r["step"], r["outcome"]) for r in b["results"]],
    }
    ra, rb = a["run"], b["run"]
    same["distinct_runs"] = all(ra[k] != rb[k] for k in ("run_id", "scratch", "data", "provider_pid", "node_pid")) and ra["boot_id"] == rb["boot_id"]
    same["inventories"] = a["inventories"] == b["inventories"] and a["inventories"][0] == {"stage": "initial", "apps": []}
    print(json.dumps(same))
    return 0 if all(same.values()) else 1


def main():
    if len(sys.argv) == 4 and sys.argv[1] == "compare":
        return compare(sys.argv[2], sys.argv[3])
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["build", "check", "serve"])
    ap.add_argument("--scratch", required=True)
    ap.add_argument("--cache")
    ap.add_argument("--binary")
    ap.add_argument("--port", type=int, default=18177)
    ap.add_argument("--report")
    a = ap.parse_args()
    if a.command != "build" and os.path.exists(a.scratch) and os.listdir(a.scratch):
        raise SystemExit(f"{a.scratch} is not fresh: a check or serve run needs a scratch directory that does not exist or is empty")
    os.makedirs(a.scratch, exist_ok=True)
    digests = build(a.scratch, a.cache)
    if a.command == "build":
        return 0
    if not a.binary:
        ap.error("check and serve need --binary")
    if a.command == "serve":
        serve(a.scratch, a.binary, a.port)
        return 0
    report = run_checks(a.scratch, a.binary, a.port)
    report["digests"] = digests
    path = a.report or os.path.join(a.scratch, "report.json")
    json.dump(report, open(path, "w"), indent=2, sort_keys=True)
    print("report:", path)
    counts = {}
    for r in report["results"]:
        counts[(r["group"], r["outcome"])] = counts.get((r["group"], r["outcome"]), 0) + 1
    for k in sorted(counts):
        print(f"  {k[0]:<8} {k[1]:<8} {counts[k]}")
    return 0 if not any(r["outcome"] in ("fail", "error") for r in report["results"]) else 1


if __name__ == "__main__":
    sys.exit(main())
