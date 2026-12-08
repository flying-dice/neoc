#!/usr/bin/env python3
"""A7 Containers: the operator-side Docker provider. Read-only, scoped by one label, loopback only.

    CONTAINERS_PROVIDER_TOKEN=<32+ chars> python3 -I provider.py serve --config provider.json
    # provider.json: {"owner": "a7-containers", "scope_label": "neoc.containers.scope", "scope": "<value>", "port": 18200,
    #                 "socket": "/var/run/docker.sock"}   (socket optional: that is the default)

A separate process the node operator starts. The Containers app (a sealed app carrying its own `hyper`) reaches it over
127.0.0.1 with a bearer; the app has no Docker socket, no command line and no host path. Python standard library only.

Surface (everything else is 404, a known route with another method is 405, and an unauthenticated request is 401 before any
routing, so an unknown path also answers 401):

    GET /v1/health            the Docker daemon's state and version, the scope, the operations this provider has, counters
    GET /v1/containers        the containers carrying exactly the configured scope label
    GET /v1/containers/<id>   one of them (id: 12 to 64 hex digits, the id the list gave)

Deliberately NOT here: create, start, stop, restart, remove, exec, attach, logs, build, pull, images, networks, volumes,
Docker's socket, a shell, any remote target. The only Docker subcommands this process ever runs are `version`, `ps` and
`inspect`, as an argument list (never a shell), with fixed flags; the only request-derived value that reaches Docker is a
hex id validated by `^[0-9a-f]{12,64}$` and then required to be the prefix of an id Docker returned for a labeled container.

Scope: a container is visible only if `Config.Labels[scope_label] == scope`, tested on Docker's own inspect output after the
list, and again for an id lookup (a decoy with another value, or without the label, answers exactly as an id that does not
exist). The answer carries the scope labels only (`neoc.containers.*`): no environment, command, mount source or other label.

Docker endpoint: one local Unix socket, `/var/run/docker.sock` unless the config's `socket` names another absolute path. The
socket is verified before the provider listens (it resolves to an existing Unix socket owned by root or by the provider's own
user) and every Docker call carries it as an explicit `--host unix://<socket>`, with `--config` an empty directory this process
owns. Remote endpoints (`tcp://`, `ssh://`, `npipe://`, any `scheme://`, a relative path) are refused at start. The ambient
`DOCKER_HOST`, `DOCKER_CONTEXT`, `DOCKER_CONFIG` and every other `DOCKER_*` variable are never passed on: the Docker client runs
with a fixed environment of its own (PATH, and HOME set to that empty directory).

The token comes from the environment, at least 32 characters, never a file or an argument; it is compared in constant time.
The server binds 127.0.0.1 and refuses to run as root. There is no access log.
"""
import argparse, atexit, hmac, json, os, re, shutil, signal, stat, subprocess, sys, tempfile, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ID = re.compile(r"^[0-9a-f]{12,64}$")
LABEL_KEY = re.compile(r"^neoc\.containers\.[a-z0-9._-]{1,48}$")
VALUE = re.compile(r"^[A-Za-z0-9._-]{1,64}$")
OPERATIONS = ["list", "inspect"]
DEFAULT_SOCKET = "/var/run/docker.sock"
CLIENT_PATH = "/usr/local/bin:/usr/bin:/bin"  # where the Docker client is looked for, and its whole PATH
DOCKER_TIMEOUT = 15
MAX_CONTAINERS = 200


class Unavailable(Exception):
    """Docker could not answer: the daemon, the client binary or a time limit."""


def verified_socket(path):
    """The resolved path of a local Docker Unix socket, or ValueError saying why this is not one.

    Refused: anything that is not an absolute filesystem path (so every `scheme://` endpoint, remote or not), a path with a
    control character or a comma, a path that does not resolve to an existing Unix socket, and a socket owned by neither root
    nor the user this process runs as."""
    if not isinstance(path, str) or not path.startswith("/") or "://" in path or any(c in path for c in "\0\n\r,"):
        raise ValueError("the Docker endpoint must be the absolute path of a local Unix socket (no tcp://, ssh:// or other scheme)")
    real = os.path.realpath(path)
    try:
        st = os.stat(real)
    except OSError:
        raise ValueError(f"{path} does not exist") from None
    if not stat.S_ISSOCK(st.st_mode):
        raise ValueError(f"{path} is not a Unix socket")
    if st.st_uid not in (0, os.geteuid()):
        raise ValueError(f"{path} is owned by uid {st.st_uid}, neither root nor this user")
    return real


def docker_binary(name):
    """The absolute path of the Docker client: a bare name found on CLIENT_PATH, never a path taken from elsewhere."""
    if not isinstance(name, str) or "/" in name or not re.fullmatch(r"[A-Za-z0-9._-]{1,32}", name):
        raise ValueError("docker must be a bare program name")
    found = shutil.which(name, path=CLIENT_PATH)
    if not found:
        raise ValueError(f"{name} is not on {CLIENT_PATH}")
    return found


