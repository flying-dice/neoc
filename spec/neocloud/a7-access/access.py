#!/usr/bin/env python3
"""A7 access slice: Agents and DNS, from their pinned release assets, on a fresh loopback node.

    python3 -I access.py build --scratch DIR [--cache DIR]
    python3 -I access.py check --scratch DIR --binary NEOCLOUD [--port 18157] [--cache DIR] [--report FILE]

`build`:  verify each pinned asset's SHA-256, extract it into DIR/src/<app>, apply the reviewable patch in patches/
          (module names in imports and in the manifest `apis` together) and repack DIR/dist/<deploy_as>
          deterministically. Writes DIR/digests.json.
`check`:  `build`, then start the fixtures and a fresh node, deploy `apps` first and then Agents and DNS with
          --grant-declared, and exercise them through their real HTTP APIs. The scratch directory must be new, named
          neoc-alpha-a7-access-*, the port must be free, and the node must show an empty inventory before anything is
          deployed or any secret is set. Exit status: 0 only when every expected step ran and passed; the report records
          the binary's SHA-256, the runtime and tool versions and the digests of this harness.
            * with no access configured every data route, POSTs included, is refused (503) and stores nothing;
            * the operator configures access the way the platform allows, a secret holding the SHA-256 of a synthetic
              bearer (`neocloud secret set <app> ADMIN_TOKEN_SHA256`), and a request without or with a wrong bearer is
              refused (401), also on the mutating POSTs, with the stored state read back unchanged;
            * Agents: list (empty), register a fixture endpoint, list it back (read-only listing, nothing is launched);
            * DNS: create a record in the app's own Postgres schema and read it back from the board.
          The fixtures are loopback tripwires that this script owns: an ACP endpoint (TCP) and a DNS adapter (UDP). They
          record every connection or datagram and answer nothing; the report states how many arrived.

Standard library only. Archives are untrusted data: they are extracted into new empty directories by a reader that
refuses absolute paths, `..`, links and devices; nothing in them is executed by this script. Everything the script
talks to is on 127.0.0.1 except github.com release assets (build, without --cache). The synthetic credentials are random
per run, live in memory and the child's stdin only, and they and their stored digests are checked absent from the node log,
the three apps' logs, the registry, the secret listings, every HTTP/CLI output of the run and the report (not the node's
Postgres files).
"""
import argparse, gzip, hashlib, io, json, os, secrets, shutil, signal, socket, subprocess, sys, tarfile, threading, time
import urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
PINS = json.load(open(os.path.join(HERE, "pins.json")))


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def fetch(pin, cache, into):
    path = os.path.join(into, pin["asset"])
    cached = os.path.join(cache, pin["asset"]) if cache else None
    if cached and os.path.exists(cached):
        shutil.copyfile(cached, path)
    else:
        url = f"https://github.com/{PINS['owner']}/{pin['repo']}/releases/download/{pin['tag']}/{pin['asset']}"
        with urllib.request.urlopen(url, timeout=60) as r, open(path, "wb") as f:
            shutil.copyfileobj(r, f)
    got = sha256(path)
    if got != pin["sha256"]:
        raise SystemExit(f"{pin['asset']}: sha256 {got} does not match the pin {pin['sha256']}")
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


def apply_patch(tree, patch):
    r = subprocess.run(["patch", "-p2", "-s", "--no-backup-if-mismatch", "-d", tree, "-i", patch],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"patch {patch} failed on {tree}:\n{r.stdout}{r.stderr}")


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
    for sub in ("dl", "src", "dist"):
        shutil.rmtree(os.path.join(scratch, sub), ignore_errors=True)
        os.makedirs(os.path.join(scratch, sub))
    digests = {}
    for pin in PINS["slice"]:
        app = pin["app"]
        asset = fetch(pin, cache, os.path.join(scratch, "dl"))
        tree = os.path.join(scratch, "src", app)
        os.makedirs(tree)
        safe_extract(asset, tree)
        patched = bool(pin["patch"])
        if patched:
            apply_patch(tree, os.path.join(HERE, pin["patch"]))
        out = os.path.join(scratch, "dist", pin["deploy_as"])
        repack(tree, out)
        digests[app] = {
            "release": f"{pin['repo']}@{pin['tag']}", "source": pin["source"], "asset": pin["asset"],
            "asset_sha256": pin["sha256"], "patch": pin["patch"],
            "patch_sha256": sha256(os.path.join(HERE, pin["patch"])) if patched else None,
            "deploy_as": pin["deploy_as"], "deploy_sha256": sha256(out),
        }
        print(f"built {pin['deploy_as']:<18} {digests[app]['deploy_sha256'][:16]}  ({'patched' if patched else 'as released'})")
    for ctl in PINS["controls"]:  # the released asset, untouched, as a negative control
        pin = next(p for p in PINS["slice"] if p["asset"] == ctl["asset"])
        shutil.copyfile(os.path.join(scratch, "dl", pin["asset"]), os.path.join(scratch, "dist", ctl["deploy_as"]))
    json.dump(digests, open(os.path.join(scratch, "digests.json"), "w"), indent=2, sort_keys=True)
    return digests


