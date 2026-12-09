#!/usr/bin/env python3
"""A7 Pages slice: the pinned Pages scaffold, ported, publishing through the operator's provider. Standard library only.

    python3 -I pages.py build --scratch DIR [--cache DIR]
    python3 -I pages.py check --scratch DIR --binary NEOCLOUD [--port 18158] [--cache DIR] [--report FILE]

`build`: fetch the two scaffold files at the pinned commit (from --cache when given), verify git blob id and SHA-256,
         apply patches/pages.patch and repack DIR/dist/pages.tar.gz deterministically. Writes DIR/digests.json.
`check`: `build`; create a fixture root with a site folder and an outside folder; start provider.py on loopback with that
         one root, four loopback ports and the pinned nginx image; start a fresh node; deploy `pages`; and exercise the
         agent operations (list, add, remove) through the app's real HTTP routes, with the operator configuring access and
         the provider the way the platform allows (`neocloud secret set pages <NAME>`). Every container, port and path is
         test-owned; nothing leaves 127.0.0.1 and no real credential is used.
"""
import argparse, gzip, hashlib, io, json, os, secrets, shutil, signal, socket, subprocess, sys, tarfile, time
import urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(HERE, "pins.json")) as _f:
    PINS = json.load(_f)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """The harness talks to loopback services it started; a redirect is a status, never followed."""

    def redirect_request(self, *_args, **_kwargs):
        return None


NO_PROXY = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect)


def read(path):
    with open(path, "rb") as f:
        return f.read()


def write(path, data):
    with open(path, "wb") as f:
        f.write(data)


def sha256_bytes(b):
    return hashlib.sha256(b).hexdigest()


def sha256(path):
    return sha256_bytes(read(path))


def git_blob(b):
    return hashlib.sha1(b"blob %d\0" % len(b) + b).hexdigest()


def fetch_file(pin, cache):
    cached = os.path.join(cache, pin["path"]) if cache else None
    if cached and os.path.exists(cached):
        raw = read(cached)
    else:
        url = f"https://raw.githubusercontent.com/flying-dice/neocloud-pages/{PINS['commit']}/{pin['path']}"
        with urllib.request.urlopen(url, timeout=60) as r:
            raw = r.read()
    if git_blob(raw) != pin["git_blob"] or sha256_bytes(raw) != pin["sha256"]:
        raise SystemExit(f"{pin['path']}: does not match the pin (blob {git_blob(raw)}, sha256 {sha256_bytes(raw)})")
    return raw


def apply_patch(tree, patch):
    r = subprocess.run(["patch", "-p2", "-s", "--no-backup-if-mismatch", "-d", tree, "-i", patch], capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"patch {patch} failed:\n{r.stdout}{r.stderr}")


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
                data = read(full)
                info.size, info.mode = len(data), 0o644
                tar.addfile(info, io.BytesIO(data))
    with open(out, "wb") as f:
        with gzip.GzipFile(filename="", fileobj=f, mode="wb", mtime=0, compresslevel=9) as gz:
            gz.write(raw.getvalue())


def build(scratch, cache):
    for sub in ("src", "dist"):
        shutil.rmtree(os.path.join(scratch, sub), ignore_errors=True)
        os.makedirs(os.path.join(scratch, sub))
    tree = os.path.join(scratch, "src", "pages")
    os.makedirs(tree)
    for name, pin in PINS["files"].items():
        write(os.path.join(tree, name), fetch_file(pin, cache))
    apply_patch(tree, os.path.join(HERE, PINS["patch"]))
    out = os.path.join(scratch, "dist", "pages.tar.gz")
    repack(tree, out)
    digests = {"source": f"{PINS['repo']}@{PINS['commit']}", "patch": PINS["patch"],
               "patch_sha256": sha256(os.path.join(HERE, PINS["patch"])),
               "scaffold": {n: p["sha256"] for n, p in PINS["files"].items()},
               "deploy_sha256": sha256(out), "provider_sha256": sha256(os.path.join(HERE, "provider.py")), "image": PINS["image"]}
    with open(os.path.join(scratch, "digests.json"), "w") as f:
        json.dump(digests, f, indent=2, sort_keys=True)
    print(f"built pages.tar.gz {digests['deploy_sha256'][:16]}")
    return digests


