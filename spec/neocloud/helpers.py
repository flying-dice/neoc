"""Black-box helpers for the NeoCloud part of the suite: start nodes, talk to their public surface, build packages,
and fake a release host. Nothing here reads NeoCloud's code; it speaks HTTP, JSON-RPC and the command line."""
from __future__ import annotations

import io
import json
import os
import re
import shutil
import socket
import subprocess
import tarfile
import threading
import time
import zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any, Callable, Dict, Iterable, List, Optional

import requests

from harness import native, target

REPO = Path(__file__).resolve().parents[2]
CRATE = REPO / "crates" / "neocloud"
DEV_TOKEN = "dev-token"


def node_host() -> str:
    """How a node reaches a server the tests run on this machine: loopback, or (docker target) the host from a container."""
    return "host.docker.internal" if target.is_docker() else "127.0.0.1"


def bind_host() -> str:
    """Where the tests' own servers listen: loopback, or every interface so that containers can reach them."""
    return "0.0.0.0" if target.is_docker() else "127.0.0.1"


def free_port() -> int:
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def until(probe: Callable[[], Any], timeout: float = 15.0, every: float = 0.2) -> Any:
    """Poll `probe` until it returns something truthy (returned), or `timeout` passes (None)."""
    end = time.time() + timeout
    while time.time() < end:
        try:
            value = probe()
        except Exception:
            value = None
        if value:
            return value
        time.sleep(every)
    return None


def build_neocloud() -> Path:
    given = os.environ.get("NEOCLOUD_BIN")
    if given:
        path = Path(given).resolve()
        if not path.exists():
            raise RuntimeError("NEOCLOUD_BIN=%s does not exist" % given)
        return path
    env = dict(os.environ, NEOCLOUD_SKIP_CONSOLE_BUILD="1")
    subprocess.run(["cargo", "build", "-p", "neocloud"], cwd=str(REPO), check=True, env=env)
    meta = subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=str(REPO), check=True,
                          stdout=subprocess.PIPE, universal_newlines=True)
    return Path(json.loads(meta.stdout)["target_directory"]) / "debug" / "neocloud"


def clean_env(extra: Optional[Dict[str, str]] = None) -> Dict[str, str]:
    """The parent environment without anything NEOCLOUD_* or Lua-path related: tests set what they mean."""
    env = {k: v for k, v in os.environ.items()
           if not k.startswith("NEOCLOUD_") and k not in ("LUA_PATH", "LUA_CPATH", "GITHUB_TOKEN")}
    env.update(extra or {})
    return env


class Resp:
    """requests.Response plus the parsed body."""

    def __init__(self, r: requests.Response) -> None:
        self.r = r
        self.status = r.status_code
        self.headers = r.headers
        self.text = r.text
        self.data = r.text
        if "json" in r.headers.get("content-type", "") or r.text[:1] in "{[" and r.headers.get("content-type", "") == "":
            try:
                self.data = r.json()
            except ValueError:
                pass

    def __repr__(self) -> str:
        return "Resp(%s %r)" % (self.status, self.text[:400])

    @property
    def error(self) -> str:
        return str(self.data.get("error", "")) if isinstance(self.data, dict) else ""


class McpError(Exception):
    pass


class LocalDatabase(str):
    """A node's embedded database URL, with the cluster key of the node that owns it (a node joining it needs both)."""
    cluster_key: Optional[str] = None