# -- the fixtures: owned loopback tripwires ------------------------------------------------------------------------------


class AcpTripwire:
    """A TCP listener on 127.0.0.1 standing in for the remote agent's ACP endpoint. It records every connection and
    answers nothing, so a count of 0 proves the app never reached for the agent."""

    def __init__(self):
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.sock.bind(("127.0.0.1", 0))
        self.sock.listen(8)
        self.port = self.sock.getsockname()[1]
        self.connections = 0
        self.stop = False
        threading.Thread(target=self._run, daemon=True).start()

    def _run(self):
        self.sock.settimeout(0.2)
        while not self.stop:
            try:
                c, _ = self.sock.accept()
            except (socket.timeout, OSError):
                continue
            self.connections += 1
            c.close()

    def close(self):
        self.stop = True
        self.sock.close()


class DnsTripwire:
    """A UDP socket on 127.0.0.1 standing in for the DNS service adapter; it records datagrams and answers none."""

    def __init__(self):
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind(("127.0.0.1", 0))
        self.port = self.sock.getsockname()[1]
        self.datagrams = 0
        self.stop = False
        threading.Thread(target=self._run, daemon=True).start()

    def _run(self):
        self.sock.settimeout(0.2)
        while not self.stop:
            try:
                self.sock.recvfrom(4096)
            except (socket.timeout, OSError):
                continue
            self.datagrams += 1

    def close(self):
        self.stop = True
        self.sock.close()


# -- the node -------------------------------------------------------------------------------------------------------
class Node:
    def __init__(self, binary, scratch, port):
        self.binary, self.port = binary, port
        self.url = f"http://127.0.0.1:{port}"
        self.token = secrets.token_hex(16)  # control token: memory and the child's environment only
        self.data = os.path.join(scratch, "data")
        self.log_path = os.path.join(scratch, "node.log")
        self.seen = []  # every response body and CLI output of the run, scanned for credentials at the end
        env = {k: v for k, v in os.environ.items() if not k.startswith("NEOCLOUD_")}
        env.update(NEOCLOUD_API_TOKEN=self.token, NEOCLOUD_DATA_DIR=self.data, NEOCLOUD_LISTEN=f"127.0.0.1:{port}")
        for k in ("NEOCLOUD_POSTGRES_DIR",):  # per-host embedded Postgres location, passed through
            if k in os.environ:
                env[k] = os.environ[k]
        self.env = env
        self.proc = None

    def start(self):
        # Nothing may already answer on the port (it would be someone else's node), and the data directory must not
        # exist: os.makedirs without exist_ok fails on a reused directory.
        with socket.socket() as probe:
            probe.settimeout(1)
            if probe.connect_ex(("127.0.0.1", self.port)) == 0:
                raise SystemExit(f"127.0.0.1:{self.port} already accepts connections: refusing to test someone else's node")
        os.makedirs(self.data)
        self.log = open(self.log_path, "x")
        self.proc = subprocess.Popen([self.binary, "serve"], env=self.env, stdout=self.log, stderr=subprocess.STDOUT)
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
                self.proc.wait(20)
            except subprocess.TimeoutExpired:
                self.proc.kill()

    def call(self, method, path, body=None, bearer=None, control=False):
        """One request. `control` uses the node's control token; `bearer` an application bearer (synthetic)."""
        data = None if body is None else json.dumps(body).encode()
        req = urllib.request.Request(self.url + path, data=data, method=method)
        if data is not None:
            req.add_header("Content-Type", "application/json")
        if control:
            req.add_header("Authorization", "Bearer " + self.token)
        elif bearer is not None:
            req.add_header("Authorization", bearer)
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                status, raw = r.status, r.read()
        except urllib.error.HTTPError as e:
            status, raw = e.code, e.read()
        text = raw.decode("utf-8", "replace")
        self.seen.append(text)
        try:
            return status, json.loads(raw) if raw else None
        except ValueError:
            return status, text

    def cli(self, *args, stdin=None):
        env = dict(self.env, NEOCLOUD_URL=self.url, NEOCLOUD_TOKEN=self.token)
        r = subprocess.run([self.binary, *args], env=env, capture_output=True, text=True, timeout=300, input=stdin)
        out = (r.stdout + r.stderr).strip()
        self.seen.append(out)
        return r.returncode, out