class Docker:
    """The Docker client, pinned to one verified local socket. The environment it gets is built here, not inherited."""

    def __init__(self, binary, socket):
        self.binary, self.socket = binary, socket
        self.config = tempfile.mkdtemp(prefix="containers-provider-docker-")  # empty, 0700: no contexts, no credentials
        atexit.register(shutil.rmtree, self.config, True)
        self.prefix = [binary, "--host", f"unix://{socket}", "--config", self.config]
        self.env = {"PATH": CLIENT_PATH, "HOME": self.config}

    def endpoint(self):
        return f"unix://{self.socket}"

    def run(self, *args):
        argv = [*self.prefix, *args]
        try:
            r = subprocess.run(argv, capture_output=True, text=True, timeout=DOCKER_TIMEOUT, env=self.env, stdin=subprocess.DEVNULL)
        except (OSError, subprocess.TimeoutExpired) as e:
            raise Unavailable(f"docker did not run: {type(e).__name__}") from None
        if r.returncode != 0:
            raise Unavailable((r.stderr.strip().splitlines() or ["docker failed"])[-1][:200])
        return r.stdout

    def version(self):
        return self.run("version", "--format", "{{.Server.Version}}").strip()

    def inspect(self, ids):
        out = json.loads(self.run("inspect", "--type", "container", *ids)) if ids else []
        return out if isinstance(out, list) else []

    def list_ids(self, label, value):
        text = self.run("ps", "-a", "-q", "--no-trunc", "--filter", f"label={label}={value}")
        return [line for line in text.split() if ID.match(line)][:MAX_CONTAINERS]


class Provider:
    def __init__(self, cfg, token, docker):
        self.owner, self.label, self.scope, self.token, self.docker = cfg["owner"], cfg["scope_label"], cfg["scope"], token, docker
        self.lock = threading.Lock()
        self.counters = {"requests": 0, "unauthorized": 0, "not_found": 0}

    def bump(self, key):
        with self.lock:
            self.counters[key] += 1

    def scope_doc(self):
        return {"owner": self.owner, "label": self.label, "value": self.scope}

    def in_scope(self, raw):
        # Docker reports `Labels: null` for a container with no labels at all: that is "no labels", not an error
        return ((raw.get("Config") or {}).get("Labels") or {}).get(self.label) == self.scope

    def view(self, raw, full):
        state, config, host = raw.get("State") or {}, raw.get("Config") or {}, raw.get("HostConfig") or {}
        labels = {k: v for k, v in (config.get("Labels") or {}).items() if k.startswith("neoc.containers.")}
        out = {
            "id": raw["Id"], "name": raw.get("Name", "").lstrip("/"), "image": config.get("Image"), "image_id": raw.get("Image"),
            "created": raw.get("Created"), "state": state.get("Status"), "labels": labels,
            "network_mode": host.get("NetworkMode"),
        }
        if full:
            out.update({
                "running": bool(state.get("Running")), "exit_code": state.get("ExitCode"), "started_at": state.get("StartedAt"),
                "finished_at": state.get("FinishedAt"), "restart_policy": (host.get("RestartPolicy") or {}).get("Name") or "no",
                "privileged": bool(host.get("Privileged")), "read_only_rootfs": bool(host.get("ReadonlyRootfs")),
                "cap_drop": sorted(host.get("CapDrop") or []), "mounts": len(raw.get("Mounts") or []),
                "published_ports": sum(1 for v in ((raw.get("NetworkSettings") or {}).get("Ports") or {}).values() if v),
            })
        return out

    # each returns (status, document)
    def health(self):
        c = dict(self.counters)
        try:
            version = self.docker.version()
        except Unavailable as e:
            return 503, {"status": "unavailable", "docker": {"state": "unreachable", "endpoint": self.docker.endpoint(), "problem": str(e)},
                         "scope": self.scope_doc(), "operations": OPERATIONS, "counters": c}
        return 200, {"status": "ok", "docker": {"state": "reachable", "endpoint": self.docker.endpoint(), "version": version}, "scope": self.scope_doc(),
                     "operations": OPERATIONS, "counters": c}

    def containers(self):
        try:
            ids = self.docker.list_ids(self.label, self.scope)
            rows = [self.view(r, False) for r in self.docker.inspect(ids) if self.in_scope(r)]
        except Unavailable as e:
            return 503, {"status": "unavailable", "code": "docker-unreachable", "error": str(e)}
        rows.sort(key=lambda r: (r["created"] or "", r["id"]))
        return 200, {"scope": self.scope_doc(), "containers": rows}

    def container(self, ident):
        try:
            found = [r for r in self.docker.inspect([ident]) if r.get("Id", "").startswith(ident) and self.in_scope(r)]
        except Unavailable as e:
            if "No such" in str(e):
                found = []
            else:
                return 503, {"status": "unavailable", "code": "docker-unreachable", "error": str(e)}
        if not found:
            self.bump("not_found")
            return 404, {"error": "No such container in this scope.", "code": "not-found"}
        return 200, {"scope": self.scope_doc(), "container": self.view(found[0], True)}