class Node:
    """One running `neocloud serve` on a free loopback port, in a scratch data dir.

    With `--target docker` constructing a Node makes a `DockerNode` instead (spec/neocloud/dockernode.py): the same
    interface, a container of a Compose stack behind it."""

    def __new__(cls, *args: Any, **kwargs: Any) -> "Node":
        if cls is Node and target.is_docker():
            from neocloud.dockernode import DockerNode
            return object.__new__(DockerNode)
        return object.__new__(cls)

    def dispose(self) -> None:
        """Finished with this node for good: stop it (docker target: and remove its container, and its stack when it is the last)."""
        self.stop()

    def __init__(self, binary: Path, root: Path, name: str, args: Optional[List[str]] = None,
                 env: Optional[Dict[str, str]] = None, token: Optional[str] = None, database_url: Optional[str] = None,
                 data_dir: Optional[Path] = None, name_flag: bool = True, listen_host: str = "127.0.0.1",
                 native_modules: Optional[Path] = None) -> None:
        self.listen_host = listen_host
        self.binary, self.root, self.name = binary, root, name
        self.name_flag = name_flag
        self.extra_args = list(args or [])
        self.extra_env = dict(env or {})
        self._set_native_module_path(native_modules)
        self.api_token = token  # what the node requires, or None for an open API
        self.database_url = database_url
        self.port = free_port()
        self.data_dir = data_dir or (root / ("data-" + name))
        self.proc: Optional[subprocess.Popen] = None
        self.log = ""
        self._reader: Optional[threading.Thread] = None
        self.http = requests.Session()
        self.http.trust_env = False
        self._counter = 0

    def _set_native_module_path(self, directory: Optional[Path]) -> None:
        """The synthetic native fixtures as seen by Lua inside this node."""
        self.native_module_path = directory
        if directory is not None:
            self.extra_env["LUA_CPATH"] = str(directory / ("?." + native.ext()))

    # -- process --------------------------------------------------------------------------------------------
    @property
    def url(self) -> str:
        return "http://127.0.0.1:%d" % self.port

    @property
    def token(self) -> Optional[str]:
        return self.api_token

    def start(self, timeout: float = 120.0) -> "Node":
        cmd = [str(self.binary), "serve", "--listen", "%s:%d" % (self.listen_host, self.port), "--data-dir", str(self.data_dir)]
        if self.name_flag:
            cmd += ["--node", self.name]
        if self.database_url:
            cmd += ["--database-url", self.database_url]
            key = getattr(self.database_url, "cluster_key", None)
            if key and "--cluster-key" not in self.extra_args:
                cmd += ["--cluster-key", key]
        cmd += self.extra_args
        env = clean_env(self.extra_env)
        if self.api_token:
            env["NEOCLOUD_API_TOKEN"] = self.api_token
        self.proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, env=env,
                                     universal_newlines=True, bufsize=1)
        self._reader = threading.Thread(target=self._pump, daemon=True)
        self._reader.start()
        def up() -> bool:
            if self.proc is not None and self.proc.poll() is not None:
                raise RuntimeError("node %s exited with %s:\n%s" % (self.name, self.proc.returncode, self.log[-3000:]))
            return self.healthz().status == 200

        end = time.time() + timeout
        ok = False
        while time.time() < end:
            if self.proc.poll() is not None:
                time.sleep(0.3)  # let the reader drain stderr
                self.proc = None
                raise RuntimeError("node %s exited early:\n%s" % (self.name, self.log[-3000:]))
            try:
                ok = self.healthz().status == 200
            except Exception:
                ok = False
            if ok:
                break
            time.sleep(0.3)
        if not ok:
            self.stop()
            raise RuntimeError("node %s did not become healthy:\n%s" % (self.name, self.log[-3000:]))
        return self

    def _pump(self) -> None:
        proc = self.proc
        assert proc is not None and proc.stderr is not None
        for line in proc.stderr:
            self.log += line

    def stop(self) -> None:
        proc = self.proc
        if proc is None:
            return
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(30)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(10)
        self.proc = None

    def kill(self) -> None:
        if self.proc is not None and self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait(10)
        self.proc = None

    def restart(self) -> "Node":
        self.stop()
        return self.start()

    # -- http -----------------------------------------------------------------------------------------------
    def headers(self, token: Any = "default") -> Dict[str, str]:
        t = self.api_token if token == "default" else token
        return {"authorization": "Bearer %s" % t} if t else {}

    def request(self, method: str, path: str, json_body: Any = None, data: Any = None, headers: Optional[Dict[str, str]] = None,
                token: Any = "default", timeout: float = 60.0, params: Optional[Dict[str, str]] = None, base: Optional[str] = None) -> Resp:
        h = self.headers(token)
        h.update(headers or {})
        kwargs: Dict[str, Any] = {}
        if json_body is not None:
            kwargs["json"] = json_body
        if data is not None:
            kwargs["data"] = data
        return Resp(self.http.request(method, (base or self.url) + path, headers=h, timeout=timeout, params=params,
                                      allow_redirects=False, **kwargs))

    def get(self, path: str, **kw: Any) -> Resp:
        return self.request("GET", path, **kw)

    def post(self, path: str, json_body: Any = None, **kw: Any) -> Resp:
        return self.request("POST", path, json_body=json_body, **kw)

    def put(self, path: str, json_body: Any = None, **kw: Any) -> Resp:
        return self.request("PUT", path, json_body=json_body, **kw)

    def delete(self, path: str, **kw: Any) -> Resp:
        return self.request("DELETE", path, **kw)

    def healthz(self) -> Resp:
        return self.get("/api/healthz", token=None, timeout=3)

    def app(self, app: str, path: str = "/", method: str = "GET", **kw: Any) -> Resp:
        """A request to an app by its path route (no control token: apps are outside the API's guard)."""
        return self.request(method, "/apps/%s%s" % (app, path), token=None, **kw)

    # -- control API shortcuts ------------------------------------------------------------------------------
    def deploy(self, app: str, files: Optional[Dict[str, str]] = None, apis: Optional[List[str]] = None,
               grant: bool = True, **extra: Any) -> Resp:
        body: Dict[str, Any] = {"files": files if files is not None else {"main.luau": HELLO_OK}}
        body["apis"] = apis if apis is not None else ["neocloud:http"]
        if grant:
            body["grant_declared"] = True
        body.update(extra)
        return self.post("/api/apps/%s/deployments" % app, body)

    def deploy_package(self, app: str, blob: bytes, ctype: str, query: str = "?grant_declared=true") -> Resp:
        return self.post("/api/apps/%s/deployments%s" % (app, query), data=blob, headers={"content-type": ctype})

    def grants(self, app: str) -> Dict[str, Any]:
        return self.get("/api/apps/%s/grants" % app).data

    def history(self, app: str) -> List[Dict[str, Any]]:
        return self.get("/api/apps/%s/grants-history" % app).data.get("history", [])

    def logs(self, app: str, **params: str) -> List[Dict[str, Any]]:
        r = self.get("/api/apps/%s/logs" % app, params=params or {"limit": "200"})
        return r.data.get("lines", []) if isinstance(r.data, dict) else []

    def log_text(self, app: str, **params: str) -> str:
        return "\n".join(l.get("message", "") for l in self.logs(app, **params))

    def wait_log(self, app: str, pattern: str, timeout: float = 10.0, **params: str) -> Optional[str]:
        rx = re.compile(pattern)
        return until(lambda: next((l["message"] for l in self.logs(app, **dict({"limit": "200"}, **params)) if rx.search(l.get("message", ""))), None), timeout)

    def wait_app(self, app: str, predicate: Callable[[Resp], bool], path: str = "/", timeout: float = 15.0) -> Optional[Resp]:
        return until(lambda: (lambda r: r if predicate(r) else None)(self.app(app, path)), timeout, 0.25)

    def unique(self, prefix: str = "app") -> str:
        self._counter += 1
        return "%s-%s%d" % (prefix, os.urandom(3).hex(), self._counter)

    # -- MCP ------------------------------------------------------------------------------------------------
    def rpc(self, method: str, params: Optional[Dict[str, Any]] = None, token: Any = "default") -> Resp:
        body: Dict[str, Any] = {"jsonrpc": "2.0", "id": 1, "method": method}
        if params is not None:
            body["params"] = params
        return self.post("/mcp", body, token=token)

    def mcp_raw(self, tool: str, token: Any = "default", **args: Any) -> Dict[str, Any]:
        r = self.rpc("tools/call", {"name": tool, "arguments": args}, token=token)
        return r.data

    def mcp(self, tool: str, **args: Any) -> Any:
        """Call an MCP tool; the parsed JSON of its text, or McpError with the tool's error text."""
        data = self.mcp_raw(tool, **args)
        if "error" in data:
            raise McpError(str(data["error"]))
        result = data["result"]
        text = result["content"][0]["text"]
        if result.get("isError"):
            raise McpError(text)
        try:
            return json.loads(text)
        except ValueError:
            return text

    # -- command line ---------------------------------------------------------------------------------------
    def cli(self, *args: str, cwd: Optional[Path] = None, input: Optional[str] = None, token: Any = "default",
            timeout: float = 120.0) -> subprocess.CompletedProcess:
        t = self.api_token if token == "default" else token
        cmd = [str(self.binary)] + list(args) + ["--url", self.url]
        if t:
            cmd += ["--token", t]
        return subprocess.run(cmd, cwd=str(cwd) if cwd else None, input=input, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              universal_newlines=True, env=clean_env(), timeout=timeout)

    def database(self) -> str:
        """The node's own database URL, for starting a second node on the same store (embedded Postgres)."""
        password = (self.data_dir / "postgres.password").read_text().strip()
        pid = (self.data_dir / "postgres" / "postmaster.pid").read_text().split("\n")
        url = LocalDatabase("postgres://postgres:%s@127.0.0.1:%s/neocloud" % (password, pid[3].strip()))
        # a single node seals its secrets under a key it made itself; a node joining its database must be given it
        key = self.data_dir / "cluster.key"
        url.cluster_key = key.read_text().strip() if key.is_file() else None
        return url