def expect(cond, what, got=None):
    if not cond:
        raise AssertionError(f"{what}: got {json.dumps(got)[:400]}")


def bearer(token):
    return "Bearer " + token


def digest_of(token):
    return hashlib.sha256(token.encode()).hexdigest()


def require_fresh(scratch):
    """The scratch directory (it holds the node's database) must be new and carry the unique prefix, or empty."""
    base = os.path.basename(os.path.normpath(scratch))
    if not base.startswith("neoc-alpha-a7-access-"):
        raise SystemExit(f"--scratch {scratch}: the directory name must start with neoc-alpha-a7-access-")
    if os.path.exists(scratch) and os.listdir(scratch):
        raise SystemExit(f"--scratch {scratch} already holds files: refusing to reuse a database")


def tool_line(*cmd):
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=20)
        return ((r.stdout or r.stderr).strip().splitlines() or [f"exit {r.returncode}"])[0]
    except (OSError, subprocess.TimeoutExpired) as e:
        return f"unavailable: {type(e).__name__}"


def environment(binary, scratch, port):
    """What produced the result: the binary's digest, the runtime and tool versions, and the harness's own digests."""
    import platform, zlib
    pg = os.environ.get("NEOCLOUD_POSTGRES_DIR")
    return {
        "binary": {"path": os.path.realpath(binary), "sha256": sha256(binary), "bytes": os.path.getsize(binary),
                   "version": tool_line(binary, "--version")},
        "python": sys.version.split()[0], "zlib": zlib.ZLIB_VERSION, "patch": tool_line("patch", "--version"),
        "kernel": " ".join(platform.uname()[:3]), "machine": platform.machine(),
        "libstdcxx_preload": os.environ.get("LD_PRELOAD"),
        "postgres_dir": pg, "postgres_dir_entries": sorted(os.listdir(pg)) if pg and os.path.isdir(pg) else None,
        "scratch": scratch, "data_dir": os.path.join(scratch, "data"), "port": port,
        "harness": {n: sha256(os.path.join(HERE, n)) for n in ["access.py", "pins.json", "patches/agents.patch", "patches/dns.patch"]},
    }


# -- the checks --------------------------------------------------------------------------------------------------------

SECRET_NAMES = {"apps": [], "agents": ["ADMIN_TOKEN_SHA256"], "dns": ["ADMIN_TOKEN_SHA256", "AGENT_TOKEN_SHA256"]}


