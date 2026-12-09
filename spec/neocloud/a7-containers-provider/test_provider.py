#!/usr/bin/env python3
"""Unit tests of provider.py that need no Docker daemon: `python3 -I test_provider.py`.

They cover what the acceptance run (check.py) cannot show cheaply: the null-labels regression, the endpoint rules and the
environment the Docker client is given. A stand-in `docker` program records what it was run with; nothing here contacts a
daemon, a remote host or any real container. Everything is created under one unique temporary folder.
"""
import http.client, io, json, os, shutil, socket, stat, sys, tempfile, threading, unittest
from http.server import ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import provider  # noqa: E402

SCOPE_LABEL, SCOPE = "neoc.containers.scope", "unit-scope"
ID = "a" * 64


def raw_container(labels, ident=ID, name="/unit"):
    return {"Id": ident, "Name": name, "Image": "sha256:" + "b" * 64, "Created": "2026-12-08T00:00:00Z",
            "Config": {"Image": "alpine", "Labels": labels}, "State": {"Status": "running", "Running": True},
            "HostConfig": {"NetworkMode": "none", "RestartPolicy": {"Name": ""}, "CapDrop": ["ALL"]},
            "Mounts": [], "NetworkSettings": {"Ports": {}}}


class FakeDocker:
    """Answers like Docker's `inspect` for whatever it was given, and never fails."""

    def __init__(self, containers):
        self.containers = containers

    def inspect(self, ids):
        return [c for c in self.containers if any(c["Id"].startswith(i) for i in ids)]

    def list_ids(self, label, value):
        return [c["Id"] for c in self.containers if ((c.get("Config") or {}).get("Labels") or {}).get(label) == value]

    def version(self):
        return "0"

    def endpoint(self):
        return "unix:///fake"


def make_provider(containers):
    cfg = {"owner": "unit", "scope_label": SCOPE_LABEL, "scope": SCOPE}
    return provider.Provider(cfg, "t" * 32, FakeDocker(containers))


class NullLabels(unittest.TestCase):
    """Docker reports `Config.Labels: null` for a container that has no labels at all."""

    def test_null_labels_are_no_labels(self):
        p = make_provider([])
        for config in ({"Labels": None}, {}, None):
            raw = raw_container(None)
            raw["Config"] = config
            self.assertFalse(p.in_scope(raw), config)

    def test_scoped_label_is_in_scope_and_others_are_not(self):
        p = make_provider([])
        self.assertTrue(p.in_scope(raw_container({SCOPE_LABEL: SCOPE})))
        self.assertFalse(p.in_scope(raw_container({SCOPE_LABEL: SCOPE + "-other"})))
        self.assertFalse(p.in_scope(raw_container({"x": "y"})))
        self.assertFalse(p.in_scope(raw_container({})))

    def test_inspect_of_an_unlabeled_container_is_the_answer_for_a_missing_id(self):
        unlabeled = raw_container(None, ident="c" * 64)
        scoped = raw_container({SCOPE_LABEL: SCOPE}, ident="d" * 64)
        p = make_provider([unlabeled, scoped])
        missing = p.container("0" * 64)
        self.assertEqual(missing[0], 404)
        for ident in (unlabeled["Id"], unlabeled["Id"][:12]):
            self.assertEqual(p.container(ident), missing)  # no AttributeError, no hint the container exists
        status, doc = p.container(scoped["Id"])
        self.assertEqual((status, doc["container"]["id"]), (200, scoped["Id"]))

    def test_list_and_view_survive_null_labels(self):
        scoped = raw_container({SCOPE_LABEL: SCOPE, "other": "hidden"}, ident="d" * 64)
        p = make_provider([raw_container(None, ident="c" * 64), scoped])
        status, doc = p.containers()
        self.assertEqual(status, 200)
        self.assertEqual([c["id"] for c in doc["containers"]], [scoped["Id"]])
        self.assertEqual(doc["containers"][0]["labels"], {SCOPE_LABEL: SCOPE})  # only neoc.containers.* labels are ever shown
        self.assertEqual(p.view(raw_container(None), True)["labels"], {})


