#!/usr/bin/env python3
"""A7 Containers + real Docker provider: the deployed, sealed app enumerates and inspects one test-owned container.

    python3 -I check.py --scratch /tmp/neoc-alpha-a7c-<unique> --neoc NEOC --neocloud NEOCLOUD \
        --containers containers-0.1.0-recipe-preview.1.tar.gz --apps apps-1.11.1.tar.gz \
        --hyper neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz --hyper-sha HEX \
        --image alpine@sha256:... [--port 18160] [--report FILE]

Linux (or WSL) with Docker. Nothing is simulated and nothing is mocked: a fresh node, the real provider process (provider.py),
the real Docker daemon, a real container. The check starts ONLY its own four fixtures, from an image that is already local (`--pull never`), with `--network none`, read-only
root, all capabilities dropped. Three carry its unique run label (`a7c.run`): one with the provider's scope label, two decoys (another
scope value, no scope label). The fourth has no label of ours (plain Docker then reports `Config.Labels: null`; Docker Desktop adds its own label, which the report records). It removes exactly those four
by id at the end (and on any failure) and requires that none remains. It names no other container: it never lists the daemon, and never
inspects, stops or removes anything it did not start. The Docker client, here and in the provider, is pinned to the verified local
socket by explicit --host with an empty --config; ambient DOCKER_* variables are given to the provider on purpose (they point at local
paths that do not exist) and must be ignored. The only network is 127.0.0.1.

Steps (each recorded; the exit status is 0 only when every one passed):
  0  environment: versions, no globally installed hyper library, empty node HOME
  1  Docker pre-state (the daemon may be shared: other containers may come and go); the image is local; nothing carries this run's label
  2  build the sealed app (port.py: pinned release, two patches, Hyper release, two identical seals) and read the archive
  3  start the test containers and the provider; the provider direct: refusals, scope, read-only surface, loopback socket
  4  fresh node: the desktop first (registry empty), then Containers: only the declared modules pending, `hyper` among them
  5  unconfigured / unauthorized / no provider / `hyper` withheld: each refused, recipes and registry still work, the provider
     is not contacted
  6  with `hyper` granted: the provider's real answers through the app (health, list, inspect) equal an independent
     `docker inspect`; decoys and look-alikes are invisible; unsupported operations are explicit (501) and change nothing
  7  addresses the app must not use, a wrong credential, a daemon that cannot be reached, a stopped provider
  8  a sibling from the same bytes without the `hyper` grant stays refused
  9  restart on the same data, no deploy: same revision, recipe, grants, access; list and inspect still equal Docker
 10  a stopped container reads `exited`; after removal the app lists nothing and inspect is 404; Docker is as it was
"""
import argparse, hashlib, http.client, json, os, re, secrets, signal, socket, subprocess, sys, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "a6-hyper"))
import port as portmod  # noqa: E402  (this slice: pins, patches, the sealed build)
import provider as provider_mod  # noqa: E402  (this slice: the endpoint rules, shared so the harness uses the same Docker socket)
import acceptance as a6  # noqa: E402  (the A6 Hyper harness: the node, deploy, grant, archive reader, waits)

APP, SIBLING, DESKTOP = "containers", "containers-sibling", "apps"
DECLARED = ["neocloud:http", "neocloud:sql", "neocloud:env", "@neoc/hash", "@neoc/hex", "@neoc/hmac", "@neoc/tracing", "hyper"]
SCOPE_LABEL = "neoc.containers.scope"
LAUNCHER = {"title": "Containers", "url": "/apps/containers/"}
SCRATCH_PREFIX = "/tmp/neoc-alpha-a7c-"
Fail, expect = a6.Fail, a6.expect


def sha256_text(text):
    return hashlib.sha256(text.encode()).hexdigest()


# ---- Docker (the harness's own use: the independent oracle and the test containers) -------------------------------------
# The harness talks to the same verified local socket as the provider, by explicit --host, with an empty --config and an
# environment of its own: no ambient DOCKER_HOST, DOCKER_CONTEXT or DOCKER_CONFIG can redirect it. It only ever names its own
# containers (by the run label, or by the ids it started); it never lists, inspects or touches any other.
DOCKER = {}


def docker_setup(scratch):
    sock = provider_mod.verified_socket(provider_mod.DEFAULT_SOCKET)
    config = os.path.join(scratch, "docker-config")
    os.makedirs(config, mode=0o700)
    DOCKER.update(socket=sock, prefix=[provider_mod.docker_binary("docker"), "--host", f"unix://{sock}", "--config", config],
                  env={"PATH": provider_mod.CLIENT_PATH, "HOME": config})


def docker_run(*args):
    return subprocess.run([*DOCKER["prefix"], *args], capture_output=True, text=True, timeout=120, env=DOCKER["env"],
                          stdin=subprocess.DEVNULL)


def docker(*args, check=True):
    r = docker_run(*args)
    if check and r.returncode != 0:
        raise Fail(f"docker {' '.join(args[:2])} failed ({r.returncode}): {r.stderr.strip()[-300:]}")
    return r.stdout


def exists(ident):
    return docker_run("inspect", "--type", "container", ident).returncode == 0


def inspect(ident):
    return json.loads(docker("inspect", "--type", "container", ident))[0]


def start_container(image, name, run, labels, tagged=True):
    """A test container. `tagged=False` gives it none of our labels (plain Docker then reports `Config.Labels: null`)."""
    argv = ["run", "-d", "--pull", "never", "--network", "none", "--read-only", "--cap-drop", "ALL",
            "--security-opt", "no-new-privileges", "--memory", "32m", "--pids-limit", "16", "--restart", "no",
            "--name", name]
    if tagged:
        argv += ["--label", f"a7c.run={run}"]
    for k, v in labels.items():
        argv += ["--label", f"{k}={v}"]
    return docker(*argv, image, "sleep", "300").strip()


def expected_summary(raw, scope):
    return {"id": raw["Id"], "name": raw["Name"].lstrip("/"), "image": raw["Config"]["Image"], "image_id": raw["Image"],
            "created": raw["Created"], "state": raw["State"]["Status"], "labels": {SCOPE_LABEL: scope},
            "network_mode": raw["HostConfig"]["NetworkMode"]}