class Run:
    def __init__(self, node, acp, dns):
        self.node, self.acp, self.dns = node, acp, dns
        self.tokens = {}  # every synthetic credential, to prove none reaches an inspected output
        self.revisions = {}
        self.grants = {}
        self.swap_ms = {}
        self.postgres = None

    def synth(self, label):
        t = secrets.token_hex(32)  # 64 hex characters: the shape the apps require
        self.tokens[label] = t
        return t

    # -- before anything changes
    def fresh(self):
        """A new node with an empty inventory: nothing deployed, no projects, no desktop, no app answering."""
        n = self.node
        s, apps = n.call("GET", "/api/apps", control=True)
        expect(s == 200 and isinstance(apps, dict) and apps.get("apps") in ([], {}), "/api/apps is empty", [s, apps])
        s, projects = n.call("GET", "/api/projects", control=True)
        expect(s == 200 and isinstance(projects, dict) and projects.get("projects") == [], "/api/projects is empty", [s, projects])
        for app, path in (("apps", "/"), ("agents", "/api/health"), ("dns", "/api/health")):
            s, _ = n.call("GET", f"/apps/{app}{path}")
            expect(s == 404, f"/apps/{app}{path} does not exist yet", s)
        code, listing = n.cli("apps")
        expect(code == 0 and listing.startswith("no apps yet"), "`neocloud apps` says there are no apps yet", listing)
        return ("/api/apps {apps: []}, /api/projects {projects: []}, /apps/{apps,agents,dns} routes 404, `neocloud apps` lists "
                f"nothing; data dir {n.data} created by this run, port {n.port} was free")

    def set_secret(self, app, name, token, probe_path, probe_bearer):
        """Write the digest as the app's secret, then wait for the hot swap: a secret change is announced and the app's VM
        pool is rebuilt in the background, so the old pool answers 503 until the new one is in. Returns the wait in ms."""
        code, out = self.node.cli("secret", "set", app, name, stdin=digest_of(token))
        expect(code == 0, f"secret set {app} {name}", out)
        started, last = time.time(), None
        while time.time() - started < 30:
            last = self.node.call("GET", f"/apps/{app}{probe_path}", bearer=probe_bearer)
            if last[0] != 503:
                ms = round((time.time() - started) * 1000)
                self.swap_ms.setdefault(app, {})[name] = ms
                return ms
            time.sleep(0.1)
        raise AssertionError(f"{app}: secret {name} not applied within 30 s: {last}")

    # -- both apps
    def refused_until_configured(self, app, path, method="GET", body=None):
        s, b = self.node.call(method, f"/apps/{app}{path}", body)
        expect(s == 503 and isinstance(b, dict) and "configure access" in b.get("error", ""),
               f"{app} {method} {path} with no access configured is refused 503", [s, b])
        return f"{method} {path} -> 503 'waiting for the operator to configure access'"

    def refused_without_bearer(self, app, path, method="GET", body=None, extra=()):
        """Missing, wrong (well formed) and malformed credentials are each refused 401. `extra` is (label, bearer) pairs
        that are real credentials for another route and must be refused here too."""
        out = []
        cases = [("no bearer", None), ("wrong bearer", bearer(secrets.token_hex(32))), ("malformed bearer", "Bearer not-hex"), *extra]
        for label, header in cases:
            s, b = self.node.call(method, f"/apps/{app}{path}", body, bearer=header)
            expect(s == 401, f"{app} {method} {path} with {label} is refused 401", [s, b])
            out.append(f"{label} -> 401")
        return f"{method} {path}: " + ", ".join(out)

    def denied_mutation(self, app, path, body, snapshot_path, snapshot_bearer, extra=()):
        """Refused credentials on a mutating POST, with the stored state read authorized before and after and equal."""
        s, before = self.node.call("GET", f"/apps/{app}{snapshot_path}", bearer=snapshot_bearer)
        expect(s == 200 and isinstance(before, dict), f"{app} snapshot before", [s])
        text = self.refused_without_bearer(app, path, "POST", body, extra)
        s, after = self.node.call("GET", f"/apps/{app}{snapshot_path}", bearer=snapshot_bearer)
        expect(s == 200 and after == before, f"{app} state unchanged by the refused POSTs", [before, after])
        return text + "; state unchanged"

    # -- Agents
    def check_agents(self):
        n, out = self.node, []
        s, h = n.call("GET", "/apps/agents/api/health")
        expect(s == 200 and h.get("status") == "ok" and h.get("readiness") == "partial", "health is public, 200 partial", [s, h])
        expect(all(not p["supported"] for p in h["providers"].values()), "every agent provider is unsupported", h)
        out.append(f"health 200 readiness=partial providers={sorted(h['providers'])} all unsupported")
        fixture = {"kind": "remote", "name": "A7 denied", "endpoint": f"ws://127.0.0.1:{self.acp.port}/acp"}
        out.append(self.refused_until_configured("agents", "/api/agents"))
        out.append(self.refused_until_configured("agents", "/api/agents", "POST", fixture))
        token = self.synth("agents-admin")
        ms = self.set_secret("agents", "ADMIN_TOKEN_SHA256", token, "/api/agents", bearer(token))
        out.append(f"secret ADMIN_TOKEN_SHA256 set; applied after {ms} ms")
        s, empty = n.call("GET", "/apps/agents/api/agents", bearer=bearer(token))
        expect(s == 200 and empty.get("agents") == [], "authorized listing is empty: the 503 POST stored nothing", [s, empty])
        out.append(self.refused_without_bearer("agents", "/api/agents"))
        out.append("POST: " + self.denied_mutation("agents", "/api/agents", fixture, "/api/agents", bearer(token)))
        s, empty = n.call("GET", "/apps/agents/api/agents", bearer=bearer(token))
        expect(s == 200 and empty.get("agents") == [], "authorized listing starts empty", [s, empty])
        out.append("authorized GET /api/agents -> 200, agents=[]")
        name = f"A7 fixture agent {secrets.token_hex(3)}"
        endpoint = f"ws://127.0.0.1:{self.acp.port}/acp"
        s, made = n.call("POST", "/apps/agents/api/agents", {"kind": "remote", "name": name, "endpoint": endpoint, "folder": "/work"},
                         bearer=bearer(token))
        expect(s == 201 and made.get("endpoint") == endpoint, "register the fixture endpoint (stored only)", [s, made])
        s, listed = n.call("GET", "/apps/agents/api/agents", bearer=bearer(token))
        row = next((a for a in listed.get("agents", []) if a.get("id") == made["id"]), None)
        expect(s == 200 and len(listed["agents"]) == 1 and row and row["name"] == name and row["endpoint"] == endpoint and row["kind"] == "remote",
               "the registration is listed, alone", [s, listed])
        out.append(f"register fixture {endpoint} -> 201 id {made['id']}; GET lists it ({row['kind']}, folder {row['folder']})")
        s, b = n.call("POST", "/apps/agents/api/agents", {"kind": "remote", "name": "x", "endpoint": endpoint, "token": "synthetic"},
                      bearer=bearer(token))
        expect(s == 422, "an agent credential is not accepted (no credential service)", [s, b])
        out.append("POST with a credential field -> 422 (no credential service on this node)")
        s, b = n.call("POST", "/apps/agents/api/agents", {"kind": "container", "name": "x"}, bearer=bearer(token))
        expect(s == 422, "a container agent is not available", [s, b])
        out.append("POST kind=container -> 422 (no container runner)")
        s, after = n.call("GET", "/apps/agents/api/agents", bearer=bearer(token))
        expect(after == listed, "the 422s changed nothing", [listed, after])
        time.sleep(0.3)
        expect(self.acp.connections == 0, "the ACP fixture saw no connection (nothing was launched or contacted)", self.acp.connections)
        out.append(f"ACP fixture 127.0.0.1:{self.acp.port} connections={self.acp.connections}")
        return "; ".join(out)

    # -- DNS
    def check_dns(self):
        n, out = self.node, []
        s, h = n.call("GET", "/apps/dns/api/health")
        expect(s == 200 and h.get("status") == "ok" and h["capability"]["supported"] is False, "health is public; no DNS adapter", [s, h])
        out.append(f"health 200 readiness={h['readiness']} capability.supported=false state={h['capability']['state']}")
        tag = secrets.token_hex(3)
        denied = {"name": f"denied-{tag}.example.test", "address": "192.0.2.99", "subdomains": False}  # RFC 2606 / 5737
        denied_agent = {"name": f"denied-agent-{tag}.example.test", "address": "2001:db8::99"}  # RFC 3849
        out.append(self.refused_until_configured("dns", "/api/board"))
        out.append(self.refused_until_configured("dns", "/api/records", "POST", denied))
        out.append(self.refused_until_configured("dns", "/api/agent/records", "POST", denied_agent))
        admin, agent = self.synth("dns-admin"), self.synth("dns-agent")
        ms1 = self.set_secret("dns", "ADMIN_TOKEN_SHA256", admin, "/api/board", bearer(admin))
        ms2 = self.set_secret("dns", "AGENT_TOKEN_SHA256", agent, "/api/agent/records", bearer(agent))
        out.append(f"secrets ADMIN_TOKEN_SHA256, AGENT_TOKEN_SHA256 set; applied after {ms1} and {ms2} ms")
        s, board = n.call("GET", "/apps/dns/api/board", bearer=bearer(admin))
        expect(s == 200 and board["records"] == [], "authorized board is empty: the 503 POSTs stored nothing", [s, board])
        out.append(self.refused_without_bearer("dns", "/api/board"))
        s, b = n.call("GET", "/apps/dns/api/agent/records", bearer=bearer(admin))
        expect(s == 401, "the admin bearer does not open the agent route", [s, b])
        s, b = n.call("GET", "/apps/dns/api/board", bearer=bearer(agent))
        expect(s == 401, "the agent bearer does not open the admin board", [s, b])
        out.append("admin bearer on /api/agent/records -> 401; agent bearer on /api/board -> 401")
        # the real reserved-name POSTs: no credential, a wrong one, and a real credential for the other route
        out.append("admin POST: " + self.denied_mutation("dns", "/api/records", denied, "/api/board", bearer(admin),
                                                          extra=[("agent bearer", bearer(agent))]))
        out.append("agent POST: " + self.denied_mutation("dns", "/api/agent/records", denied_agent, "/api/board", bearer(admin),
                                                          extra=[("admin bearer", bearer(admin))]))
        s, board = n.call("GET", "/apps/dns/api/board", bearer=bearer(admin))
        expect(s == 200 and board["records"] == [], "authorized board starts with no records", [s, board])
        name, address = f"a7-{tag}.example.test", "192.0.2.53"
        s, made = n.call("POST", "/apps/dns/api/records", {"name": name, "address": address, "subdomains": False}, bearer=bearer(admin))
        expect(s == 201 and made["name"] == name and made["address"] == address, "create a record", [s, made])
        s, board = n.call("GET", "/apps/dns/api/board", bearer=bearer(admin))
        expect(s == 200 and board["records"] == [{"name": name, "address": address, "subdomains": False}], "the record is on the board, alone", [s, board])
        out.append(f"POST /api/records {name} -> {address}: 201; board lists it, alone")
        s, dup = n.call("POST", "/apps/dns/api/records", {"name": name, "address": address}, bearer=bearer(admin))
        expect(s == 409, "the same name and address are refused as held", [s, dup])
        s, bad = n.call("POST", "/apps/dns/api/records", {"name": "bad name", "address": address}, bearer=bearer(admin))
        expect(s == 422, "an invalid name is refused", [s, bad])
        out.append("duplicate -> 409; invalid name -> 422")
        s, via_agent = n.call("POST", "/apps/dns/api/agent/records", {"name": f"agent-{tag}.example.test", "address": "2001:db8::53"}, bearer=bearer(agent))
        expect(s == 201, "the agent route creates a record with the agent bearer", [s, via_agent])
        s, view = n.call("GET", "/apps/dns/api/agent/records", bearer=bearer(agent))
        expect(s == 200 and any(r["name"] == f"agent-{tag}.example.test" and r["address"] == "2001:db8::53" for r in view["records"]),
               "the agent route reads it back", [s, view])
        expect(len(view["records"]) == 2 and not any(r["name"].startswith("denied") for r in view["records"]),
               "the board holds exactly the two created records and no refused one", sorted(r["name"] for r in view["records"]))
        out.append("agent route: create 2001:db8::53 -> 201, read back 200; board holds exactly the two records, no denied-*")
        # configuration pathway: the app's own settings point at the mock adapter; nothing in the app speaks DNS
        s, b = n.call("PUT", "/apps/dns/api/settings/port", {"value": str(self.dns.port)}, bearer=bearer(admin))
        expect(s == 200 and b["settings"]["port"] == self.dns.port, "the port setting is stored", [s, b])
        s, b = n.call("PUT", "/apps/dns/api/settings/upstream", {"value": "127.0.0.1"}, bearer=bearer(admin))
        expect(s == 200 and b["upstream"] == ["127.0.0.1"], "the upstream setting is stored", [s, b])
        expect(b["server"]["supported"] is False and b["server"]["state"] == "absent", "the board still reports no DNS server", b["server"])
        out.append(f"settings port={self.dns.port} upstream=127.0.0.1 stored; board server.supported=false state=absent")
        time.sleep(0.3)
        expect(self.dns.datagrams == 0, "the DNS fixture received no datagram", self.dns.datagrams)
        out.append(f"DNS fixture 127.0.0.1:{self.dns.port}/udp datagrams={self.dns.datagrams}")
        return "; ".join(out)

    # -- registry, revisions, hygiene
    def launcher(self):
        n = self.node
        s, home = n.call("GET", "/apps/apps/")
        expect(s == 200 and "<html" in str(home).lower(), "desktop homepage", [s])
        s, reg = n.call("GET", "/apps/apps/api/apps")
        expect(s == 200 and isinstance(reg, list) and all(isinstance(e, dict) and isinstance(e.get("value"), dict) and "key" in e for e in reg),
               "registry listing is a list of {key, value}", [s, reg])
        keys = {e["key"]: e["value"] for e in reg}
        expect(sorted(keys) == ["agents", "dns"], "the registry holds exactly agents and dns", sorted(keys))
        out = []
        for pin in PINS["slice"]:
            want = pin.get("launcher")
            if not want:
                continue
            e = keys[pin["app"]]
            expect(e["url"] == want["url"] and e["title"] == want["title"], f"{pin['app']} registry entry", e)
            s, body = n.call("GET", e["url"])
            expect(s == 200 and "<html" in str(body).lower(), f"launcher URL {e['url']} opens the app page", [s])
            out.append(f"{e['title']} {e['url']} (icon {e.get('icon')}) opens 200")
        return "; ".join(out)

    def hygiene(self):
        """Nothing inspected holds a synthetic credential or its stored digest. Every inspected response must itself be a
        successful, well-formed one, so an error body cannot pass for 'nothing found'."""
        n, parts, counts = self.node, [], {}
        log_text = open(n.log_path, errors="replace").read()
        parts.append(log_text)
        counts["node.log bytes"] = len(log_text)
        for app in ("apps", "agents", "dns"):
            s, logs = n.call("GET", f"/api/apps/{app}/logs", control=True)
            expect(s == 200 and isinstance(logs, dict) and list(logs) == ["lines"] and isinstance(logs["lines"], list),
                   f"{app} logs: 200 and {{lines: [...]}}", [s, str(logs)[:200]])
            parts.append(json.dumps(logs))
            counts[f"{app} log lines"] = len(logs["lines"])
        s, reg = n.call("GET", "/apps/apps/api/apps")
        expect(s == 200 and isinstance(reg, list) and len(reg) == 2, "registry: 200 and two entries", [s, reg])
        parts.append(json.dumps(reg))
        for app, want in SECRET_NAMES.items():
            s, names = n.call("GET", f"/api/apps/{app}/secrets", control=True)
            expect(s == 200 and isinstance(names, dict) and list(names) == ["secrets"] and sorted(names["secrets"]) == want,
                   f"{app} secrets: 200 and exactly the names {want}", [s, names])
            parts.append(json.dumps(names))
        needles = {f"{label} bearer": t for label, t in self.tokens.items()}
        needles.update({f"{label} digest": digest_of(t) for label, t in self.tokens.items()})
        needles["control token"] = n.token
        inspected = parts + n.seen
        leaked = [k for k, v in needles.items() if any(v in blob for blob in inspected)]
        expect(not leaked, "no credential or digest in the inspected output", leaked)
        return (f"{len(needles)} values ({len(self.tokens)} bearers, {len(self.tokens)} stored digests, the control token) absent from "
                f"node.log, the three apps' logs, the registry, the secret listings and all {len(n.seen)} HTTP/CLI outputs of the run; "
                f"secret names exactly {SECRET_NAMES}; sizes {counts}. Not inspected: the node's Postgres files")

    def record_revisions(self):
        for pin in PINS["slice"]:
            app = pin["app"]
            s, deps = self.node.call("GET", f"/api/apps/{app}/deployments", control=True)
            s2, g = self.node.call("GET", f"/api/apps/{app}/grants", control=True)
            expect(s == 200 and s2 == 200, f"{app} deployments and grants", [s, s2])
            self.revisions[app] = deps
            self.grants[app] = g

    def server_version(self):
        """The embedded Postgres version, read through the app's own SQL runner (its own schema and role)."""
        s, b = self.node.call("POST", "/api/apps/dns/sql", {"sql": "SELECT current_setting('server_version') AS v", "rows": True}, control=True)
        expect(s == 200 and isinstance(b, dict) and isinstance(b.get("rows"), list) and len(b["rows"]) == 1, "server_version query", [s, b])
        row = b["rows"][0]
        self.postgres = row.get("v") if isinstance(row, dict) else row
        expect(isinstance(self.postgres, str) and self.postgres, "server_version is a string", b)