class OverHttp(unittest.TestCase):
    """The same through the real request handler on a loopback port (a stand-in Docker; no daemon, nothing remote)."""

    def test_inspect_of_unlabeled_and_missing_are_the_same_404_and_the_server_stays_up(self):
        unlabeled = raw_container(None, ident="c" * 64)
        scoped = raw_container({SCOPE_LABEL: SCOPE}, ident="d" * 64)
        p = make_provider([unlabeled, scoped])
        server = ThreadingHTTPServer(("127.0.0.1", 0), provider.make_handler(p))
        server.daemon_threads = True
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)

        def get(path):
            conn = http.client.HTTPConnection("127.0.0.1", server.server_address[1], timeout=10)
            conn.request("GET", path, headers={"Authorization": "Bearer " + "t" * 32})
            r = conn.getresponse()
            out = r.status, json.loads(r.read())
            conn.close()
            return out

        missing = get("/v1/containers/" + "0" * 64)
        self.assertEqual(missing[0], 404)
        self.assertEqual(get("/v1/containers/" + "c" * 64), missing)
        self.assertEqual(get("/v1/containers/" + "c" * 12), missing)
        self.assertEqual(get("/v1/containers/" + "d" * 64)[0], 200)
        self.assertEqual([c["id"] for c in get("/v1/containers")[1]["containers"]], ["d" * 64])


class EarlyAnswersClose(unittest.TestCase):
    """401 and 413 are sent before the request body is read, so they must end the connection (HTTP/1.1 keep-alive would otherwise
    read the unread body as the next request). Each is asserted on the response's own Connection header and on the socket."""

    TOKEN = "t" * 32
    CRLF = chr(13) + chr(10)

    def setUp(self):
        server = ThreadingHTTPServer(("127.0.0.1", 0), provider.make_handler(make_provider([])))
        server.daemon_threads = True
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        self.port = server.server_address[1]

    def exchange(self, method, path, headers, body=b""):
        """The raw response and whether the server closed the connection after it (EOF), without waiting on a kept-alive one."""
        crlf = self.CRLF
        lines = [f"{method} {path} HTTP/1.1", "Host: 127.0.0.1", *(f"{k}: {v}" for k, v in headers.items()), "", ""]
        with socket.create_connection(("127.0.0.1", self.port), timeout=5) as s:
            s.sendall(crlf.join(lines).encode("latin-1") + body)
            data, complete_at = b"", None
            while True:
                try:
                    chunk = s.recv(65536)
                except socket.timeout:
                    return data, False
                if not chunk:
                    return data, True
                data += chunk
                if complete_at is None and (crlf * 2).encode() in data:
                    head, _, _ = data.partition((crlf * 2).encode())
                    length = [x for x in head.decode().split(crlf) if x.lower().startswith("content-length:")][0]
                    complete_at = len(head) + 4 + int(length.split(":")[1])
                if complete_at is not None and len(data) >= complete_at and b"connection: close" not in data.lower():
                    return data, False  # the whole answer arrived and the server is holding the connection open

    def check(self, data, closed, status, close):
        self.assertIn(f" {status} ", data.split(self.CRLF.encode(), 1)[0].decode())
        self.assertEqual(b"connection: close" in data.lower(), close, data)
        self.assertEqual(closed, close, data)

    def test_401_closes_with_and_without_a_body(self):
        for headers, body in (({}, b""), ({"Authorization": "Bearer wrong"}, b""),
                              ({"Authorization": "Bearer wrong", "Content-Length": "5"}, b"12345")):
            self.check(*self.exchange("GET", "/v1/containers", headers, body), 401, True)
        self.check(*self.exchange("POST", "/v1/containers", {"Content-Length": "5"}, b"12345"), 401, True)

    def test_413_closes_for_a_body_a_bad_length_and_a_transfer_encoding(self):
        auth = {"Authorization": "Bearer " + self.TOKEN}
        chunked = b"0" + self.CRLF.encode() * 2
        for headers, body in (({"Content-Length": "5"}, b"12345"), ({"Content-Length": "abc"}, b""), ({"Content-Length": "-1"}, b""),
                              ({"Content-Length": "1.5"}, b""), ({"Content-Length": chr(178)}, b""), ({"Transfer-Encoding": "chunked"}, chunked)):
            for method in ("GET", "POST"):
                self.check(*self.exchange(method, "/v1/containers", {**auth, **headers}, body), 413, True)

    def test_a_missing_or_zero_length_is_unchanged_and_keeps_the_connection(self):
        auth = {"Authorization": "Bearer " + self.TOKEN}
        self.check(*self.exchange("POST", "/v1/containers", auth), 405, False)  # no Content-Length: a bodyless POST, read-only 405
        self.check(*self.exchange("POST", "/v1/containers", {**auth, "Content-Length": "0"}), 405, False)
        self.check(*self.exchange("GET", "/v1/nope", auth), 404, False)
        self.check(*self.exchange("GET", "/v1/health", {**auth, "Content-Length": " "}), 200, False)  # an empty length is a missing one

    def test_reply_sets_close_only_when_asked(self):
        class Probe(provider.make_handler(make_provider([]))):
            def __init__(self):  # no socket: only reply() is exercised, into a buffer
                self.wfile, self.request_version, self.requestline, self.command = io.BytesIO(), "HTTP/1.1", "GET / HTTP/1.1", "GET"
                self.close_connection = False
                self.client_address = ("127.0.0.1", 0)

        seen = []
        for close in (True, False):
            probe = Probe()
            probe.reply(401 if close else 200, {}, close=close)
            seen.append((close, probe.close_connection, b"connection: close" in probe.wfile.getvalue().lower()))
        self.assertEqual(seen, [(True, True, True), (False, False, False)])