# -- app code ---------------------------------------------------------------------------------------------------

HELLO_OK = 'require("neocloud:http").on_request(function() return "ok" end)\n'
HTTP = ["neocloud:http"]


def echo_app(text: str = "ok") -> str:
    return 'require("neocloud:http").on_request(function() return %s end)\n' % json.dumps(text)


def json_app(expr: str, extra: str = "") -> str:
    """An app answering every request with the Luau table expression `expr`."""
    return 'local http = require("neocloud:http")\n%s\nhttp.on_request(function(req) return %s end)\n' % (extra, expr)


def routed(routes: str, header: str = "") -> str:
    """An app whose handler is `function(req)`: `routes` runs as a function body (so it may end in `return`), and when
    it returns nothing the answer is a 404."""
    return ('local http = require("neocloud:http")\n%s\nhttp.on_request(function(req)\n'
            '  local answer = (function()\n%s\n  end)()\n  if answer ~= nil then return answer end\n'
            '  return http.response(404, "not found")\nend)\n') % (header, routes)


# -- packages -----------------------------------------------------------------------------------------------------

def write_tree(root: Path, files: Dict[str, str]) -> Path:
    root.mkdir(parents=True, exist_ok=True)
    for rel, text in files.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")
    return root


def make_targz(files: Dict[str, Any], nested: Optional[str] = None) -> bytes:
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tar:
        for rel, content in files.items():
            raw = content if isinstance(content, bytes) else content.encode("utf-8")
            info = tarfile.TarInfo((nested + "/" if nested else "") + rel)
            info.size = len(raw)
            info.mtime = 1_700_000_000
            tar.addfile(info, io.BytesIO(raw))
    return buf.getvalue()