EXPECTED = [("all", "fresh"), ("apps", "deploy"), ("agents", "deploy"), ("dns", "deploy"), ("agents", "control"), ("dns", "control"),
            ("agents", "service"), ("dns", "service"), ("apps", "launcher"), ("all", "hygiene")]


def run_checks(scratch, binary, port):
    acp, dns = AcpTripwire(), DnsTripwire()
    node = Node(binary, scratch, port)
    run = Run(node, acp, dns)
    results, started = [], time.time()

    def record(app, step, fn, *args):
        row = {"app": app, "step": step}
        try:
            row.update(outcome="pass", detail=fn(*args))
        except (AssertionError, SystemExit) as e:
            row.update(outcome="fail", detail=str(e))
        except Exception as e:
            row.update(outcome="error", detail=f"{type(e).__name__}: {e}")
        results.append(row)
        print(f"{row['outcome']:<5} {app:<8} {step:<9} {row['detail'][:240]}", flush=True)
        return row["outcome"] == "pass"

    versions, deployed, error = {}, [], None
    try:
        node.start()
        versions["neocloud"] = node.cli("--version")[1]
        # Nothing is deployed or configured until the node is shown to be new and empty.
        if record("all", "fresh", run.fresh):
            for pin in PINS["slice"]:
                archive = os.path.join(scratch, "dist", pin["deploy_as"])

                def deploy():
                    code, out = node.cli("deploy", archive, "--grant-declared")
                    expect(code == 0, "deploy --grant-declared", out)
                    s, g = node.call("GET", f"/api/apps/{pin['app']}/grants", control=True)
                    expect(s == 200 and not g.get("pending"), "no pending grants", g)
                    return f"{out.splitlines()[-1]}; granted={sorted(g.get('granted', []))}"

                if record(pin["app"], "deploy", deploy):
                    deployed.append(pin["app"])
            for ctl in PINS["controls"]:
                def control():
                    code, out = node.cli("deploy", os.path.join(scratch, "dist", ctl["deploy_as"]), "--grant-declared")
                    expect(code != 0 and "lib:" in out, "unmigrated release is refused naming a lib: grant", [code, out])
                    return f"refused as expected: {out.splitlines()[-1][:200]}"
                record(ctl["app"], "control", control)
            if "agents" in deployed:
                record("agents", "service", run.check_agents)
            if "dns" in deployed:
                record("dns", "service", run.check_dns)
            record("apps", "launcher", run.launcher)
            record("all", "hygiene", run.hygiene)
            run.record_revisions()
            run.server_version()
    except BaseException as e:  # the report is still written, and the exit status is not 0
        error = f"{type(e).__name__}: {e}"
        print("error:", error, flush=True)
    finally:
        node.stop()
        acp.close()
        dns.close()
    report = {"versions": versions, "port": port, "elapsed_s": round(time.time() - started, 1), "results": results, "error": error,
              "postgres_server_version": run.postgres,
              "revisions": run.revisions, "grants": run.grants, "secret_swap_ms": run.swap_ms,
              "fixtures": {"acp_tripwire": {"bind": f"127.0.0.1:{acp.port}/tcp", "connections": acp.connections},
                           "dns_tripwire": {"bind": f"127.0.0.1:{dns.port}/udp", "datagrams": dns.datagrams}}}
    return report, run, node