class Endpoint(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="neoc-alpha-a7c-unit-")
        self.addCleanup(shutil.rmtree, self.dir, True)

    def unix_socket(self, name="d.sock"):
        path = os.path.join(self.dir, name)
        s = socket.socket(socket.AF_UNIX)
        s.bind(path)
        self.addCleanup(s.close)
        return path

    def test_a_local_socket_owned_by_this_user_is_accepted(self):
        path = self.unix_socket()
        self.assertEqual(provider.verified_socket(path), os.path.realpath(path))

    def test_remote_and_scheme_endpoints_are_refused(self):
        for endpoint in ("tcp://192.0.2.1:2375", "tcp://127.0.0.1:2375", "ssh://user@host", "npipe:////./pipe/docker_engine",
                         "unix:///var/run/docker.sock", "http://127.0.0.1:2375", "/x://y", "relative.sock", "", "../d.sock",
                         "/tmp/a,b.sock", "/tmp/a\nb.sock", "/tmp/a\0b.sock", None, 2375, ["/var/run/docker.sock"]):
            with self.assertRaises(ValueError, msg=repr(endpoint)):
                provider.verified_socket(endpoint)

    def test_missing_regular_file_and_directory_are_refused(self):
        regular = os.path.join(self.dir, "regular")
        open(regular, "w").close()
        for path in (os.path.join(self.dir, "missing.sock"), regular, self.dir):
            with self.assertRaises(ValueError, msg=path):
                provider.verified_socket(path)

    def test_a_symlink_is_resolved_and_judged_by_its_target(self):
        target, link = self.unix_socket(), os.path.join(self.dir, "link.sock")
        os.symlink(target, link)
        self.assertEqual(provider.verified_socket(link), os.path.realpath(target))
        os.symlink(self.dir, os.path.join(self.dir, "dirlink"))
        with self.assertRaises(ValueError):
            provider.verified_socket(os.path.join(self.dir, "dirlink"))

    def test_the_default_is_the_conventional_local_socket(self):
        self.assertEqual(provider.DEFAULT_SOCKET, "/var/run/docker.sock")

    def test_config_refuses_a_remote_endpoint_and_unknown_keys_before_anything_runs(self):
        path = self.unix_socket()
        base = {"owner": "u", "scope_label": SCOPE_LABEL, "scope": "s", "port": 18999}

        def load(extra):
            cfg = os.path.join(self.dir, "c.json")
            with open(cfg, "w") as f:
                json.dump({**base, **extra}, f)
            return provider.load_config(cfg)

        ok = load({"socket": path})
        self.assertEqual(ok["socket"], os.path.realpath(path))
        for extra in ({"socket": "tcp://192.0.2.1:2375"}, {"socket": "ssh://h"}, {"socket": os.path.join(self.dir, "nope.sock")},
                      {"socket": path, "host": "tcp://h:1"}, {"socket": path, "docker": "/bin/sh"}, {"socket": path, "docker": "no-such-docker-xyz"}):
            with self.assertRaises(SystemExit, msg=repr(extra)):
                load(extra)