def make_handler(provider):
    class Handler(BaseHTTPRequestHandler):
        server_version = "containers-provider"
        sys_version = ""
        protocol_version = "HTTP/1.1"

        def reply(self, status, doc, close=False):
            """`close`: for an answer sent before the request body was read, so the connection cannot carry another request."""
            body = json.dumps(doc, sort_keys=True).encode()
            self.send_response(status)
            self.send_header("content-type", "application/json")
            self.send_header("cache-control", "no-store")
            self.send_header("content-length", str(len(body)))
            if close:
                self.send_header("connection", "close")
                self.close_connection = True
            self.end_headers()
            self.wfile.write(body)

        def handle_any(self):
            provider.bump("requests")
            header = self.headers.get("authorization", "")
            given = header[7:] if header.startswith("Bearer ") else ""
            if not hmac.compare_digest(given.encode(), provider.token.encode()):
                provider.bump("unauthorized")
                return self.reply(401, {"error": "Unauthorized.", "code": "unauthorized"}, close=True)  # body, if any, is unread
            length = self.headers.get("content-length") or "0"
            if not (length.isascii() and length.isdigit()) or int(length) > 0 or self.headers.get("transfer-encoding"):  # no route takes a body
                return self.reply(413, {"error": "No operation takes a request body.", "code": "no-body"}, close=True)
            path = self.path
            if "?" in path or "%" in path or "//" in path:
                return self.reply(404, {"error": "Not found.", "code": "not-found"})
            route = None
            if path == "/v1/health":
                route = provider.health
            elif path == "/v1/containers":
                route = provider.containers
            else:
                m = re.fullmatch(r"/v1/containers/([0-9a-f]{12,64})", path)
                if m and ID.match(m.group(1)):
                    route = lambda: provider.container(m.group(1))
            if route is None:
                return self.reply(404, {"error": "Not found.", "code": "not-found"})
            if self.command != "GET":
                return self.reply(405, {"error": "Read-only: use GET.", "code": "read-only"})
            self.reply(*route())

        do_GET = do_POST = do_PUT = do_DELETE = do_PATCH = do_HEAD = do_OPTIONS = handle_any

        def log_message(self, *a):
            pass

    return Handler


def load_config(path):
    """The validated config, with `socket` resolved to a verified local Unix socket and `docker` to the client's path."""
    with open(path, encoding="utf-8") as f:
        cfg = json.load(f)
    need = {"owner", "scope_label", "scope", "port"}
    if not isinstance(cfg, dict) or set(cfg) - need - {"docker", "socket"} or need - set(cfg):
        raise SystemExit(f"config keys must be {sorted(need)} (and optionally docker, socket)")
    if not LABEL_KEY.match(cfg["scope_label"]) or not VALUE.match(str(cfg["scope"])) or not VALUE.match(str(cfg["owner"])):
        raise SystemExit("scope_label must be neoc.containers.<name>; scope and owner must be [A-Za-z0-9._-]{1,64}")
    if not isinstance(cfg["port"], int) or isinstance(cfg["port"], bool) or not 1 <= cfg["port"] <= 65535:
        raise SystemExit("port must be an integer 1..65535")
    try:
        cfg["socket"] = verified_socket(cfg.get("socket", DEFAULT_SOCKET))
        cfg["docker"] = docker_binary(cfg.get("docker", "docker"))
    except ValueError as e:
        raise SystemExit(str(e)) from None
    return cfg


def serve(args):
    if hasattr(os, "geteuid") and os.geteuid() == 0:
        raise SystemExit("refusing to run as root")
    token = os.environ.get("CONTAINERS_PROVIDER_TOKEN", "")
    if len(token) < 32:
        raise SystemExit("CONTAINERS_PROVIDER_TOKEN must be set to at least 32 characters")
    cfg = load_config(args.config)
    ambient = sorted(k for k in os.environ if k.startswith("DOCKER_"))
    provider = Provider(cfg, token, Docker(cfg["docker"], cfg["socket"]))
    server = ThreadingHTTPServer(("127.0.0.1", cfg["port"]), make_handler(provider))
    server.daemon_threads = True
    print(f"listening 127.0.0.1:{cfg['port']} scope {cfg['scope_label']}={cfg['scope']} operations {','.join(OPERATIONS)} "
          f"docker unix://{cfg['socket']} ignoring ambient {','.join(ambient) or 'no DOCKER_*'}", flush=True)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))  # so atexit runs and the empty --config directory is removed
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("serve")
    s.add_argument("--config", required=True)
    serve(ap.parse_args())


if __name__ == "__main__":
    sys.exit(main())