def expected_detail(raw, scope):
    host = raw["HostConfig"]
    out = expected_summary(raw, scope)
    out.update(running=raw["State"]["Running"], exit_code=raw["State"]["ExitCode"], started_at=raw["State"]["StartedAt"],
               finished_at=raw["State"]["FinishedAt"], restart_policy=host["RestartPolicy"]["Name"] or "no",
               privileged=host["Privileged"], read_only_rootfs=host["ReadonlyRootfs"], cap_drop=sorted(host["CapDrop"] or []),
               mounts=len(raw["Mounts"]), published_ports=sum(1 for v in (raw["NetworkSettings"]["Ports"] or {}).values() if v))
    return out


# ---- the provider process ------------------------------------------------------------------------------------------------
class ProviderProc:
    def __init__(self, scratch, name, scope, port, extra_env=None, socket_path=None, config_extra=None):
        self.port, self.scope, self.name = port, scope, name
        self.token = secrets.token_hex(32)
        os.makedirs(scratch, mode=0o700, exist_ok=True)
        self.cfg = os.path.join(scratch, f"{name}.json")
        with open(self.cfg, "w") as f:
            cfg = {"owner": "a7-containers", "scope_label": SCOPE_LABEL, "scope": scope, "port": port, **(config_extra or {})}
            if socket_path:
                cfg["socket"] = socket_path
            json.dump(cfg, f)
        env = {k: os.environ[k] for k in ("PATH", "HOME") if k in os.environ}
        env.update(CONTAINERS_PROVIDER_TOKEN=self.token, **(extra_env or {}))  # extra_env: ambient DOCKER_* the provider must ignore
        self.log = open(os.path.join(scratch, f"{name}.log"), "w")
        self.proc = subprocess.Popen([sys.executable, "-I", os.path.join(HERE, "provider.py"), "serve", "--config", self.cfg],
                                     env=env, stdout=self.log, stderr=subprocess.STDOUT)
        deadline = time.time() + 15
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise Fail(f"provider {name} exited ({self.proc.returncode}): {open(self.log.name).read()[-300:]}")
            if not a6.port_free(port):
                return
            time.sleep(0.1)
        raise Fail(f"provider {name} did not listen")

    def url(self):
        return f"http://127.0.0.1:{self.port}"

    def stop(self):
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        self.log.close()


def prov(port, method, path, token=None, body=None, headers=None):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=20)
    h = dict(headers or {})
    if token is not None:
        h["Authorization"] = token
    conn.request(method, path, body=body, headers=h)
    r = conn.getresponse()
    raw = r.read()
    conn.close()
    try:
        return r.status, json.loads(raw)
    except ValueError:
        return r.status, raw.decode("utf-8", "replace")


def counters(p):
    s, d = prov(p.port, "GET", "/v1/health", "Bearer " + p.token)
    expect(s in (200, 503) and isinstance(d, dict), "provider health", [s, d])
    return d["counters"]


def untouched(p, before, reads=1):
    after = counters(p)
    expect(after["requests"] == before["requests"] + reads and after["unauthorized"] == before["unauthorized"]
           and after["not_found"] == before["not_found"],
           "the provider was not contacted (only this check's own counter read arrived)", [before, after])


def listening(port):
    """Every local address listening on `port`, from /proc/net/tcp and tcp6."""
    found = []
    for table in ("/proc/net/tcp", "/proc/net/tcp6"):
        if not os.path.exists(table):
            continue
        for line in open(table).read().splitlines()[1:]:
            parts = line.split()
            addr, st = parts[1], parts[3]
            ip, p = addr.split(":")
            if st == "0A" and int(p, 16) == port:
                found.append(ip)
    return found


# ---- the app over HTTP -------------------------------------------------------------------------------------------------
def http_raw(node, method, path, headers=None, body=None):
    data = None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode())
    req = urllib.request.Request(node.url + path, data=data, method=method)
    for k, v in (headers or {}).items():
        req.add_header(k, v)
    if data is not None:
        req.add_header("Content-Type", "application/json")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            status, hdr, raw = r.status, {k.lower(): v for k, v in r.headers.items()}, r.read()
    except urllib.error.HTTPError as e:
        status, hdr, raw = e.code, {k.lower(): v for k, v in e.headers.items()}, e.read()
    try:
        return status, hdr, json.loads(raw)
    except ValueError:
        return status, hdr, raw.decode("utf-8", "replace")


class AppClient:
    def __init__(self, node, app, code=None):
        self.node, self.app, self.code = node, app, code

    def go(self, method, path, bearer="default", body=None):
        h = {}
        token = self.code if bearer == "default" else bearer
        if token is not None:
            h["Authorization"] = "Bearer " + token
        s, hdr, doc = http_raw(self.node, method, f"/apps/{self.app}{path}", h, body)
        return s, doc, hdr


def set_secret(node, app, name, value):
    s, b = node.api("PUT", f"/api/apps/{app}/secrets/{name}", {"value": value})
    expect(s in (200, 204), f"set secret {name} on {app}", [s, b])


def eventually(fn, what, seconds=20):
    deadline, last = time.time() + seconds, None
    while time.time() < deadline:
        last = fn()
        if last[0]:
            return last[1]
        time.sleep(0.25)
    raise Fail(f"{what}: last {json.dumps(last[1], default=str)[:400]}")


def want(client, method, path, status, code=None, bearer="default", body=None, what=""):
    s, doc, _ = client.go(method, path, bearer, body)
    expect(s == status and (code is None or (isinstance(doc, dict) and doc.get("code") == code)),
           f"{what or method + ' ' + path} -> {status} {code or ''}", [s, doc])
    return doc