def make_zip(files: Dict[str, Any]) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for rel, content in files.items():
            z.writestr(rel, content)
    return buf.getvalue()


def make_bundle(code: str, header: Optional[Dict[str, Any]] = None) -> bytes:
    return ("--[[neoc-bundle 1\n%s\n]]\n%s" % (json.dumps(header or {}), code)).encode("utf-8")


def manifest(**fields: Any) -> str:
    return json.dumps(fields)


# -- a fake release host ----------------------------------------------------------------------------------------

class FakeHosts:
    """A GitHub-shaped (/api/v3, private repo acme/apps) and a GitLab-shaped (/api/v4, project team/apps) release host
    plus a storage origin they redirect to, on loopback ports, served from threads."""

    GH_TOKEN = "gh-token"
    GL_TOKEN = "gl-token"

    def __init__(self) -> None:
        self.archives: Dict[str, bytes] = {}
        self.releases: List[Dict[str, Any]] = []  # newest first: {tag, prerelease, published, assets:[{name,key}]}
        self.clock = 1_793_000_000
        self.downloads = 0
        self.listings = 0
        self.unchanged = 0
        self.leaks: List[str] = []
        self.requests_seen: List[str] = []
        self.public = False  # True: the GitHub-shaped repository can be read without a token
        self._made = 0
        self._servers: List[ThreadingHTTPServer] = []
        self.storage = self._serve(self._storage)
        self.github = self._serve(self._github)
        self.gitlab = self._serve(self._gitlab)

    def _serve(self, handler: Callable) -> ThreadingHTTPServer:
        outer = self

        class H(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *a: Any) -> None:
                pass

            def do_GET(self) -> None:
                status, headers, body = handler(self)
                self.send_response(status)
                for k, v in headers.items():
                    self.send_header(k, v)
                self.send_header("content-length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        srv = ThreadingHTTPServer((bind_host(), 0), H)
        srv.daemon_threads = True
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self._servers.append(srv)
        return srv

    @staticmethod
    def origin(srv: ThreadingHTTPServer) -> str:
        return "http://%s:%d" % (node_host(), srv.server_address[1])

    @property
    def gh_origin(self) -> str:
        return self.origin(self.github)

    @property
    def gl_origin(self) -> str:
        return self.origin(self.gitlab)

    def close(self) -> None:
        for s in self._servers:
            s.shutdown()
            s.server_close()

    # -- content ---------------------------------------------------------------------------------------------
    def add_archive(self, blob: bytes) -> str:
        self._made += 1
        key = "a%d" % self._made
        self.archives[key] = blob
        return key

    def publish(self, tag: str, assets: Dict[str, bytes], prerelease: bool = False, upcoming: bool = False) -> None:
        self.clock += 3600
        self.releases.insert(0, {
            "tag": tag, "prerelease": prerelease, "upcoming": upcoming,
            "published": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(self.clock)),
            "assets": [{"name": n, "key": self.add_archive(b) if b else ""} for n, b in assets.items()],
        })

    def etag(self) -> str:
        return '"%d-%s"' % (len(self.releases), self.releases[0]["tag"] if self.releases else "")

    # -- handlers ----------------------------------------------------------------------------------------------
    def _storage(self, h: BaseHTTPRequestHandler):
        if h.headers.get("authorization") or h.headers.get("private-token"):
            self.leaks.append(h.path)
        key = h.path.lstrip("/")
        if key in self.archives:
            return 200, {"content-type": "application/octet-stream"}, self.archives[key]
        return 404, {}, b"missing"

    def _json(self, status: int, obj: Any, headers: Optional[Dict[str, str]] = None):
        return status, dict({"content-type": "application/json"}, **(headers or {})), json.dumps(obj).encode()

    def _github(self, h: BaseHTTPRequestHandler):
        self.requests_seen.append(h.path)
        authed = h.headers.get("authorization") == "Bearer " + self.GH_TOKEN or self.public
        path = h.path.split("?")[0]
        origin = self.origin(self.github)
        if path == "/api/v3/rate_limit":
            return self._json(200, {"resources": {"core": {"remaining": 60}}})
        if path == "/api/v3/user":
            return self._json(200, {"login": "octo"}) if authed else self._json(401, {"message": "Bad credentials"})
        if path == "/api/v3/repos/acme/apps/releases":
            if not authed:
                return self._json(404, {"message": "Not Found"})
            self.listings += 1
            inm = h.headers.get("if-none-match")
            if inm and inm == self.etag():
                self.unchanged += 1
                return 304, {}, b""
            body = [{"tag_name": r["tag"], "name": "Release " + r["tag"], "draft": False, "prerelease": r["prerelease"],
                     "published_at": r["published"], "html_url": "https://ghe.example/acme/apps/releases/tag/" + r["tag"],
                     "assets": [{"name": a["name"], "url": "%s/api/v3/repos/acme/apps/releases/assets/%d-%d-%s" % (origin, i, j, a["key"]),
                                 "size": 1} for j, a in enumerate(r["assets"])]} for i, r in enumerate(self.releases)]
            draft = {"tag_name": "v9-draft", "draft": True, "assets": []}
            return self._json(200, [draft] + body, {"etag": self.etag()})
        m = re.match(r"^/api/v3/repos/acme/apps/releases/assets/\d+-\d+-(.+)$", path)
        if m:
            if not authed or h.headers.get("accept") != "application/octet-stream":
                return self._json(404, {"message": "Not Found"})
            self.downloads += 1
            return 302, {"location": "%s/%s" % (self.origin(self.storage), m.group(1))}, b""
        return self._json(404, {"message": "Not Found"})

    def _gitlab(self, h: BaseHTTPRequestHandler):
        authed = h.headers.get("private-token") == self.GL_TOKEN
        path = h.path.split("?")[0]
        origin = self.origin(self.gitlab)
        if path == "/api/v4/user":
            return self._json(200, {"username": "root"}) if authed else self._json(401, {"message": "401 Unauthorized"})
        if path == "/api/v4/projects/team%2Fapps/releases":
            if not authed:
                return self._json(404, {"message": "404 Project Not Found"})
            out = []
            for r in self.releases:
                links = [{"name": a["name"], "url": "%s/api/v4/projects/7/packages/generic/apps/%s/%s" % (origin, r["tag"], a["key"])}
                         for a in r["assets"] if a["key"]]
                if r["assets"] and r["assets"][0]["key"]:
                    links.append({"name": "mirror.tar.gz", "url": "%s/%s" % (self.origin(self.storage), r["assets"][0]["key"])})
                out.append({"tag_name": r["tag"], "name": r["tag"], "released_at": r["published"], "upcoming_release": bool(r.get("upcoming")),
                            "_links": {"self": "https://gitlab.example/team/apps/-/releases/" + r["tag"]},
                            "assets": {"sources": [], "links": links}})
            return self._json(200, out)
        m = re.match(r"^/api/v4/projects/7/packages/generic/apps/[^/]+/(.+)$", path)
        if m and authed and m.group(1) in self.archives:
            self.downloads += 1
            return 200, {"content-type": "application/octet-stream"}, self.archives[m.group(1)]
        return self._json(404, {"message": "404 Not Found"})


