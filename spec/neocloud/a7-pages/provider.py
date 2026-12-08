#!/usr/bin/env python3
"""Pages publication provider: the operator-side capability that Pages is waiting for. Standard library only.

    PAGES_PROVIDER_TOKEN=<32+ chars> python3 -I provider.py serve --config provider.json

What it is. A small HTTP service the node operator runs on the machine that has Docker. It publishes an
operator-approved folder of static files, read-only, through the official nginx image, on a loopback port, and takes the
publication down again. It is not a Docker proxy, a file API or a process runner: there is no endpoint that accepts an
image, a command, a mount, a flag or a host path outside the configured roots.

    GET    /v1/health            {"ok", "docker", "sites", "owner"}
    GET    /v1/sites             {"server": {...}, "sites": [...]}                 (Pages `list_sites`)
    POST   /v1/sites             {"name", "folder", "port"}  -> 201 {"added", "id", "server", "site"}   (`add_site`)
    DELETE /v1/sites/<id>        -> 200 {"removed": 1, "server": {...}}             (`remove_site`)
    DELETE /v1/sites?name=<name> -> 200 {"removed": n, "server": {...}}  every site with exactly that name
    GET    /v1/sites/<id>/log    {"lines": [...]}                                   (the server's own log, last 100)

Every request needs `Authorization: Bearer <token>`; without it the answer is 401 whatever the path (deny by default).

The configuration (JSON file; the token is only ever read from the environment):

    roots        absolute directories. A site's folder must be one of them or below one, after symlinks are resolved.
                 Each root must be at least two components below the disk root, hold no comma, quote or control character,
                 not overlap `state_dir`, and (POSIX) be owned by the provider's user or root, not group- or other-writable,
                 with every ancestor owned by that user or root and not group/other-writable unless sticky (like /tmp).
    ports        the host ports a site may use: integers or "from-to" strings. Published as 127.0.0.1:<port> only.
    image        `nginx:<tag>` or `nginx@sha256:<digest>`. The operator pins it; requests cannot change it.
    owner        a short lowercase label. The provider manages only containers carrying `pages.owner=<owner>`, named
                 `<owner>-site-<id>`, and never touches any other container.
    state_dir    where the never-reused id counter and the per-request cidfiles live (never the site's folder); mode 0700.
    docker_host  REQUIRED: the one daemon to use, `unix:///<socket>`, `npipe:////./pipe/<name>` or `tcp://127.0.0.1:<port>`.
                 It is passed as `docker --host`; DOCKER_HOST, DOCKER_CONTEXT and an ambient DOCKER_CONFIG are removed from
                 the child's environment and an empty private config directory is used, so no context can redirect it.
    docker       the docker CLI to run (default "docker").
    listen_port  the provider's own loopback port (0 picks one).

Trust model, exactly. Roots are operator-controlled, trusted configuration. The provider resolves the folder with realpath,
checks it lies inside a root, and hands that path to Docker, which resolves it again when it mounts. The root checks above
shrink who can change those paths to the provider's own user and root; they do NOT protect against an operator, that user or
root, or anyone else who can write inside an approved root (for example by swapping a folder for a symlink between the check
and the mount), and a symlink inside an approved folder that points outside it is followed by the host only if the operator
placed it there. The provider only re-checks `realpath(folder) == folder` immediately before `docker run`.

Cleanup is by exact id only. A start that fails removes at most the container this very call created: the id Docker wrote to an
exclusive per-request `--cidfile`, and only after its labels show this provider's owner and this request's random
`pages.request` token. A container found by name, or one with another owner or another request token, is never removed; a
name collision with a foreign container is refused (409) and changes nothing. Removal of published sites uses the full id of a
container listed under this provider's owner label. Images are never pulled (`--pull never`): the pinned image must already
be present locally.

What each site gets: one container with the folder bind-mounted read-only at nginx's web root, a read-only root
filesystem, tmpfs for nginx's scratch directories, all capabilities dropped except the four nginx's master process
needs, no-new-privileges, 64 MiB and 64 processes at most, `--restart no`. The provider never writes into the folder.

Deviations from the Pages requirements, all deliberate for this Alpha slice and recorded in the README: one container per
site instead of one shared server (decision 002), no hostnames and so no shared port (decision 003), and no site is kept
while Docker is unreachable (decision 012), because the containers' labels are the only store.
"""
import argparse
import hmac
import http.server
import json
import os
import re
import secrets
import stat
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