def passed(report):
    """Every expected step ran and passed, and nothing raised: a missing step is a failure, not a skip."""
    got = {(r["app"], r["step"]): r["outcome"] for r in report["results"]}
    missing = [f"{a}/{s}" for a, s in EXPECTED if got.get((a, s)) != "pass"]
    return not missing and not report["error"], missing


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["build", "check"])
    ap.add_argument("--scratch", required=True)
    ap.add_argument("--cache")
    ap.add_argument("--binary")
    ap.add_argument("--port", type=int, default=18157)
    ap.add_argument("--report")
    a = ap.parse_args()
    if a.command == "check":
        if not a.binary:
            ap.error("check needs --binary")
        if not os.path.isfile(a.binary):
            raise SystemExit(f"--binary {a.binary}: not a file")
        require_fresh(a.scratch)
    os.makedirs(a.scratch, exist_ok=True)
    digests = build(a.scratch, a.cache)
    if a.command == "build":
        return 0
    env = environment(a.binary, a.scratch, a.port)
    report, run, node = run_checks(a.scratch, a.binary, a.port)
    report["environment"] = env
    report["digests"] = digests
    ok, missing = passed(report)
    report["outcome"] = "pass" if ok else "fail"
    report["missing_or_failed_steps"] = missing
    text = json.dumps(report, indent=2, sort_keys=True)
    # the report is an inspected output too: no credential, digest or control token in it
    values = {**run.tokens, **{k + "-digest": digest_of(t) for k, t in run.tokens.items()}, "control": node.token}
    leaked = [k for k, v in values.items() if v in text]
    if leaked:
        print("report holds a credential value:", leaked, file=sys.stderr)
        return 3
    path = a.report or os.path.join(a.scratch, "report.json")
    with open(path, "w") as f:
        f.write(text)
    print(f"steps {sum(1 for r in report['results'] if r['outcome'] == 'pass')}/{len(EXPECTED)} passed; outcome {report['outcome']}; report: {path}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