class ClientEnvironment(unittest.TestCase):
    """The Docker client is given an explicit --host and an environment of its own, whatever this process inherited."""

    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="neoc-alpha-a7c-unit-")
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.record = os.path.join(self.dir, "record.json")
        self.fake = os.path.join(self.dir, "docker")
        with open(self.fake, "w") as f:
            f.write(f"#!{sys.executable}\nimport json, os, sys\n"
                    f"json.dump({{'argv': sys.argv[1:], 'env': dict(os.environ)}}, open({self.record!r}, 'w'))\n"
                    "print('29.0.0')\n")
        os.chmod(self.fake, stat.S_IRWXU)
        sock = os.path.join(self.dir, "d.sock")
        s = socket.socket(socket.AF_UNIX)
        s.bind(sock)
        self.addCleanup(s.close)
        self.sock = os.path.realpath(sock)

    def run_client(self, ambient):
        old = {k: os.environ.get(k) for k in ambient}
        os.environ.update(ambient)
        try:
            docker = provider.Docker(self.fake, self.sock)
            self.addCleanup(shutil.rmtree, docker.config, True)
            self.assertEqual(docker.version(), "29.0.0")
        finally:
            for k, v in old.items():
                if v is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = v
        with open(self.record) as f:
            return docker, json.load(f)

    def test_every_call_names_the_verified_socket_and_an_empty_config(self):
        docker, seen = self.run_client({})
        self.assertEqual(seen["argv"][:4], ["--host", f"unix://{self.sock}", "--config", docker.config])
        self.assertEqual(os.listdir(docker.config), [])
        self.assertEqual(docker.endpoint(), f"unix://{self.sock}")

    def test_ambient_docker_variables_never_reach_the_client(self):
        ambient = {"DOCKER_HOST": "tcp://192.0.2.1:2375", "DOCKER_CONTEXT": "remote", "DOCKER_CONFIG": "/nonexistent",
                   "DOCKER_TLS_VERIFY": "0", "DOCKER_CERT_PATH": "/nonexistent", "DOCKER_API_VERSION": "1.1", "DOCKER_CUSTOM_HEADERS": "x=y"}
        docker, seen = self.run_client(ambient)
        self.assertEqual([k for k in seen["env"] if k.startswith("DOCKER_")], [])
        env = {k: v for k, v in seen["env"].items() if k != "LC_CTYPE"}  # LC_CTYPE: the stand-in Python's own locale coercion
        self.assertEqual(env, {"PATH": provider.CLIENT_PATH, "HOME": docker.config})
        self.assertEqual(seen["argv"][:2], ["--host", f"unix://{self.sock}"])

    def test_only_the_three_read_subcommands_are_issued_by_the_methods(self):
        docker, seen = self.run_client({})
        self.assertEqual(seen["argv"][4:], ["version", "--format", "{{.Server.Version}}"])
        docker.list_ids(SCOPE_LABEL, SCOPE)
        with open(self.record) as f:
            self.assertEqual(json.load(f)["argv"][4:7], ["ps", "-a", "-q"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