WEB_ROOT = "/usr/share/nginx/html"
MAX_SITES, MAX_NAME, MAX_FOLDER, MAX_BODY, LOG_LINES = 100, 80, 1024, 16384, 100
SERVE_WAIT_S = 4.0
OWNER_RE = re.compile(r"^[a-z0-9][a-z0-9-]{2,30}$")
IMAGE_RE = re.compile(r"^nginx(:[A-Za-z0-9][A-Za-z0-9._-]{0,127}|@sha256:[0-9a-f]{64})$")


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """Never follow a redirect: the health probe talks to 127.0.0.1:<site port> and nowhere else, so a 3xx is only a
    status (the site is not serving its index) and its Location is never fetched."""

    def redirect_request(self, *_args, **_kwargs):
        return None


NO_PROXY = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect)


class Refused(Exception):
    """A request the provider will not carry out: an HTTP status and a plain sentence."""

    def __init__(self, status, message):
        super().__init__(message)
        self.status, self.message = status, message


def _ports(spec):
    out = set()
    for item in spec:
        if isinstance(item, int) and not isinstance(item, bool):
            lo = hi = item
        elif isinstance(item, str) and re.fullmatch(r"\d{1,5}-\d{1,5}", item):
            lo, hi = (int(p) for p in item.split("-"))
        else:
            raise ValueError(f"ports: {item!r} is not an integer or 'from-to'")
        if not (1 <= lo <= hi <= 65535) or hi - lo > 1000:
            raise ValueError(f"ports: {item!r} is not a range of at most 1001 ports within 1 to 65535")
        out.update(range(lo, hi + 1))
    if not out:
        raise ValueError("ports: at least one port is required")
    return frozenset(out)


DOCKER_HOST_RE = re.compile(r"^(unix:///[^\s,\"']+|npipe:////\./pipe/[A-Za-z0-9_.-]+|tcp://127\.0\.0\.1:\d{1,5})$")
BAD_PATH_CHARS = re.compile(r"[\x00-\x1f\x7f,\"']")
AMBIENT_DOCKER_ENV = ("DOCKER_HOST", "DOCKER_CONTEXT", "DOCKER_CONFIG", "DOCKER_TLS_VERIFY", "DOCKER_CERT_PATH", "DOCKER_API_VERSION")


def _check_trusted_dir(root):
    """POSIX only: the root and each ancestor must belong to the provider's user or to root. The root must not be writable
    by group or others; an ancestor must not be either, unless it is sticky (a sticky world-writable directory such as /tmp
    stops others from renaming what they do not own). Not enforced on Windows, where this module only runs for the tests."""
    if os.name != "posix":
        return
    me, path = os.getuid(), root
    while True:
        st = os.stat(path)
        if st.st_uid not in (0, me):
            raise ValueError(f"roots: {path} is owned by uid {st.st_uid}, not by this user or root")
        sticky_ancestor = path != root and st.st_mode & stat.S_ISVTX
        if st.st_mode & 0o022 and not sticky_ancestor:
            raise ValueError(f"roots: {path} is writable by group or others (mode {stat.S_IMODE(st.st_mode):o})")
        parent = os.path.dirname(path)
        if parent == path:
            return
        path = parent