def free_ports(n, lo=18300, hi=18899):
    """n loopback ports in lo..hi that nothing is bound to, chosen at random so concurrent runs by other workers rarely meet.
    A fixed low range, because an ephemeral port can lie in a range Windows reserves for itself, where Docker Desktop
    cannot publish it (netsh interface ipv4 show excludedportrange)."""
    import random
    candidates = list(range(lo, hi + 1))
    random.SystemRandom().shuffle(candidates)
    ports = []
    for port in candidates:
        with socket.socket() as s:
            try:
                s.bind(("127.0.0.1", port))
            except OSError:
                continue
        ports.append(port)
        if len(ports) == n:
            return sorted(ports)
    raise RuntimeError(f"fewer than {n} free ports in {lo}-{hi}")


def discover_docker_host():
    """The daemon this harness pins everywhere: PAGES_TEST_DOCKER_HOST, else the endpoint of the CLI's current context,
    read once here. The provider itself never reads a context: it is handed this value in its configuration."""
    host = os.environ.get("PAGES_TEST_DOCKER_HOST")
    if not host:
        r = subprocess.run(["docker", "context", "inspect", "--format", "{{.Endpoints.docker.Host}}"], capture_output=True, text=True, timeout=30)
        host = r.stdout.strip()
    if not host:
        raise SystemExit("cannot tell which Docker daemon to use: set PAGES_TEST_DOCKER_HOST (for example unix:///var/run/docker.sock)")
    return host


DOCKER_HOST = discover_docker_host()
DOCKER_ENV = {k: v for k, v in os.environ.items() if not k.startswith("DOCKER_")}


def docker(*args):
    r = subprocess.run(["docker", "--host", DOCKER_HOST, *args], capture_output=True, text=True, timeout=120, env=DOCKER_ENV)
    return r.returncode, r.stdout.strip(), r.stderr.strip()


def inventory(owner):
    """The full ids of the containers carrying this run's own owner label. A failing `docker ps` raises: a daemon that
    cannot be asked is never reported as an empty (clean) inventory."""
    code, out, err = docker("ps", "-aq", "--no-trunc", "--filter", f"label=pages.owner={owner}")
    if code != 0:
        raise RuntimeError(f"docker ps failed (exit {code}) while listing containers of owner {owner}: {err or 'no message'}")
    return out.split()


def tree_digest(root):
    """Paths, sizes, mtimes and content hashes under root: any write, create or delete changes it."""
    h = hashlib.sha256()
    for base, dirs, files in os.walk(root):
        dirs.sort()
        for n in sorted(dirs + files):
            p = os.path.join(base, n)
            st = os.lstat(p)
            h.update(f"{os.path.relpath(p, root)}|{st.st_size}|{st.st_mtime_ns}|".encode())
            if os.path.isfile(p):
                h.update(hashlib.sha256(read(p)).digest())
    return h.hexdigest()


def raw_get(url, timeout=5):
    try:
        with NO_PROXY.open(url, timeout=timeout) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        with e:
            return e.code, e.read()
    except (urllib.error.URLError, OSError):
        return None, b""


class Node:
    def __init__(self, binary, scratch, port):
        self.binary, self.port = binary, port
        self.url = f"http://127.0.0.1:{port}"
        self.token = secrets.token_hex(16)  # control token: memory and the child's environment only
        self.data = os.path.join(scratch, "data")
        self.log_path = os.path.join(scratch, "node.log")
        self.log = open(self.log_path, "w")
        env = {k: v for k, v in os.environ.items() if not k.startswith("NEOCLOUD_")}
        env.update(NEOCLOUD_API_TOKEN=self.token, NEOCLOUD_DATA_DIR=self.data, NEOCLOUD_LISTEN=f"127.0.0.1:{port}")
        if "NEOCLOUD_POSTGRES_DIR" in os.environ:
            env["NEOCLOUD_POSTGRES_DIR"] = os.environ["NEOCLOUD_POSTGRES_DIR"]
        self.env, self.proc = env, None

    def start(self):
        os.makedirs(self.data, exist_ok=True)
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
        self.log.close()

    def call(self, method, path, body=None, bearer=None, control=False):
        data = None if body is None else json.dumps(body).encode()
        req = urllib.request.Request(self.url + path, data=data, method=method)
        if data is not None:
            req.add_header("Content-Type", "application/json")
        if control:
            req.add_header("Authorization", "Bearer " + self.token)
        elif bearer is not None:
            req.add_header("Authorization", bearer)
        try:
            with NO_PROXY.open(req, timeout=60) as r:
                status, raw = r.status, r.read()
        except urllib.error.HTTPError as e:
            with e:
                status, raw = e.code, e.read()
        try:
            return status, json.loads(raw) if raw else None
        except ValueError:
            return status, raw.decode("utf-8", "replace")

    def cli(self, *args, stdin=None):
        env = dict(self.env, NEOCLOUD_URL=self.url, NEOCLOUD_TOKEN=self.token)
        r = subprocess.run([self.binary, *args], env=env, capture_output=True, text=True, timeout=300, input=stdin)
        return r.returncode, (r.stdout + r.stderr).strip()