def same(a: Iterable[str], b: Iterable[str]) -> bool:
    return sorted(a or []) == sorted(b or [])


def app_archive(version: str, apis: Optional[List[str]] = None, kind: str = "tar.gz", nested: Optional[str] = None,
                broken: bool = False, extra: Optional[Dict[str, Any]] = None, body: Optional[str] = None) -> bytes:
    """A release archive of a tiny app that answers `version`; `broken` leaves out the entry module."""
    files: Dict[str, Any] = {"neocloud.json": manifest(name="App", version=version.lstrip("v"), description="v" + version,
                                                       apis=HTTP_ONLY if apis is None else apis)}
    if not broken:
        files["main.luau"] = body or echo_text(version)
    files.update(extra or {})
    if kind == "zip":
        return make_zip(files)
    if kind == "bundle":
        return make_bundle(body or echo_text(version), {"name": "App", "version": version.lstrip("v"), "apis": HTTP_ONLY if apis is None else apis})
    return make_targz(files, nested=nested)


HTTP_ONLY = ["neocloud:http"]


def echo_text(text: str) -> str:
    return 'require("neocloud:http").on_request(function() return %s end)\n' % json.dumps(text)


def view(node: "Node", app: str) -> Dict[str, Any]:
    return node.get("/api/apps/%s/source" % app).data


def release_of(v: Dict[str, Any], tag: str) -> Optional[Dict[str, Any]]:
    return next((r for r in v.get("releases", []) if r["tag"] == tag), None)


def psql(node: "Node", sql: str) -> Optional[str]:
    """Run a query straight against a node's Postgres with the server's own psql; None when unavailable."""
    if target.is_docker():
        return node.stack.psql(sql)
    import glob
    candidates = sorted(glob.glob(os.path.expanduser("~/.neocloud/postgres-server/*/bin/psql")))
    if not candidates:
        return None
    password = (node.data_dir / "postgres.password").read_text().strip()
    port = (node.data_dir / "postgres" / "postmaster.pid").read_text().split("\n")[3].strip()
    out = subprocess.run([candidates[-1], "-h", "127.0.0.1", "-p", port, "-U", "postgres", "-d", "neocloud", "-tAc", sql],
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True, env=dict(os.environ, PGPASSWORD=password))
    return out.stdout.strip() if out.returncode == 0 else None