class Config:
    def __init__(self, roots, ports, image, owner, state_dir, docker_host, docker="docker", listen_port=0):
        if not roots or not all(isinstance(r, str) and os.path.isabs(r) for r in roots):
            raise ValueError("roots: one or more absolute directories are required")
        if not isinstance(state_dir, str) or not os.path.isabs(state_dir):
            raise ValueError("state_dir: an absolute path is required")
        self.state_dir = os.path.realpath(state_dir)
        self.roots = []
        for r in roots:
            real = os.path.realpath(r)
            if BAD_PATH_CHARS.search(real):
                raise ValueError("roots: a path may not contain commas, quotes or control characters")
            parts = [p for p in os.path.splitdrive(real)[1].replace("\\", "/").split("/") if p]
            if len(parts) < 2:
                raise ValueError(f"roots: {real} is too close to the root of the disk (at least two path components are required)")
            if not os.path.isdir(real):
                raise ValueError(f"roots: {r} is not a directory")
            if _inside(self.state_dir, real) or _inside(real, self.state_dir):
                raise ValueError("roots: a root and the provider's state directory may not contain one another")
            _check_trusted_dir(real)
            self.roots.append(real)
        self.ports = _ports(ports)
        if not IMAGE_RE.match(image or ""):
            raise ValueError("image: must be nginx:<tag> or nginx@sha256:<digest>")
        if not OWNER_RE.match(owner or ""):
            raise ValueError("owner: 3 to 31 characters of a-z, 0-9 and '-'")
        if not isinstance(docker_host, str) or not DOCKER_HOST_RE.match(docker_host):
            raise ValueError("docker_host: unix:///<socket>, npipe:////./pipe/<name> or tcp://127.0.0.1:<port> is required "
                             "(no ambient Docker context or DOCKER_HOST is read)")
        self.image, self.owner, self.docker, self.docker_host, self.listen_port = image, owner, docker, docker_host, int(listen_port)

    @classmethod
    def load(cls, path):
        with open(path) as f:
            raw = json.load(f)
        known = {"roots", "ports", "image", "owner", "state_dir", "docker_host", "docker", "listen_port"}
        extra = set(raw) - known
        if extra:
            raise ValueError(f"unknown configuration keys: {sorted(extra)}")
        return cls(**raw)


def _reason(err):
    """The line of Docker's stderr that says what went wrong (not its usage hint), cut short."""
    lines = [line for line in err.splitlines() if line.strip() and not line.startswith("Run 'docker")]
    return (lines[0] if lines else "no reason given")[:300]


def _inside(path, root):
    a, b = os.path.normcase(path), os.path.normcase(root)
    try:
        return os.path.commonpath([a, b]) == b
    except ValueError:  # different drives
        return False