class ProviderProcess:
    """provider.py as the operator would run it: its own process, the token in its environment only."""

    def __init__(self, scratch, root, ports, token):
        self.cfg = os.path.join(scratch, "provider.json")
        self.state = os.path.join(scratch, "provider-state")
        self.owner = "a7p-" + secrets.token_hex(3)
        with open(self.cfg, "w") as f:
            json.dump({"roots": [root], "ports": ports, "image": PINS["image"], "owner": self.owner, "state_dir": self.state,
                       "docker_host": DOCKER_HOST}, f)
        self.log_path = os.path.join(scratch, "provider.log")
        self.log = open(self.log_path, "w")
        env = {k: v for k, v in os.environ.items() if k != "PAGES_PROVIDER_TOKEN"}
        env["PAGES_PROVIDER_TOKEN"] = token
        self.proc = subprocess.Popen([sys.executable, "-I", os.path.join(HERE, "provider.py"), "serve", "--config", self.cfg],
                                     env=env, stdout=subprocess.PIPE, stderr=self.log, text=True)
        line = self.proc.stdout.readline()
        if "listening on" not in line:
            raise SystemExit(f"provider did not start: {line!r}; see provider.log")
        self.url = line.split("listening on", 1)[1].strip()

    def stop(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()

    def cleanup(self):
        self.stop()
        try:
            ids = inventory(self.owner)  # only containers carrying this run's own label, by full id
            if ids:
                code, _, err = docker("rm", "-f", *ids)
                if code != 0:
                    raise RuntimeError(f"docker rm failed (exit {code}) for this run's containers {ids}: {err or 'no message'}")
        finally:
            self.log.close()


def expect(cond, what, got=None):
    if not cond:
        raise AssertionError(f"{what}: got {json.dumps(got)[:500]}")


def bearer(token):
    return "Bearer " + token


class Run:
    def __init__(self, node, provider, fixtures, ports):
        self.node, self.provider, self.fx, self.ports = node, provider, fixtures, ports
        self.agent = secrets.token_hex(32)  # synthetic: the bearer an agent holds
        self.provider_token = None
        self.grants, self.swap_ms = [], {}

    def app(self, method, path, body=None, token="agent"):
        h = bearer(self.agent) if token == "agent" else token
        return self.node.call(method, f"/apps/pages{path}", body, bearer=h)

    def set_secret(self, name, value, probe):
        """Set an app secret and wait for the hot swap: `probe()` is True once the new value is in effect."""
        code, out = self.node.cli("secret", "set", "pages", name, stdin=value)
        expect(code == 0, f"secret set pages {name}", out)
        started, seen = time.time(), None
        while time.time() - started < 30:
            if probe():
                ms = round((time.time() - started) * 1000)
                self.swap_ms[name] = ms
                return ms
            seen = self.node.call("GET", "/apps/pages/api/health")
            time.sleep(0.1)
        raise AssertionError(f"secret {name} not applied within 30 s; last health {seen}")

    def health_provider(self):
        s, h = self.node.call("GET", "/apps/pages/api/health")
        expect(s == 200 and h.get("status") == "ok", "health is public and ok", [s, h])
        return h["provider"]

    def configure_provider(self, url, token):
        self.set_secret("PAGES_PROVIDER_URL", url, lambda: True)
        return self.set_secret("PAGES_PROVIDER_TOKEN", token, lambda: self.health_provider() == "reachable")

    def owned(self):
        return inventory(self.provider.owner)

    def provider_call(self, method, path):
        """The operator's own call to the provider (harness cleanup only: it does not go through the app)."""
        req = urllib.request.Request(self.provider.url + path, method=method, headers={"Authorization": bearer(self.provider_token)})
        try:
            with NO_PROXY.open(req, timeout=30) as r:
                return r.status, json.loads(r.read() or b"null")
        except urllib.error.HTTPError as e:
            e.close()
            return e.code, None

    def add_body(self, **extra):
        return {"name": "x", "folder": self.fx["site"], "port": self.ports[1], **extra}

    # -- the checks ----------------------------------------------------------------------------------------------------
    def scaffold_and_grants(self):
        s, h = self.node.call("GET", "/apps/pages/")
        expect(s == 200 and h == {"status": "ok"}, "the scaffold's root answer is kept", [s, h])
        s, g = self.node.call("GET", "/api/apps/pages/grants", control=True)
        expect(s == 200 and not g.get("pending"), "no pending grants", g)
        self.grants = sorted(g["granted"])
        expect("@neoc/http" in self.grants, "@neoc/http granted (the one outbound path)", g)
        p = self.health_provider()
        expect(p == "not-configured", "health says the provider is not configured", p)
        return f"GET / -> {h}; /api/health provider={p}; granted={self.grants}"

    def access(self):
        out = []
        probes = (("GET", "/api/sites", None), ("POST", "/api/sites", self.add_body()), ("DELETE", "/api/sites/1", None))
        for method, path, body in probes:
            s, b = self.app(method, path, body, token=None)
            expect(s == 503 and "configure access" in b.get("error", ""), f"{method} {path} with no access configured is 503", [s, b])
        out.append("no access configured: list, add, remove -> 503")
        digest = hashlib.sha256(self.agent.encode()).hexdigest()
        self.set_secret("PAGES_AGENT_TOKEN_SHA256", digest, lambda: self.app("GET", "/api/sites", token=None)[0] == 401)
        for label, h in (("no bearer", None), ("wrong bearer", bearer(secrets.token_hex(32))), ("malformed bearer", "Bearer not-hex")):
            for method, path, body in probes + (("DELETE", "/api/sites?name=x", None),):
                s, b = self.app(method, path, body, token=h)
                expect(s == 401, f"{method} {path} with {label} is 401", [s, b])
        out.append("no / wrong / malformed bearer on list, add, remove (id and name) -> 401")
        s, b = self.app("GET", "/api/sites")
        expect(s == 200 and b["sites"] == [] and "waiting for the operator" in b["server"]["problem"], "list with the provider unset reports it", [s, b])
        s, b = self.app("POST", "/api/sites", self.add_body())
        expect(s == 503 and "waiting for the operator" in b["error"], "add with the provider unset is 503", [s, b])
        expect(self.owned() == [], "nothing was created", self.owned())
        out.append("authorized, provider unset: list 200 with the problem, add 503, nothing created")
        return "; ".join(out)

    def provider_misconfigured(self):
        out = []
        self.set_secret("PAGES_PROVIDER_URL", "http://192.0.2.7:9", lambda: True)  # RFC 5737: nothing is there, and none is tried
        self.set_secret("PAGES_PROVIDER_TOKEN", secrets.token_hex(24), lambda: self.health_provider() == "not-loopback")
        s, b = self.app("GET", "/api/sites")
        expect(s == 200 and "on this machine" in b["server"]["problem"], "a non-loopback provider URL is refused by the app", [s, b])
        s, b = self.app("POST", "/api/sites", self.add_body())
        expect(s == 503, "add refused with a non-loopback provider", [s, b])
        out.append("non-loopback PAGES_PROVIDER_URL: health 'not-loopback', list reports it, add 503, no connection attempted")
        self.set_secret("PAGES_PROVIDER_URL", self.provider.url, lambda: True)
        self.set_secret("PAGES_PROVIDER_TOKEN", secrets.token_hex(24), lambda: self.health_provider() == "refused")
        s, b = self.app("GET", "/api/sites")
        expect(s == 200 and "refused this app's credential" in b["server"]["problem"], "a wrong provider credential is reported", [s, b])
        s, b = self.app("POST", "/api/sites", self.add_body())
        expect(s == 503 and "refused this app's credential" in b["error"], "add with a wrong provider credential is 503", [s, b])
        expect(self.owned() == [], "nothing was created", self.owned())
        out.append("wrong provider credential: health 'refused', list reports it, add 503, nothing created")
        return "; ".join(out)

    def publish_and_remove(self):
        out, port = [], self.ports[0]
        before = tree_digest(self.fx["site"])
        s, b = self.app("GET", "/api/sites")
        expect(s == 200 and b["sites"] == [] and b["server"]["state"] == "absent" and b["server"]["problem"] is None, "empty list, server absent", [s, b])
        out.append("list -> 200 server.absent, sites=[]")
        name = f"A7 fixture {secrets.token_hex(3)}"
        s, added = self.app("POST", "/api/sites", {"name": name, "folder": self.fx["site"], "port": port})
        expect(s == 201 and added["added"] is True and added["site"]["served"] and added["site"]["index_matches"], "add_site serves the folder", [s, added])
        expect(added["server"]["state"] == "running", "server running", added)
        site_id = added["id"]
        status, body = raw_get(f"http://127.0.0.1:{port}/")
        expect((status, body) == (200, self.fx["index"]), "the published port returns the fixture's index.html bytes", [status, body[:80]])
        status, css = raw_get(f"http://127.0.0.1:{port}/css/site.css")
        expect((status, css) == (200, self.fx["css"]), "a nested file is served", [status, css])
        out.append(f"add -> 201 id {site_id}; GET 127.0.0.1:{port}/ == fixture index ({len(body)} bytes), /css/site.css served")
        s, listed = self.app("GET", "/api/sites")
        row = listed["sites"][0]
        expect(s == 200 and len(listed["sites"]) == 1 and row["name"] == name and row["served"] and row["read_only"] and row["port"] == port
               and listed["server"]["state"] == "running", "list reports the running, read-only site", [s, listed])
        out.append(f"list -> running site {row['name']!r} served=true read_only=true container={row['container']['name']}")
        cname = row["container"]["name"]
        _, ports_json, _ = docker("inspect", cname, "--format", "{{json .NetworkSettings.Ports}}")
        bound = [(p["HostIp"], p["HostPort"]) for p in json.loads(ports_json)["80/tcp"]]
        expect(bound == [("127.0.0.1", str(port))], "published on loopback only", bound)
        code, _, err = docker("exec", cname, "sh", "-c", "echo x > /usr/share/nginx/html/written.txt")
        expect(code != 0 and "Read-only file system" in err and not os.path.exists(os.path.join(self.fx["site"], "written.txt")),
               "the mount is read-only (the write fails with 'Read-only file system')", [code, err])
        out.append(f"docker inspect: ports {bound}; a write into the web root from inside the container fails")
        for label, body_, status_ in (
                ("outside folder", self.add_body(folder=self.fx["outside"]), 403),
                ("dotdot out of the root", self.add_body(folder=os.path.join(self.fx["root"], "..", "outside")), 403),
                ("port not allowed", self.add_body(port=80), 403),
                ("port of another site", self.add_body(port=port), 409),
                ("image field", self.add_body(image="alpine"), 422),
                ("mount field", self.add_body(mount="/:/host"), 422),
                ("hostnames", self.add_body(hostnames=["a.home"]), 422),
                ("no index.html", self.add_body(folder=self.fx["root"]), 422)):
            s, b = self.app("POST", "/api/sites", body_)
            expect(s == status_, f"{label} is refused {status_}", [s, b])
        expect(len(self.owned()) == 1, "refusals created nothing", self.owned())
        out.append("refused through the app, nothing created: outside folder 403, `..` out of the root 403, port 80 403, port taken 409, "
                   "image/mount fields 422, hostnames 422, folder without index.html 422")
        s, b = self.node.call("POST", "/apps/pages/api/sites", None, bearer=bearer(self.agent))
        expect(s == 400, "an add with no JSON body is 400", [s, b])
        s, removed = self.app("DELETE", f"/api/sites/{site_id}")
        expect(s == 200 and removed["removed"] == 1, "remove_site by id", [s, removed])
        expect(self.owned() == [] and raw_get(f"http://127.0.0.1:{port}/", timeout=2)[0] is None, "container and listener are gone", self.owned())
        expect(tree_digest(self.fx["site"]) == before, "the folder is byte-for-byte unchanged (paths, sizes, mtimes, contents)")
        out.append(f"remove by id -> 200 removed=1; container gone, port closed, folder digest unchanged ({before[:12]})")
        s, b = self.app("DELETE", f"/api/sites/{site_id}")
        expect(s == 404, "removing it again is 404", [s, b])
        name2 = f"A7 twin {secrets.token_hex(3)}"
        for p in (self.ports[0], self.ports[1]):
            s, b = self.app("POST", "/api/sites", {"name": name2, "folder": self.fx["site"], "port": p})
            expect(s == 201, "add a namesake", [s, b])
        s, gone = self.app("DELETE", "/api/sites?name=" + name2.replace(" ", "%20"))
        expect(s == 200 and gone["removed"] == 2 and self.owned() == [], "remove_site by name removes both namesakes", [s, gone])
        s, b = self.app("DELETE", "/api/sites?name=nothing%20here")
        expect(s == 404, "remove by an unknown name is 404", [s, b])
        s, b = self.app("DELETE", "/api/sites")
        expect(s == 422, "remove with neither id nor name is 422", [s, b])
        expect(tree_digest(self.fx["site"]) == before, "the folder is still unchanged")
        out.append("remove by name -> removed=2; unknown name 404; neither id nor name 422; folder still unchanged")
        return "; ".join(out)

    def revoked_grant(self):
        s, b = self.app("POST", "/api/sites", self.add_body(port=self.ports[2]))
        expect(s == 201, "add before revoking", [s, b])
        s, _ = self.app("DELETE", f"/api/sites/{b['id']}")
        expect(s == 200 and self.owned() == [], "remove before revoking", s)
        s, g = self.node.call("DELETE", "/api/apps/pages/grants/@neoc%2Fhttp?by=cli", control=True)
        expect(s in (200, 204), "revoke @neoc/http", [s, g])
        deadline, last = time.time() + 30, None
        while time.time() < deadline:
            last = self.app("POST", "/api/sites", self.add_body(port=self.ports[2]))
            if last[0] != 201:
                break
            self.provider_call("DELETE", f"/v1/sites/{last[1]['id']}")  # the old pool still answered: clean up directly
            time.sleep(0.3)
        expect(last[0] >= 500 and self.owned() == [], "without the @neoc/http grant the app cannot publish anything", [last, self.owned()])
        s, g = self.node.call("POST", "/api/apps/pages/grants/@neoc%2Fhttp?by=cli", control=True)
        expect(s in (200, 201, 204), "restore the grant", [s, g])
        deadline = time.time() + 30
        while time.time() < deadline:
            s, b = self.app("GET", "/api/sites")
            if s == 200 and b["server"]["problem"] is None:
                break
            time.sleep(0.3)
        expect(s == 200 and b["server"]["problem"] is None, "restored", [s, b])
        return f"revoked @neoc/http: add -> {last[0]} {json.dumps(last[1])[:120]}, nothing published; grant restored, list works again"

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
        s, h = self.node.call("GET", "/apps/pages/api/health")
        expect(s == 200 and h["provider"] == "unreachable", "health says unreachable", h)
        return "provider stopped: list 200 with the problem, add and remove 503, health provider=unreachable (the leftover container is removed by the harness cleanup)"

    def hygiene(self):
        haystacks = {"node.log": open(self.node.log_path, errors="replace").read(),
                     "provider.log": open(self.provider.log_path, errors="replace").read()}
        s, logs = self.node.call("GET", "/api/apps/pages/logs?limit=500", control=True)
        haystacks["app logs"] = json.dumps(logs)
        for label, secret in (("agent bearer", self.agent), ("provider token", self.provider_token)):
            for where, text in haystacks.items():
                expect(secret not in text, f"the {label} appears in {where}")
        return "neither the agent bearer nor the provider token appears in node.log, provider.log or the app logs"

    def revision(self):
        s, apps = self.node.call("GET", "/api/apps", control=True)
        return json.dumps(apps)[:400] if s == 200 else str(s)


def run_checks(scratch, binary, port):
    root = os.path.join(scratch, "fixtures", "root")
    outside = os.path.join(scratch, "fixtures", "outside")
    site = os.path.join(root, "blog")
    for d in (os.path.join(site, "css"), outside):
        os.makedirs(d, exist_ok=True)
    index = f"<!doctype html><title>A7 Pages fixture</title><h1>{secrets.token_hex(8)}</h1>\n".encode()
    css = b"body{font-family:system-ui}\n"
    write(os.path.join(site, "index.html"), index)
    write(os.path.join(site, "css", "site.css"), css)
    write(os.path.join(outside, "index.html"), b"must never be served\n")
    fixtures = dict(root=os.path.realpath(root), site=os.path.realpath(site), outside=os.path.realpath(outside), index=index, css=css)
    ports = free_ports(4)
    ptoken = secrets.token_hex(24)
    provider = ProviderProcess(scratch, fixtures["root"], ports, ptoken)
    node = Node(binary, scratch, port)
    run = Run(node, provider, fixtures, ports)
    run.provider_token = ptoken
    results, started, versions = [], time.time(), {}

    def record(step, fn, *args):
        row = {"step": step}
        try:
            row.update(outcome="pass", detail=fn(*args))
        except (AssertionError, SystemExit) as e:
            row.update(outcome="fail", detail=str(e))
        except Exception as e:
            row.update(outcome="error", detail=f"{type(e).__name__}: {e}")
        results.append(row)
        print(f"{row['outcome']:<5} {step:<22} {row['detail'][:300]}")
        return row["outcome"] == "pass"

    try:
        node.start()
        versions["neocloud"] = node.cli("--version")[1]
        versions["docker"] = docker("version", "--format", "{{.Server.Version}}")[1]
        versions["python"] = sys.version.split()[0]
        archive = os.path.join(scratch, "dist", "pages.tar.gz")

        def deploy():
            code, out = node.cli("deploy", archive, "--grant-declared")
            expect(code == 0, "deploy --grant-declared", out)
            return out.splitlines()[-1]

        def configure():
            ms = run.configure_provider(provider.url, ptoken)
            return f"PAGES_PROVIDER_URL={provider.url} and PAGES_PROVIDER_TOKEN set as app secrets; health provider=reachable after {ms} ms"

        ok = record("deploy", deploy)
        ok = ok and record("scaffold and grants", run.scaffold_and_grants)
        ok = ok and record("access", run.access)
        ok = ok and record("provider misconfigured", run.provider_misconfigured)
        ok = ok and record("provider configure", configure)
        if ok:
            record("publish and remove", run.publish_and_remove)
            record("grant revoked", run.revoked_grant)
            record("provider down", run.provider_down)
            record("hygiene", run.hygiene)
        revision = run.revision()
    finally:
        node.stop()
        provider.cleanup()
    return {"versions": versions, "port": port, "elapsed_s": round(time.time() - started, 1), "results": results,
            "grants": run.grants, "apps_listing": revision, "secret_swap_ms": run.swap_ms,
            "provider": {"url": provider.url, "owner": provider.owner, "roots": [fixtures["root"]], "ports": ports, "image": PINS["image"]},
            "leftover_containers": inventory(provider.owner)}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["build", "check"])
    ap.add_argument("--scratch", required=True)
    ap.add_argument("--cache")
    ap.add_argument("--binary")
    ap.add_argument("--port", type=int, default=18158)
    ap.add_argument("--report")
    a = ap.parse_args()
    os.makedirs(a.scratch, exist_ok=True)
    digests = build(a.scratch, a.cache)
    if a.command == "build":
        return 0
    if not a.binary:
        ap.error("check needs --binary")
    report = run_checks(a.scratch, a.binary, a.port)
    report["digests"] = digests
    path = a.report or os.path.join(a.scratch, "report.json")
    with open(path, "w") as f:
        json.dump(report, f, indent=2, sort_keys=True)
    print("report:", path)
    return 0 if all(r["outcome"] == "pass" for r in report["results"]) and not report["leftover_containers"] else 1


if __name__ == "__main__":
    sys.exit(main())