def run(args):
    started = time.time()
    run_id = secrets.token_hex(4)
    scope = f"a7c-{run_id}"
    report = {"run_id": run_id, "scope": scope, "scratch": args.scratch, "steps": [], "image": args.image}
    scratch = args.scratch
    docker_setup(scratch)
    node = a6.Node(args.neocloud, scratch, args.port)
    code = secrets.token_hex(32)  # the access code an authorized caller sends
    code_digest = sha256_text(code)
    st = {"made": []}  # containers this run created
    provs = []
    ambient = {"DOCKER_HOST": f"unix:///nonexistent-{run_id}.sock", "DOCKER_CONTEXT": f"a7c-no-such-context-{run_id}",
               "DOCKER_CONFIG": os.path.join(scratch, "no-such-docker-config")}  # benign: local paths that do not exist

    def step(n, title, fn):
        row = {"step": n, "title": title}
        try:
            row["detail"] = fn()
            row["outcome"] = "pass"
        except Fail as e:
            row.update(outcome="FAIL", detail=str(e))
        except Exception as e:  # recorded, not hidden
            import traceback
            row.update(outcome="ERROR", detail=f"{type(e).__name__}: {e} at line {traceback.extract_tb(e.__traceback__)[-1].lineno}")
        report["steps"].append(row)
        print(f"{row['outcome']:<5} {n:>2} {title}: {json.dumps(row['detail'], default=str)[:260]}", flush=True)
        return row["outcome"] == "pass"

    def new_provider(name, port, scope_value=None, socket_path=None):
        p = ProviderProc(os.path.join(scratch, "provider"), name, scope_value or scope, port, ambient, socket_path)
        provs.append(p)
        return p

    def free_port():
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            return s.getsockname()[1]

    # -- 0
    def s0():
        stray = []
        for d in a6.LIB_DIRS:
            for base, _, names in os.walk(d) if os.path.isdir(d) else []:
                stray += [os.path.join(base, n) for n in names if n.lower() in ("hyper.so", "libhyper.so", "hyper.dylib")]
        expect(not stray, "a hyper library is installed globally", stray)
        expect(not any(k.startswith(("LUA_", "NEOC_")) for k in node.env), "node env has no LUA_*/NEOC_*", sorted(node.env))
        report["versions"] = {
            "neocloud": node.version(), "neoc": subprocess.run([args.neoc, "--version"], capture_output=True, text=True).stdout.strip(),
            "docker_client": docker("version", "--format", "{{.Client.Version}}").strip(), "docker_socket": DOCKER["socket"],
            "docker_server": docker("version", "--format", "{{.Server.Version}} {{.Server.Os}}/{{.Server.Arch}}").strip(),
            "python": sys.version.split()[0], "kernel": os.uname().release, "uid": os.getuid(),
            "patch": subprocess.run(["patch", "--version"], capture_output=True, text=True).stdout.splitlines()[0],
        }
        report["binaries"] = {"neoc_sha256": a6.sha256_file(args.neoc), "neocloud_sha256": a6.sha256_file(args.neocloud)}
        return {**report["versions"], "node_home": node.home}

    # -- 1
    def s1():
        out = docker("image", "inspect", args.image, "--format", "{{.Id}} {{json .RepoDigests}}").strip()
        mine = docker("ps", "-a", "-q", "--filter", f"label=a7c.run={run_id}").split()
        expect(not mine, "nothing carries this run's label yet", mine)
        report["image_local"] = out
        report["docker_endpoint"] = f"unix://{DOCKER['socket']}"
        report["ambient_docker_env_given_to_providers"] = sorted(ambient)
        return {"image": out, "endpoint": report["docker_endpoint"], "ambient_ignored": sorted(ambient),
                "scope": "only containers labeled a7c.run=<this run> or started by id here are ever named"}

    # -- 2
    def s2():
        out = os.path.join(scratch, "port")
        info = portmod.build(out, args.containers, args.hyper, args.hyper_sha, args.neoc)
        found = a6.read_archive(info["app"])
        label = found.get("label")
        expect(label is not None, "the archive has ntar.json", sorted(found["files"]))
        expect(label.get("name") == APP and label.get("target") == "linux_x64" and label.get("entry") == "main.luau"
               and label.get("allow") == ["hyper"], "label name/target/entry/allow", label)
        expect(found["digest"] == info["app_sha256"], "the archive digest is the seal's", [found["digest"], info["app_sha256"]])
        expect(found["files"].get(portmod.NATIVE) == info["native"]["sha256"] == a6.sha256_bytes(
            portmod.hyper_library(args.hyper, args.hyper_sha)[0]), "native/hyper.so is the released Hyper library's bytes")
        expect(label["files"] == found["files"], "every file matches the label", [label["files"], found["files"]])
        st["app"], st["port"] = info["app"], info
        report["port"] = {k: info[k] for k in ("containers_release", "hyper_release", "patches", "patch_tool", "changed_from_release",
                                               "added", "native", "tree_sha256", "app_sha256", "seal")}
        report["label"] = label
        return {"app_sha256": info["app_sha256"], "native_sha256": info["native"]["sha256"], "changed": info["changed_from_release"],
                "added": info["added"], "label_runtime": label["runtime"], "label_abi": label["abi"]}

    # -- 3
    def s3():
        names = {"scoped": f"a7c-{run_id}-scoped", "decoy_scope": f"a7c-{run_id}-other-scope", "decoy_none": f"a7c-{run_id}-no-scope",
                 "decoy_unlabeled": f"a7c-{run_id}-unlabeled"}
        ids = {}
        ids["scoped"] = start_container(args.image, names["scoped"], run_id, {SCOPE_LABEL: scope})
        st["made"].append(ids["scoped"])
        ids["decoy_scope"] = start_container(args.image, names["decoy_scope"], run_id, {SCOPE_LABEL: scope + "-other"})
        st["made"].append(ids["decoy_scope"])
        ids["decoy_none"] = start_container(args.image, names["decoy_none"], run_id, {})
        st["made"].append(ids["decoy_none"])
        # no label from us at all. Plain Docker reports `Config.Labels: null` for such a container; Docker Desktop adds its own
        # `desktop.docker.io/*` label, so on it the value is a non-scope label. The null itself is covered by test_provider.py.
        ids["decoy_unlabeled"] = start_container(args.image, names["decoy_unlabeled"], run_id, {}, tagged=False)
        st["made"].append(ids["decoy_unlabeled"])
        st["ids"], st["names"] = ids, names
        st["raw"] = inspect(ids["scoped"])
        expect(st["raw"]["HostConfig"]["NetworkMode"] == "none" and st["raw"]["State"]["Running"], "the scoped container runs with network none")
        null_raw = inspect(ids["decoy_unlabeled"])
        reported = null_raw["Config"]["Labels"]
        expect(reported is None or not any(k == "a7c.run" or k == SCOPE_LABEL for k in reported),
               "the unlabeled fixture carries none of this run's labels", reported)
        st["unlabeled_reported_labels"] = reported
        # the provider refuses a short token and a bad scope before listening
        bad = subprocess.run([sys.executable, "-I", os.path.join(HERE, "provider.py"), "serve", "--config", os.path.join(scratch, "nope.json")],
                             env={"PATH": os.environ["PATH"], "CONTAINERS_PROVIDER_TOKEN": "short"}, capture_output=True, text=True, timeout=20)
        expect(bad.returncode != 0 and "at least 32" in bad.stderr, "a short provider token is refused at start", [bad.returncode, bad.stderr[-200:]])
        # endpoints the provider must refuse at start, before it listens or runs anything: remote, scheme, missing, not a socket
        refused_endpoints = {}
        for endpoint in ("tcp://192.0.2.1:2375", "tcp://127.0.0.1:2375", "ssh://nobody@192.0.2.1", "unix:///var/run/docker.sock",
                         os.path.join(scratch, "no-such.sock"), scratch):
            cfg_path = os.path.join(scratch, "endpoint-test.json")
            with open(cfg_path, "w") as f:
                json.dump({"owner": "a7-containers", "scope_label": SCOPE_LABEL, "scope": scope, "port": free_port(), "socket": endpoint}, f)
            r = subprocess.run([sys.executable, "-I", os.path.join(HERE, "provider.py"), "serve", "--config", cfg_path],
                               env={"PATH": os.environ["PATH"], "CONTAINERS_PROVIDER_TOKEN": "x" * 40}, capture_output=True, text=True, timeout=20)
            expect(r.returncode != 0 and not r.stdout, f"endpoint {endpoint!r} is refused at start", [r.returncode, r.stdout, r.stderr[-200:]])
            refused_endpoints[endpoint] = r.stderr.strip().splitlines()[-1][:120]
        pa = new_provider("a", free_port())  # the default endpoint, with ambient DOCKER_* in its environment that it must ignore
        st["pa"] = pa
        auth = "Bearer " + pa.token
        out = {"endpoints_refused_at_start": refused_endpoints}
        for label, header in (("none", None), ("wrong", "Bearer " + "0" * 64), ("malformed", "Basic abc"), ("empty", "Bearer ")):
            for path in ("/v1/health", "/v1/containers", f"/v1/containers/{ids['scoped']}", "/v1/exec", "/nonsense"):
                s, d = prov(pa.port, "GET", path, header)
                expect(s == 401, f"provider {path} with {label} credential is 401 before routing", [s, d])
        out["unauthenticated"] = "401 on health, list, inspect, exec and an unknown path for none/wrong/malformed/empty"
        for method, path in (("GET", "/v1/exec"), ("POST", "/v1/exec"), ("GET", "/v1/run"), ("GET", "/v1/shell"), ("GET", "/v1/agents"),
                             ("GET", "/v1/containers/" + ids["scoped"] + "/exec"), ("GET", "/v1/containers/" + ids["scoped"] + "/logs"),
                             ("GET", "/v1/containers/../../etc"), ("GET", "/v1/containers/zz"), ("GET", "/v1/containers?all=1"),
                             ("GET", "/v1/images"), ("GET", "/var/run/docker.sock"), ("GET", "/v1/containers/" + ids["scoped"] + "/")):
            s, d = prov(pa.port, method, path, auth)
            expect(s == 404, f"provider {method} {path} is 404", [s, d])
        for method in ("POST", "PUT", "DELETE", "PATCH"):
            for path in ("/v1/containers", f"/v1/containers/{ids['scoped']}", "/v1/health"):
                s, d = prov(pa.port, method, path, auth)
                expect(s == 405 and d["code"] == "read-only", f"provider {method} {path} is 405 read-only", [s, d])
        s, d = prov(pa.port, "GET", "/v1/containers", auth, body=b'{"x":1}', headers={"Content-Type": "application/json"})
        expect(s == 413, "a request body is refused", [s, d])
        out["surface"] = "exec/run/shell/agents/logs/images/socket path/traversal/query: 404; POST/PUT/DELETE/PATCH: 405; body: 413"
        s, h = prov(pa.port, "GET", "/v1/health", auth)
        expect(s == 200 and h["docker"]["state"] == "reachable" and h["operations"] == ["list", "inspect"]
               and h["scope"] == {"owner": "a7-containers", "label": SCOPE_LABEL, "value": scope}, "provider health", h)
        expect(h["docker"]["version"] == report["versions"]["docker_server"].split()[0], "provider reports Docker's own server version", h)
        expect(h["docker"]["endpoint"] == report["docker_endpoint"],
               "the provider uses the verified local socket, not the ambient DOCKER_HOST", [h["docker"], ambient])
        out["unlabeled_fixture_labels_reported_by_docker"] = st["unlabeled_reported_labels"]
        out["ambient_ignored"] = {"given": sorted(ambient), "provider_endpoint": h["docker"]["endpoint"]}
        s, lst = prov(pa.port, "GET", "/v1/containers", auth)
        expect(s == 200 and [c["id"] for c in lst["containers"]] == [ids["scoped"]], "provider lists exactly the scoped container", lst)
        gone = prov(pa.port, "GET", "/v1/containers/" + "0" * 64, auth)
        for key in ("decoy_scope", "decoy_none", "decoy_unlabeled"):
            for ident in (ids[key], ids[key][:12]):
                got = prov(pa.port, "GET", f"/v1/containers/{ident}", auth)
                expect(got == (404, gone[1]) and gone[0] == 404, f"{key} answers exactly as an id that does not exist", [got, gone])
        # the container's name is not an id: a name that is hex must not match either
        expect(listening(pa.port) == ["0100007F"], "the provider listens on 127.0.0.1 only (/proc/net/tcp)", listening(pa.port))
        status = open(f"/proc/{pa.proc.pid}/status").read()
        uid = int(re.search(r"Uid:\s+(\d+)", status).group(1))
        expect(uid != 0, "the provider does not run as root", uid)
        expect(pa.token not in open(f"/proc/{pa.proc.pid}/cmdline").read(), "the token is not on the provider's command line")
        # negative control: the scope label is what hides the others. A provider scoped to the decoy's value sees only the decoy.
        pc = new_provider("c", free_port(), scope_value=scope + "-other")
        s, lst_c = prov(pc.port, "GET", "/v1/containers", "Bearer " + pc.token)
        expect(s == 200 and [c["id"] for c in lst_c["containers"]] == [ids["decoy_scope"]], "a provider scoped to the other value lists only that container", lst_c)
        got_c = prov(pc.port, "GET", f"/v1/containers/{ids['scoped']}", "Bearer " + pc.token)
        expect(got_c[0] == 404, "and cannot inspect the first scope's container", got_c)
        pc.stop()
        out["scope_control"] = "a provider scoped to <scope>-other lists exactly the decoy and 404s the scoped container"
        out.update(provider_uid=uid, listening=listening(pa.port), scoped=ids["scoped"][:12], docker=h["docker"])
        return out

    # -- 4
    def s4():
        os.makedirs(scratch, exist_ok=True)
        node.start()
        report["node_version"] = node.version()
        pending_all = {}
        desk = a6.deploy(node, DESKTOP, args.apps)
        a6.grant(node, DESKTOP, desk.get("pending", []))
        a6.wait_for(lambda: (lambda r: (r[0] == 200, r))(node.call("GET", f"/apps/{DESKTOP}/")), "desktop serving")
        status, reg = node.call("GET", f"/apps/{DESKTOP}/api/apps")
        expect(status == 200 and reg == [], "the desktop registry is empty before Containers is deployed", [status, reg])
        dep = a6.deploy(node, APP, st["app"])
        expect(sorted(dep.get("pending", [])) == sorted(DECLARED), "the deploy leaves exactly the declared modules pending", dep)
        st["revision"] = dep["revision"]
        report["deploy_revision"] = dep["revision"]
        report["desktop_revision"] = desk["revision"]
        pending_all[APP] = dep["pending"]
        return {"desktop_revision": desk["revision"], "revision": dep["revision"], "pending": sorted(dep["pending"])}

    app_client = AppClient(node, APP, code)
    anon = AppClient(node, APP, None)

    def ids_():
        return st["ids"]

    # -- 5
    def s5():
        pa = st["pa"]
        view = a6.grant(node, APP, [m for m in DECLARED if m != "hyper"])
        expect(view["pending"] == ["hyper"], "only hyper is pending", view)
        a6.wait_for(lambda: (lambda r: (r[0] == 200 and isinstance(r[1], dict) and r[1].get("status") == "ok", r))(
            node.call("GET", f"/apps/{APP}/api/health")), "containers /api/health")
        before = counters(pa)
        out = {}
        scoped = ids_()["scoped"]
        routes = ["/api/docker", "/api/containers", f"/api/containers/{scoped}", f"/api/containers/{scoped[:12]}", "/api/images", "/api/exec"]
        for bearer in (None, code, "0" * 64):
            for path in routes:
                want(anon, "GET", path, 503, "access-not-configured", bearer=bearer, what=f"unconfigured access, {path}")
        out["no_access_configured"] = f"503 access-not-configured on {len(routes)} routes with no, the right and a wrong bearer"
        # recipes and the registry still work without any Docker configuration
        s, r, _ = app_client.go("POST", "/api/recipes", None, {"name": f"a7/{run_id}:latest", "dockerfile": "FROM scratch\n"})
        expect(s == 201 and "id" in r, "save a recipe", [s, r])
        st["recipe"] = r
        s, lst, _ = app_client.go("GET", "/api/recipes", None)
        expect(s == 200 and any(x["id"] == r["id"] for x in lst["recipes"]), "the recipe is listed", [s, lst])
        s, dup, _ = app_client.go("POST", "/api/recipes", None, {"name": f"a7/{run_id}:latest", "dockerfile": "FROM scratch\n"})
        expect(s == 409, "a duplicate image name is 409", [s, dup])
        s, bad, _ = app_client.go("POST", "/api/recipes", None, {"name": "Not Valid", "dockerfile": "x"})
        expect(s == 400, "an invalid image name is 400", [s, bad])
        s, home, _ = app_client.go("GET", "/", None)
        expect(s == 200 and "<html" in str(home).lower(), "the homepage is HTML 200", s)
        status, reg = node.call("GET", f"/apps/{DESKTOP}/api/apps")
        entry = {e["key"]: {"title": e["value"].get("title"), "url": e["value"].get("url")} for e in reg}
        expect(entry == {APP: LAUNCHER}, "the desktop registry holds exactly the Containers launcher", reg)
        out["recipes_and_registry"] = f"recipe {r['id']} saved/listed, duplicate 409, invalid 400; registry {entry}"
        # access configured: the code is checked
        set_secret(node, APP, "CONTAINERS_ACCESS_SHA256", code_digest)
        for path in routes:
            eventually(lambda: (lambda x: (x[0] != 503, x))(anon.go("GET", path, None)[:2]), "access secret takes effect")
            for bearer, label in ((None, "none"), ("0" * 64, "wrong"), (code.upper(), "uppercase"), (code[:63], "short"), ("not hex", "malformed")):
                if label == "uppercase" and code == code.upper():
                    continue
                want(anon, "GET", path, 401, "unauthorized", bearer=bearer, what=f"{label} bearer, {path}")
        s, _, doc = http_raw(node, "GET", f"/apps/{APP}/api/containers", {"Authorization": "Basic " + code})
        expect(s == 401 and doc["code"] == "unauthorized", "the right code in a non-Bearer header is 401", [s, doc])
        out["unauthorized"] = f"401 unauthorized on {len(routes)} routes for no/wrong/uppercase/short/malformed bearers"
        # authorized, access configured, no provider configured
        for path in routes[:4]:
            doc = want(app_client, "GET", path, 503, "docker-provider-unavailable", what=f"no provider, {path}")
            expect(doc["reason"] == "not-configured", "reason not-configured", doc)
        out["no_provider"] = "authorized: 503 docker-provider-unavailable, reason not-configured"
        # provider configured but hyper withheld
        set_secret(node, APP, "CONTAINERS_PROVIDER_URL", pa.url())
        set_secret(node, APP, "CONTAINERS_PROVIDER_TOKEN", pa.token)
        eventually(lambda: (lambda x: (x[1].get("code") == "native-http-not-granted", x))(app_client.go("GET", "/api/containers")[:2]),
                   "provider secrets take effect")
        for path in routes[:4]:
            want(app_client, "GET", path, 403, "native-http-not-granted", what=f"hyper withheld, {path}")
        untouched(pa, before, reads=1)
        out["hyper_withheld"] = "authorized and configured, `hyper` pending: 403 native-http-not-granted; the provider's counters did not move"
        return out

    # -- 6
    def s6():
        ids = ids_()
        a6.grant(node, APP, ["hyper"])
        view = node.api("GET", f"/api/apps/{APP}/grants")[1]
        expect(sorted(view["granted"]) == sorted(DECLARED) and not view["pending"], "all declared granted, none pending", view)
        report["grants"] = sorted(view["granted"])
        doc = eventually(lambda: (lambda x: (x[0] == 200, x[1]))(app_client.go("GET", "/api/docker")[:2]), "hyper granted: /api/docker answers")
        expect(doc["status"] == "ok" and doc["docker"]["state"] == "reachable" and doc["operations"] == ["list", "inspect"]
               and doc["scope"] == {"owner": "a7-containers", "label": SCOPE_LABEL, "value": scope}, "/api/docker is the provider's health", doc)
        expect(doc["docker"]["version"] == report["versions"]["docker_server"].split()[0], "Docker's own version", doc)
        out = {"docker": doc["docker"], "scope": doc["scope"], "operations": doc["operations"]}
        st["raw"] = inspect(ids["scoped"])
        s, lst, _ = app_client.go("GET", "/api/containers")
        expect(s == 200 and lst["scope"] == doc["scope"], "list answers with the scope", [s, lst])
        expect(lst["containers"] == [expected_summary(st["raw"], scope)],
               "the app lists exactly the one scoped container, equal to an independent docker inspect",
               {"app": lst["containers"], "docker": expected_summary(st["raw"], scope)})
        out["list"] = lst["containers"][0]
        for ident in (ids["scoped"], ids["scoped"][:12]):
            s, one, _ = app_client.go("GET", f"/api/containers/{ident}")
            expect(s == 200 and one["container"] == expected_detail(st["raw"], scope),
                   f"inspect by {len(ident)}-digit id equals an independent docker inspect",
                   {"app": one, "docker": expected_detail(st["raw"], scope)})
        out["inspect"] = one["container"]
        c = one["container"]
        expect(c["network_mode"] == "none" and c["privileged"] is False and c["read_only_rootfs"] is True
               and c["cap_drop"] == ["ALL"] and c["mounts"] == 0 and c["published_ports"] == 0 and c["restart_policy"] == "no"
               and c["running"] is True and set(c["labels"]) == {SCOPE_LABEL}, "the inspect carries the hardening facts and scope label only", c)
        expect("a7c.run" not in json.dumps(one) and "Env" not in json.dumps(one) and "sleep" not in json.dumps(one),
               "no unscoped label, environment or command is exposed", one)
        # decoys and look-alikes
        gone = app_client.go("GET", "/api/containers/" + "0" * 64)[:2]
        expect(gone[0] == 404 and gone[1]["code"] == "not-found", "an unknown id is 404 not-found", gone)
        for key in ("decoy_scope", "decoy_none", "decoy_unlabeled"):
            for ident in (ids[key], ids[key][:12]):
                got = app_client.go("GET", f"/api/containers/{ident}")[:2]
                expect(got == gone, f"{key} through the app answers exactly as an id that does not exist", [got, gone])
        for bad in ("abc123", "ABCDEF0123456789", "0" * 65, "../etc", "zz" * 8, "%2e%2e"):
            s, d, _ = app_client.go("GET", f"/api/containers/{bad}")
            expect(s in (404, 501) and "container" not in d, f"malformed id {bad!r} is refused", [s, d])
        out["scope"] = "three decoys (another scope value; no scope label; no label of ours at all) listed nowhere and inspect as 404, identical to a missing id"
        # unsupported operations are explicit and change nothing
        before_state = inspect(ids["scoped"])["State"]
        for method, path in (("GET", f"/api/containers/{ids['scoped']}/logs"), ("GET", f"/api/containers/{ids['scoped']}/exec"),
                             ("POST", f"/api/containers/{ids['scoped']}/exec"), ("POST", f"/api/containers/{ids['scoped']}/stop"),
                             ("POST", f"/api/containers/{ids['scoped']}/start"), ("GET", "/api/images"), ("POST", "/api/images"),
                             ("GET", "/api/networks"), ("GET", "/api/volumes"), ("POST", "/api/exec")):
            want(app_client, method, path, 501, "docker-operation-not-supported", body={} if method == "POST" else None, what=f"{method} {path}")
        for method in ("POST", "PUT", "DELETE", "PATCH"):
            for path in ("/api/containers", f"/api/containers/{ids['scoped']}", "/api/docker"):
                s, d, hdr = app_client.go(method, path, body={} if method in ("POST", "PUT", "PATCH") else None)
                expect(s == 405 and d["code"] == "read-only" and hdr.get("allow") == "GET", f"{method} {path} is 405 read-only", [s, d, hdr])
        want(anon, "POST", f"/api/recipes/{st['recipe']['id']}/build", 501, "docker-operation-not-supported", bearer=None, what="recipe build")
        want(anon, "POST", f"/api/recipes/{st['recipe']['id']}/build", 501, "docker-operation-not-supported", bearer=code, what="recipe build")
        after = inspect(ids["scoped"])
        expect(after["State"] == before_state and all(exists(c) for c in st["made"]),
               "the unsupported attempts changed nothing: same state, all four test containers still there", [before_state, after["State"]])
        out["unsupported"] = "logs/exec/stop/start/images/networks/volumes/exec/build: 501 docker-operation-not-supported; write verbs: 405; container unchanged"
        s, hdr_doc, hdr = app_client.go("GET", "/api/containers")
        expect(hdr.get("x-neocloud-revision") == st["revision"], "served revision is the deployed one", [hdr.get("x-neocloud-revision"), st["revision"]])
        report["served_revision"] = hdr["x-neocloud-revision"]
        return out

    # -- 7
    def s7():
        pa, ids = st["pa"], ids_()
        out = {}
        port = pa.port
        refused = [f"http://192.0.2.1:{port}", f"http://localhost:{port}", f"http://127.0.0.1:{port}/x", f"http://user@127.0.0.1:{port}",
                   f"https://127.0.0.1:{port}", f"http://[::1]:{port}", f"http://127.0.0.2:{port}", f"http://127.0.0.1.nip.io:{port}"]
        before = None
        for url in refused:
            set_secret(node, APP, "CONTAINERS_PROVIDER_URL", url)
            if before is None:
                # the first swap: until it takes effect the app still holds the real address, so the provider may be asked
                # while this check polls. Count from the first observed refusal on.
                eventually(lambda: (lambda x: (x[1].get("reason") == "not-loopback", x))(app_client.go("GET", "/api/containers")[:2]),
                           f"{url} refused")
                before = counters(pa)
            else:
                time.sleep(1.0)  # a secret is hot-swapped in about 0.1 s (a7-host measured); every refused value looks alike
            for path in ("/api/docker", "/api/containers", f"/api/containers/{ids['scoped']}"):
                doc = want(app_client, "GET", path, 503, "docker-provider-unavailable", what=f"{url} {path}")
                expect(doc["reason"] == "not-loopback", "reason not-loopback", doc)
        untouched(pa, before, reads=1)
        out["not_loopback"] = f"{len(refused)} addresses refused by the app before any request; from the first refusal on, the provider's counters did not move"
        dead = a6.closed_loopback_url()
        set_secret(node, APP, "CONTAINERS_PROVIDER_URL", dead)
        eventually(lambda: (lambda x: (x[1].get("reason") == "unreachable", x))(app_client.go("GET", "/api/containers")[:2]), "closed port")
        want(app_client, "GET", "/api/docker", 503, "docker-provider-unavailable", what="closed loopback port")
        out["closed_port"] = "503 docker-provider-unavailable, reason unreachable"
        # a wrong credential at the right place
        set_secret(node, APP, "CONTAINERS_PROVIDER_URL", pa.url())
        set_secret(node, APP, "CONTAINERS_PROVIDER_TOKEN", "f" * 64)
        eventually(lambda: (lambda x: (x[1].get("code") == "docker-provider-rejected-credential", x))(app_client.go("GET", "/api/containers")[:2]),
                   "wrong credential")
        mid = counters(pa)
        expect(mid["unauthorized"] > before["unauthorized"], "the provider counted the wrong credential", [before, mid])
        want(app_client, "GET", "/api/docker", 502, "docker-provider-rejected-credential", what="wrong provider credential")
        out["wrong_credential"] = "502 docker-provider-rejected-credential; the provider counted each 401"
        # a daemon that cannot be reached: a second provider whose Docker client points at a socket that is not there
        dead_path = os.path.join(scratch, "dead.sock")
        st["dead"] = socket.socket(socket.AF_UNIX)
        st["dead"].bind(dead_path)  # a real Unix socket, owned by this user, that nothing listens on: the daemon is "down"
        pb = new_provider("b", free_port(), socket_path=dead_path)
        set_secret(node, APP, "CONTAINERS_PROVIDER_URL", pb.url())
        set_secret(node, APP, "CONTAINERS_PROVIDER_TOKEN", pb.token)
        eventually(lambda: (lambda x: (x[0] == 503 and x[1].get("status") == "unavailable", x))(app_client.go("GET", "/api/docker")[:2]), "daemon unreachable")
        s, d, _ = app_client.go("GET", "/api/docker")
        expect(d["docker"]["state"] == "unreachable" and d["docker"]["problem"], "the unreachable daemon is reported, not hidden", d)
        s2, d2, _ = app_client.go("GET", "/api/containers")
        expect(s2 == 503 and d2["code"] == "docker-unreachable", "list says docker-unreachable (503), never an empty list", [s2, d2])
        s3, d3, _ = app_client.go("GET", f"/api/containers/{ids['scoped']}")
        expect(s3 == 503 and d3["code"] == "docker-unreachable", "inspect says docker-unreachable (503), not 404", [s3, d3])
        out["daemon_unreachable"] = {"health": d["docker"], "list": d2["code"], "inspect": d3["code"]}
        # stop the provider: a typed refusal; then bring the real one back
        pb.stop()
        eventually(lambda: (lambda x: (x[1].get("reason") == "unreachable", x))(app_client.go("GET", "/api/containers")[:2]), "provider stopped")
        out["provider_stopped"] = "503 docker-provider-unavailable, reason unreachable"
        set_secret(node, APP, "CONTAINERS_PROVIDER_URL", pa.url())
        set_secret(node, APP, "CONTAINERS_PROVIDER_TOKEN", pa.token)
        eventually(lambda: (lambda x: (x[0] == 200, x))(app_client.go("GET", "/api/containers")[:2]), "provider restored")
        s, lst, _ = app_client.go("GET", "/api/containers")
        expect(lst["containers"] == [expected_summary(inspect(ids["scoped"]), scope)], "the real provider is back and exact", lst)
        out["restored"] = "the configured provider answers the same list again"
        return out

    # -- 8
    def s8():
        pa, ids = st["pa"], ids_()
        dep = a6.deploy(node, SIBLING, st["app"])
        report["sibling_revision"] = dep["revision"]
        for name, value in (("CONTAINERS_ACCESS_SHA256", code_digest), ("CONTAINERS_PROVIDER_URL", pa.url()), ("CONTAINERS_PROVIDER_TOKEN", pa.token)):
            set_secret(node, SIBLING, name, value)
        view = a6.grant(node, SIBLING, [m for m in DECLARED if m != "hyper"])
        expect(view["pending"] == ["hyper"], "only hyper is pending on the sibling", view)
        sib = AppClient(node, SIBLING, code)
        a6.wait_for(lambda: (lambda r: (r[0] == 200, r))(node.call("GET", f"/apps/{SIBLING}/api/health")), "sibling serving")
        before = counters(pa)
        for path in ("/api/docker", "/api/containers", f"/api/containers/{ids['scoped']}"):
            want(sib, "GET", path, 403, "native-http-not-granted", what=f"sibling {path}")
        untouched(pa, before, reads=1)
        s, lst, _ = app_client.go("GET", "/api/containers")
        expect(s == 200 and len(lst["containers"]) == 1, "the granted app still works beside it", [s, lst])
        return {"sibling_revision": dep["revision"], "pending": view["pending"], "outcome": "403 native-http-not-granted on every Docker route; provider untouched"}

    # -- 9
    def s9():
        pa, ids = st["pa"], ids_()
        node.stop()
        node.start()
        a6.wait_for(lambda: (lambda r: (r[0] == 200 and isinstance(r[1], dict) and r[1].get("status") == "ok", r))(
            node.call("GET", f"/apps/{APP}/api/health")), "containers serving after restart")
        a6.wait_for(lambda: (lambda r: (r[0] == 200, r))(node.call("GET", f"/apps/{SIBLING}/api/health")), "sibling serving after restart")
        rev = a6.served_revision(node, APP)
        expect(rev == st["revision"], "the same revision after the restart", [rev, st["revision"]])
        expect(a6.served_revision(node, SIBLING) == report["sibling_revision"], "the sibling keeps its revision")
        view = node.api("GET", f"/api/apps/{APP}/grants")[1]
        expect(sorted(view["granted"]) == sorted(DECLARED) and not view["pending"], "grants persisted", view)
        s, lst, hdr = app_client.go("GET", "/api/containers")
        expect(s == 200 and lst["containers"] == [expected_summary(inspect(ids["scoped"]), scope)], "list equals Docker after the restart", [s, lst])
        expect(hdr["x-neocloud-revision"] == st["revision"], "served revision after restart")
        s, one, _ = app_client.go("GET", f"/api/containers/{ids['scoped']}")
        expect(s == 200 and one["container"] == expected_detail(inspect(ids["scoped"]), scope), "inspect equals Docker after the restart", one)
        want(anon, "GET", "/api/containers", 401, "unauthorized", bearer=None, what="access still enforced after the restart")
        s, rl, _ = app_client.go("GET", "/api/recipes", None)
        expect(any(x["id"] == st["recipe"]["id"] for x in rl["recipes"]), "the recipe survived the restart", rl)
        status, reg = node.call("GET", f"/apps/{DESKTOP}/api/apps")
        expect({e["key"]: {"title": e["value"].get("title"), "url": e["value"].get("url")} for e in reg} == {APP: LAUNCHER}, "registry retained", reg)
        sib = AppClient(node, SIBLING, code)
        before = counters(pa)
        want(sib, "GET", "/api/containers", 403, "native-http-not-granted", what="sibling after restart")
        untouched(pa, before, reads=1)
        report["served_revision_after_restart"] = rev
        return {"revision": rev, "grants": "persisted", "recipe": "persisted", "registry": "retained", "sibling": "still refused"}

    # -- 10
    def s10():
        ids = ids_()
        docker("stop", "-t", "1", ids["scoped"])
        raw = inspect(ids["scoped"])
        s, lst, _ = app_client.go("GET", "/api/containers")
        expect(s == 200 and lst["containers"] == [expected_summary(raw, scope)] and lst["containers"][0]["state"] == "exited",
               "a stopped container is listed as exited", lst)
        s, one, _ = app_client.go("GET", f"/api/containers/{ids['scoped']}")
        expect(s == 200 and one["container"] == expected_detail(raw, scope) and one["container"]["running"] is False,
               "inspect reports it not running", one)
        out = {"exited": {"state": one["container"]["state"], "exit_code": one["container"]["exit_code"]}}
        for cid in st["made"]:
            docker("rm", "-f", cid)
        st["made"] = []
        mine = docker("ps", "-a", "-q", "--filter", f"label=a7c.run={run_id}").split()
        expect(not mine, "no container of this run remains", mine)
        s, lst, _ = app_client.go("GET", "/api/containers")
        expect(s == 200 and lst["containers"] == [], "the app lists nothing after the removal", lst)
        got = app_client.go("GET", f"/api/containers/{ids['scoped']}")[:2]
        expect(got[0] == 404 and got[1]["code"] == "not-found", "inspect of the removed container is 404", got)
        left = [k for k, c in ids.items() if exists(c)]
        expect(not left, "none of the four test container ids remains in Docker", left)
        out["cleanup"] = "4 test containers removed by id; the app lists none; none of the four ids, and nothing labeled with this run, remains"
        return out

    ok = True
    try:
        for n, title, fn in ((0, "environment", s0), (1, "Docker pre-state", s1), (2, "build and read the sealed app", s2),
                             (3, "test containers and the provider, direct", s3), (4, "fresh node: desktop, then Containers", s4),
                             (5, "unconfigured, unauthorized, no provider, hyper withheld", s5),
                             (6, "real Docker answers through the deployed app; scope; unsupported operations", s6),
                             (7, "addresses refused, wrong credential, daemon unreachable, provider stopped", s7),
                             (8, "sibling without the hyper grant", s8), (9, "restart on the same data", s9),
                             (10, "stopped container, removal, cleanup", s10)):
            if not step(n, title, fn):
                ok = False
                break
    finally:
        for cid in list(st["made"]):
            docker("rm", "-f", cid, check=False)
        leftover = docker("ps", "-a", "-q", "--filter", f"label=a7c.run={run_id}", check=False).split()
        if leftover:  # a container of this run (its label) that the ids above did not name
            docker("rm", "-f", *leftover, check=False)
        report["residue"] = {"labeled_left": docker("ps", "-a", "-q", "--filter", f"label=a7c.run={run_id}", check=False).split(),
                             "ids_left": [c for c in st.get("ids", {}).values() if exists(c)]}
        report["residue_free"] = not report["residue"]["labeled_left"] and not report["residue"]["ids_left"]
        if "dead" in st:
            st["dead"].close()
        node.stop()
        for p in provs:
            p.stop()
    report["passed"] = ok and report["residue_free"] and all(r["outcome"] == "pass" for r in report["steps"]) and len(report["steps"]) == 11
    blocked = next((r for r in report["steps"] if r["outcome"] != "pass"), None)
    report["blocked_at"] = None if report["passed"] else (blocked and {"step": blocked["step"], "title": blocked["title"], "detail": blocked["detail"]})
    report["elapsed_s"] = round(time.time() - started, 1)
    return report


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--scratch", required=True)
    ap.add_argument("--neoc", required=True)
    ap.add_argument("--neocloud", required=True)
    ap.add_argument("--containers", required=True)
    ap.add_argument("--apps", required=True)
    ap.add_argument("--hyper", required=True)
    ap.add_argument("--hyper-sha", required=True)
    ap.add_argument("--image", required=True, help="a local image, by digest")
    ap.add_argument("--port", type=int, default=18160)
    ap.add_argument("--report")
    a = ap.parse_args()
    scratch = os.path.abspath(a.scratch)
    if not scratch.startswith(SCRATCH_PREFIX) or os.path.exists(scratch):
        ap.error(f"--scratch must be a new path under {SCRATCH_PREFIX}*")
    if not a6.port_free(a.port):
        ap.error(f"port {a.port} is in use")
    a.scratch = scratch
    os.makedirs(scratch, mode=0o700)
    report = run(a)
    path = a.report or os.path.join(scratch, "report.json")
    with open(path, "w") as f:
        json.dump(report, f, indent=2, sort_keys=True, default=str)
    print("PASSED" if report["passed"] else f"NOT PASSED: {report['blocked_at']}")
    print("report:", path)
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