class Pages:
    """The provider's whole behaviour; the HTTP layer only maps requests onto these four methods and `health`."""

    def __init__(self, cfg):
        self.cfg = cfg
        self.lock = threading.Lock()
        os.makedirs(cfg.state_dir, mode=0o700, exist_ok=True)
        if os.name == "posix" and os.stat(cfg.state_dir).st_mode & 0o077:
            raise ValueError(f"state_dir: {cfg.state_dir} must be accessible by its owner only (mode 0700)")
        self.cids = os.path.join(cfg.state_dir, "cids")
        self.docker_config = os.path.join(cfg.state_dir, "docker-config")  # empty: no ambient contexts, plugins or credentials
        for d in (self.cids, self.docker_config):
            os.makedirs(d, mode=0o700, exist_ok=True)
        self.env = {k: v for k, v in os.environ.items() if k not in AMBIENT_DOCKER_ENV}
        self.env["DOCKER_CONFIG"] = self.docker_config

    # -- docker: the only place a process is started, always from a fixed argument list, never through a shell,
    #    always against the one configured daemon (--host), never an ambient context or DOCKER_HOST ----------------------
    def _docker(self, *args, timeout=60):
        argv = [self.cfg.docker, "--host", self.cfg.docker_host, *args]
        try:
            r = subprocess.run(argv, capture_output=True, text=True, timeout=timeout, shell=False, env=self.env)
        except (OSError, subprocess.TimeoutExpired) as e:
            return 127, "", f"{type(e).__name__}: {e}"
        return r.returncode, r.stdout, r.stderr.strip()

    def docker_reachable(self):
        return self._docker("version", "--format", "{{.Server.Version}}", timeout=15)[0] == 0

    def _name(self, site_id):
        return f"{self.cfg.owner}-site-{site_id}"

    def _containers(self):
        """The inspect documents (with their full ids) of this provider's containers, or None when Docker cannot be asked.
        A container counts only if it carries this provider's owner label AND its name has the provider's shape."""
        code, out, _ = self._docker("ps", "-a", "-q", "--no-trunc", "--filter", f"label=pages.owner={self.cfg.owner}")
        if code != 0:
            return None
        ids = [i for i in out.split() if re.fullmatch(r"[0-9a-f]{64}", i)]
        if not ids:
            return []
        code, out, _ = self._docker("inspect", *ids)
        if code != 0:
            return None
        shape = re.compile(re.escape(self.cfg.owner) + r"-site-\d+")
        needed = ("pages.id", "pages.name", "pages.folder", "pages.port")

        def ours(d):
            labels = d["Config"]["Labels"] or {}
            return (labels.get("pages.owner") == self.cfg.owner and shape.fullmatch(d["Name"].lstrip("/"))
                    and all(k in labels for k in needed) and labels["pages.id"].isdigit() and labels["pages.port"].isdigit())

        return [d for d in json.loads(out) if ours(d)]

    def _find(self, docs, site_id):
        cname = self._name(site_id)
        return next((d for d in docs if d["Name"].lstrip("/") == cname), None)

    def _remove_if_created(self, cid, token):
        """`rm -f` the container `cid` only if it is demonstrably the one this request created: its labels carry this
        provider's owner and this request's random token. Anything else is left alone. True when it was removed."""
        if not re.fullmatch(r"[0-9a-f]{64}", cid or ""):
            return False
        code, out, _ = self._docker("inspect", "--format", "{{json .Config.Labels}}", cid)
        if code != 0:
            return False
        try:
            labels = json.loads(out) or {}
        except ValueError:
            return False
        if labels.get("pages.owner") != self.cfg.owner or labels.get("pages.request") != token:
            return False
        return self._docker("rm", "-f", cid)[0] == 0

    # -- ids -----------------------------------------------------------------------------------------------------------
    def _next_id(self):
        path = os.path.join(self.cfg.state_dir, "next-id")
        try:
            with open(path) as f:
                n = int(f.read().strip())
        except (OSError, ValueError):
            n = 1
        tmp = path + ".tmp"
        with open(tmp, "w") as f:
            f.write(str(n + 1))
        os.replace(tmp, path)
        return n

    # -- the view of a site --------------------------------------------------------------------------------------------
    def _probe(self, port, folder):
        """GET / on the published loopback port: (status, whether the body is the folder's index.html)."""
        try:
            with NO_PROXY.open(f"http://127.0.0.1:{port}/", timeout=2) as r:
                body, status = r.read((1 << 20) + 1), r.status
        except urllib.error.HTTPError as e:
            e.close()
            return e.code, False
        except (urllib.error.URLError, OSError):
            return None, False
        try:
            with open(os.path.join(folder, "index.html"), "rb") as f:
                same = f.read((1 << 20) + 1) == body
        except OSError:
            same = False
        return status, same

    def _site(self, doc):
        labels = doc["Config"]["Labels"]
        site = {"id": int(labels["pages.id"]), "name": labels["pages.name"], "folder": labels["pages.folder"],
                "port": int(labels["pages.port"]), "hostnames": [], "enabled": True}
        state = doc["State"]["Status"]
        site["container"] = {"name": doc["Name"].lstrip("/"), "state": state, "image": doc["Config"]["Image"]}
        mounts = [m for m in doc["Mounts"] if m["Destination"] == WEB_ROOT]
        site["read_only"] = bool(mounts) and mounts[0]["RW"] is False and doc["HostConfig"]["ReadonlyRootfs"] is True
        site["problem"], site["served"], site["index_matches"] = None, False, False
        if not os.path.isdir(site["folder"]):
            site["problem"] = "The folder is not there."
        elif state != "running":
            site["problem"] = f"The server is {state}."
        else:
            status, same = self._probe(site["port"], site["folder"])
            site["served"] = status == 200
            site["index_matches"] = same
            if status is None:
                site["problem"] = f"The server is running but not answering on port {site['port']}."
            elif status != 200:
                site["problem"] = f"The server answered {status}."
        return site

    def _server(self, sites, reachable):
        if not reachable:
            return {"state": "absent", "sharedPort": None, "problem": "Docker is not reachable."}
        if not sites:
            return {"state": "absent", "sharedPort": None, "problem": None}
        bad = [s for s in sites if s["container"]["state"] != "running"]
        return {"state": "stopped" if bad else "running", "sharedPort": None,
                "problem": f"{len(bad)} of {len(sites)} servers are not running." if bad else None}

    def list_sites(self):
        docs = self._containers()
        sites = sorted((self._site(d) for d in docs or []), key=lambda s: (s["name"].lower(), s["id"]))
        return {"server": self._server(sites, docs is not None), "sites": sites}

    def health(self):
        docs = self._containers()
        return {"ok": True, "docker": docs is not None, "sites": len(docs or []), "owner": self.cfg.owner}

    # -- validation ----------------------------------------------------------------------------------------------------
    def validate(self, body, existing):
        extra = sorted(set(body) - {"name", "folder", "port", "hostnames"})
        if extra:
            raise Refused(422, f"Unknown field: {extra[0]}.")
        name, folder, port = body.get("name"), body.get("folder"), body.get("port", 0)
        if not isinstance(name, str) or not name.strip():
            raise Refused(422, "Give the site a name.")
        name = name.strip()
        if len(name) > MAX_NAME or any(ord(c) < 32 or ord(c) == 127 for c in name):
            raise Refused(422, f"The name is at most {MAX_NAME} characters, on one line.")
        if body.get("hostnames"):
            raise Refused(422, "Hostnames need the shared-port server, which this node does not offer yet. Use a port.")
        if not isinstance(folder, str) or not folder.strip():
            raise Refused(422, "Give the full path of the folder.")
        if len(folder) > MAX_FOLDER:
            raise Refused(422, f"The folder path is at most {MAX_FOLDER} characters.")
        if any(ord(c) < 32 or ord(c) == 127 or c in ',"\'' for c in folder):
            raise Refused(422, "The folder path may not contain commas, quotes or control characters.")
        if not os.path.isabs(folder):
            raise Refused(422, "Use the full path of a folder, like /srv/sites/blog.")
        if os.path.dirname(os.path.normpath(folder)) == os.path.normpath(folder):
            raise Refused(422, "Choose a folder, not the root of the disk.")
        real = os.path.realpath(folder)
        if not any(_inside(real, root) for root in self.cfg.roots):
            raise Refused(403, "That folder is not one this node publishes.")
        if not os.path.exists(real):
            raise Refused(422, "The folder is not there.")
        if not os.path.isdir(real):
            raise Refused(422, "That is a file, not a folder.")
        index = os.path.join(real, "index.html")
        if not os.path.isfile(index) or not _inside(os.path.realpath(index), real):
            raise Refused(422, "The folder has no index.html.")
        if isinstance(port, bool) or not isinstance(port, int):
            raise Refused(422, "The port is a number, like 8081.")
        if port == 0:
            raise Refused(422, "A site needs a port, a hostname, or both.")
        if port not in self.cfg.ports:
            raise Refused(403, f"Port {port} is not one this node allows.")
        for s in existing:
            if s["port"] == port:
                raise Refused(409, f"Port {port} is the own port of {s['name']}.")
        if len(existing) >= MAX_SITES:
            raise Refused(422, f"At most {MAX_SITES} sites.")
        return name, real, port

    # -- operations ----------------------------------------------------------------------------------------------------
    def add_site(self, body):
        with self.lock:
            docs = self._containers()
            if docs is None:
                raise Refused(503, "Docker is not reachable.")
            name, folder, port = self.validate(body, [self._site(d) for d in docs])
            site_id = self._next_id()
            cname = self._name(site_id)
            token = secrets.token_hex(16)  # this request's mark: only a container carrying it may be cleaned up by this call
            cidfile = os.path.join(self.cids, f"{site_id}-{token}.cid")  # Docker refuses an existing file: exclusive
            if os.path.realpath(folder) != folder:  # the folder moved since validation: refuse rather than mount something else
                raise Refused(409, "The folder changed while it was being published. Try again.")
            args = ["run", "-d", "--pull", "never", "--cidfile", cidfile, "--name", cname, "--restart", "no",
                    "--label", f"pages.owner={self.cfg.owner}", "--label", f"pages.request={token}",
                    "--label", f"pages.id={site_id}", "--label", f"pages.name={name}", "--label", f"pages.folder={folder}",
                    "--label", f"pages.port={port}",
                    "--mount", f"type=bind,source={folder},target={WEB_ROOT},readonly",
                    "-p", f"127.0.0.1:{port}:80",
                    "--read-only", "--tmpfs", "/var/cache/nginx", "--tmpfs", "/var/run", "--tmpfs", "/tmp",
                    "--cap-drop", "ALL", "--cap-add", "CHOWN", "--cap-add", "SETGID", "--cap-add", "SETUID",
                    "--cap-add", "NET_BIND_SERVICE", "--security-opt", "no-new-privileges",
                    "--pids-limit", "64", "--memory", "64m", self.cfg.image]
            code, out, err = self._docker(*args, timeout=120)
            created = ""
            try:
                with open(cidfile) as f:
                    created = f.read().strip()
            except OSError:
                pass
            finally:
                try:
                    os.unlink(cidfile)
                except OSError:
                    pass
            if code != 0:
                # Only what this call demonstrably created is removed, by its exact id: never a container found by name.
                if created:
                    self._remove_if_created(created, token)
                if re.search(r"is already in use by container|name .* is already in use", err):
                    raise Refused(409, f"A container named {cname} already exists and was not created by this provider. Nothing was changed.")
                if re.search(r"port is already allocated|address already in use|ports are not available|Only one usage", err):
                    raise Refused(409, f"Port {port} is already in use on this machine.")
                raise Refused(502, "Docker could not start the server: " + _reason(err))
            cid = out.strip().splitlines()[-1] if out.strip() else created
            site = self._wait_served(cid)
            return {"added": True, "id": site_id, "site": site,
                    "server": self._server([site], True) if site else self.list_sites()["server"]}

    def _wait_served(self, cid):
        deadline, site = time.time() + SERVE_WAIT_S, None
        while True:
            code, out, _ = self._docker("inspect", cid)
            if code == 0:
                site = self._site(json.loads(out)[0])
                if site["served"] or site["container"]["state"] in ("exited", "dead") or time.time() > deadline:
                    return site
            elif time.time() > deadline:
                return site
            time.sleep(0.25)

    def remove_site(self, site_id):
        with self.lock:
            docs = self._containers()
            if docs is None:
                raise Refused(503, "Docker is not reachable.")
            doc = self._find(docs, site_id)
            if doc is None:
                raise Refused(404, "There is no such site.")
            code, _, err = self._docker("rm", "-f", doc["Id"])
            if code != 0:
                raise Refused(502, "Docker could not remove the server: " + _reason(err))
            return {"removed": 1, "server": self.list_sites()["server"]}

    def remove_named(self, name):
        """Every site with exactly this name (Pages `remove_site { name }`); the sandboxed app cannot parse a list."""
        with self.lock:
            docs = self._containers()
            if docs is None:
                raise Refused(503, "Docker is not reachable.")
            matched = [d["Id"] for d in docs if d["Config"]["Labels"].get("pages.name") == name]
            if not matched:
                raise Refused(404, "There is no such site.")
            names = matched
            for cid in matched:
                code, _, err = self._docker("rm", "-f", cid)
                if code != 0:
                    raise Refused(502, "Docker could not remove the server: " + _reason(err))
            return {"removed": len(names), "server": self.list_sites()["server"]}

    def site_log(self, site_id):
        docs = self._containers()
        if docs is None:
            raise Refused(503, "Docker is not reachable.")
        doc = self._find(docs, site_id)
        if doc is None:
            raise Refused(404, "There is no such site.")
        code, out, err = self._docker("logs", "--tail", str(LOG_LINES), doc["Id"])
        if code != 0:
            raise Refused(502, "Docker could not read the log.")
        return {"lines": (out + err).splitlines()[-LOG_LINES:]}


class Handler(http.server.BaseHTTPRequestHandler):
    server_version = "pages-provider"
    sys_version = ""
    protocol_version = "HTTP/1.1"
    timeout = 30

    def log_message(self, *_):  # no access log: bearers never reach one, and the app logs its own calls
        pass

    def _send(self, status, payload, extra=None):
        raw = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("Cache-Control", "no-store")
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(raw)

    def _authorized(self):
        got = self.headers.get("Authorization", "")
        want = "Bearer " + self.server.token
        return hmac.compare_digest(got.encode(), want.encode())

    def _body(self):
        try:
            n = int(self.headers.get("Content-Length", ""))
        except ValueError:
            raise Refused(411, "Send a Content-Length.")
        if n > MAX_BODY:
            raise Refused(413, "The request is too large.")
        try:
            body = json.loads(self.rfile.read(n) or b"null")
        except ValueError:
            raise Refused(400, "Use a JSON object.")
        if not isinstance(body, dict):
            raise Refused(400, "Use a JSON object.")
        return body

    def _name_param(self):
        query = urllib.parse.parse_qs(self.path.partition("?")[2], keep_blank_values=True, max_num_fields=4)
        names = query.get("name", [])
        if set(query) != {"name"} or len(names) != 1 or not names[0]:
            raise Refused(422, "Give the id or the name of the site to remove.")
        return names[0]

    def _route(self):
        path = self.path.split("?", 1)[0]
        pages = self.server.pages
        if path == "/v1/health":
            return {"GET": lambda: (200, pages.health())}
        if path == "/v1/sites":
            return {"GET": lambda: (200, pages.list_sites()),
                    "POST": lambda: (201, pages.add_site(self._body())),
                    "DELETE": lambda: (200, pages.remove_named(self._name_param()))}
        m = re.fullmatch(r"/v1/sites/(\d{1,9})", path)
        if m:
            return {"DELETE": lambda: (200, pages.remove_site(int(m.group(1))))}
        m = re.fullmatch(r"/v1/sites/(\d{1,9})/log", path)
        if m:
            return {"GET": lambda: (200, pages.site_log(int(m.group(1))))}
        return None

    def _handle(self):
        if not self._authorized():
            self.close_connection = True
            return self._send(401, {"error": "A bearer token is required."}, {"WWW-Authenticate": "Bearer"})
        routes = self._route()
        if routes is None:
            return self._send(404, {"error": "Not found."})
        action = routes.get(self.command)
        if action is None:
            return self._send(405, {"error": "Method not allowed."}, {"Allow": ", ".join(routes)})
        try:
            status, payload = action()
        except Refused as e:
            return self._send(e.status, {"error": e.message})
        except Exception as e:  # a bug: say so, leak nothing
            print(f"internal error: {type(e).__name__}: {e}", file=sys.stderr)
            return self._send(500, {"error": "The provider failed."})
        self._send(status, payload)

    do_GET = do_POST = do_DELETE = do_PUT = do_PATCH = do_HEAD = do_OPTIONS = _handle


class Provider(http.server.ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, cfg, token):
        if not isinstance(token, str) or len(token) < 32:
            raise ValueError("the token must be at least 32 characters")
        self.token, self.pages = token, Pages(cfg)
        super().__init__(("127.0.0.1", cfg.listen_port), Handler)  # loopback only: not configurable

    @property
    def url(self):
        return f"http://127.0.0.1:{self.server_address[1]}"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["serve"])
    ap.add_argument("--config", required=True)
    a = ap.parse_args()
    token = os.environ.get("PAGES_PROVIDER_TOKEN", "")
    try:
        server = Provider(Config.load(a.config), token)
    except (ValueError, OSError) as e:
        print(f"provider: {e}", file=sys.stderr)
        return 2
    print(f"pages provider listening on {server.url}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
