#!/usr/bin/env python3
"""Tests of provider.py against a real Docker daemon and the real pinned nginx image. Standard library only.

    python3 -I test_provider.py            # needs `docker` and the image below locally (or network to pull it)

No mocks: every test publishes a fixture folder through the provider, reads it over loopback and removes it. Test-owned
names only: each run uses a fresh `owner` label (`a7t-<random>`), loopback ports picked free at start, and a temporary
fixture root. The cleanup removes every container carrying that owner label, pass or fail, and the temporary root.
A test that cannot run on this host (symlink privilege) says so and is counted as skipped, never as passed.
"""
import hashlib
import json
import os
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import unittest
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import provider  # noqa: E402

IMAGE = os.environ.get("PAGES_TEST_IMAGE", "nginx@sha256:65645c7bb6a0661892a8b03b89d0743208a18dd2f3f17a54ef4b76fb8e2f2a10")
OWNER = "a7t-" + secrets.token_hex(3)
TOKEN = secrets.token_hex(24)
NO_PROXY = provider.NO_PROXY  # the provider's own opener: no proxy, no redirects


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
    host = os.environ.get("PAGES_TEST_DOCKER_HOST")
    if not host:
        r = subprocess.run(["docker", "context", "inspect", "--format", "{{.Endpoints.docker.Host}}"], capture_output=True, text=True, timeout=30)
        host = r.stdout.strip()
    return host


DOCKER_HOST = discover_docker_host()
DOCKER_ENV = {k: v for k, v in os.environ.items() if not k.startswith("DOCKER_")}


def docker(*args):
    r = subprocess.run(["docker", "--host", DOCKER_HOST, *args], capture_output=True, text=True, timeout=120, env=DOCKER_ENV)
    return r.returncode, r.stdout.strip(), r.stderr.strip()


def write(path, data):
    with open(path, "wb") as f:
        f.write(data)


def read(path):
    with open(path, "rb") as f:
        return f.read()


def inventory(owner):
    """Full ids of the containers carrying `owner`'s label; a failing docker call raises instead of looking like "none"."""
    code, out, err = docker("ps", "-aq", "--no-trunc", "--filter", f"label=pages.owner={owner}")
    if code != 0:
        raise RuntimeError(f"docker ps failed (exit {code}) listing owner {owner}: {err or 'no message'}")
    return out.split()


def container_exists(cid):
    """True/False for a container id. A docker failure that is not "no such object" raises: it is not absence."""
    code, _, err = docker("inspect", "--format", "{{.Id}}", cid)
    if code != 0 and "no such" not in err.lower():
        raise RuntimeError(f"docker inspect failed (exit {code}), which is not the same as the container being absent: {err}")
    return code == 0


def remove_ids(*ids):
    """`docker rm -f` of exact ids this test created; a failure raises (never swallowed). Nothing is found by name."""
    if ids:
        code, _, err = docker("rm", "-f", *ids)
        if code != 0:
            raise RuntimeError(f"docker rm failed (exit {code}) for {ids}: {err or 'no message'}")


def tree_digest(root):
    """Every path, size, mtime and content hash under root: any write, create or delete changes it."""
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


def get(url, timeout=5):
    try:
        with NO_PROXY.open(url, timeout=timeout) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        with e:
            return e.code, e.read()
    except (urllib.error.URLError, OSError):
        return None, b""


class Base(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if docker("version", "--format", "{{.Server.Version}}")[0] != 0:
            raise unittest.SkipTest("Docker is not reachable: the provider's tests need a real daemon")
        cls.tmp = tempfile.mkdtemp(prefix="a7-pages-")
        cls.root = os.path.join(cls.tmp, "root")
        cls.outside = os.path.join(cls.tmp, "outside")
        cls.state = os.path.join(cls.tmp, "state")
        for d in (cls.root, cls.outside):
            os.makedirs(d)
        cls.site = os.path.join(cls.root, "blog")
        os.makedirs(os.path.join(cls.site, "css"))
        cls.index = f"<html><body><h1>Pages A7 fixture {secrets.token_hex(4)}</h1></body></html>\n".encode()
        write(os.path.join(cls.site, "index.html"), cls.index)
        write(os.path.join(cls.site, "css", "site.css"), b"body{color:#123}\n")
        cls.ports = free_ports(5)
        cfg = provider.Config([cls.root], cls.ports[:4], IMAGE, OWNER, cls.state, DOCKER_HOST)
        cls.server = provider.Provider(cfg, TOKEN)
        import threading
        threading.Thread(target=cls.server.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()
        try:
            remove_ids(*inventory(OWNER))  # only this run's own label
        finally:
            shutil.rmtree(cls.tmp, ignore_errors=True)

    def call(self, method, path, body=None, token=TOKEN, raw=None):
        data = raw if raw is not None else (None if body is None else json.dumps(body).encode())
        req = urllib.request.Request(self.server.url + path, data=data, method=method)
        if token is not None:
            req.add_header("Authorization", "Bearer " + token)
        if data is not None:
            req.add_header("Content-Type", "application/json")
        try:
            with NO_PROXY.open(req, timeout=60) as r:
                status, payload = r.status, r.read()
        except urllib.error.HTTPError as e:
            with e:
                status, payload = e.code, e.read()
        return status, json.loads(payload) if payload else None

    def owned(self):
        return inventory(OWNER)

    def exists(self, cid):
        return container_exists(cid)

    def publish(self, name="Blog", folder=None, port=None):
        status, body = self.call("POST", "/v1/sites", {"name": name, "folder": folder or self.site, "port": port or self.ports[0]})
        self.assertEqual(status, 201, body)
        return body

    def remove_all(self):
        for s in self.call("GET", "/v1/sites")[1]["sites"]:
            self.call("DELETE", f"/v1/sites/{s['id']}")


class PublishAndRemove(Base):
    def tearDown(self):
        self.remove_all()

    def test_publish_serves_the_real_fixture_read_only_then_removal_leaves_the_folder_alone(self):
        before = tree_digest(self.site)
        body = self.publish()
        site, port = body["site"], self.ports[0]
        self.assertTrue(site["served"], site)
        self.assertTrue(site["index_matches"])
        self.assertTrue(site["read_only"])
        self.assertEqual(site["container"]["image"], IMAGE)
        self.assertEqual(body["server"]["state"], "running")
        # the actual bytes, over loopback, from outside the provider
        self.assertEqual(get(f"http://127.0.0.1:{port}/"), (200, self.index))
        self.assertEqual(get(f"http://127.0.0.1:{port}/css/site.css"), (200, b"body{color:#123}\n"))
        self.assertEqual(get(f"http://127.0.0.1:{port}/missing")[0], 404)
        # listing reports the same running site
        listed = self.call("GET", "/v1/sites")[1]
        self.assertEqual([s["id"] for s in listed["sites"]], [body["id"]])
        self.assertTrue(listed["sites"][0]["served"])
        self.assertEqual(listed["sites"][0]["folder"], os.path.realpath(self.site))
        # the published port is bound to loopback only, and the mount cannot be written
        name = site["container"]["name"]
        code, out, err = docker("inspect", name, "--format", "{{json .NetworkSettings.Ports}}")
        self.assertEqual(code, 0, err)
        ports = json.loads(out)["80/tcp"]
        self.assertEqual([(p["HostIp"], p["HostPort"]) for p in ports], [("127.0.0.1", str(port))])
        code, out, err = docker("exec", name, "sh", "-c", f"echo hacked > {provider.WEB_ROOT}/x.txt")
        self.assertNotEqual(code, 0, "the container could write into the published folder")
        self.assertIn("Read-only file system", err, "the write failed, but not because the mount is read-only")
        self.assertFalse(os.path.exists(os.path.join(self.site, "x.txt")))
        code, out, _ = docker("inspect", name, "--format", "{{json .HostConfig.CapAdd}} {{.HostConfig.SecurityOpt}} {{.HostConfig.PidsLimit}}")
        self.assertEqual(code, 0)
        self.assertIn("no-new-privileges", out)
        # removal takes the container and the listener away and never changes the folder
        status, removed = self.call("DELETE", f"/v1/sites/{body['id']}")
        self.assertEqual((status, removed["removed"]), (200, 1), removed)
        self.assertEqual(self.owned(), [])
        self.assertIsNone(get(f"http://127.0.0.1:{port}/", timeout=2)[0])
        self.assertEqual(self.call("GET", "/v1/sites")[1]["sites"], [])
        self.assertEqual(tree_digest(self.site), before, "the folder changed")

    def test_a_subfolder_of_a_root_is_allowed_and_ids_are_never_reused(self):
        sub = os.path.join(self.root, "deep", "er")
        os.makedirs(sub)
        write(os.path.join(sub, "index.html"), b"deep\n")
        first = self.publish("Deep", sub, self.ports[1])
        self.assertEqual(get(f"http://127.0.0.1:{self.ports[1]}/"), (200, b"deep\n"))
        self.call("DELETE", f"/v1/sites/{first['id']}")
        second = self.publish("Deep", sub, self.ports[1])
        self.assertGreater(second["id"], first["id"])

    def test_remove_by_exact_name_removes_every_namesake_and_nothing_else(self):
        self.publish("Twin one", self.site, self.ports[0])
        self.publish("Twin", self.site, self.ports[1])
        self.publish("Twin", self.site, self.ports[2])
        before = tree_digest(self.site)
        status, out = self.call("DELETE", "/v1/sites?name=Twin")
        self.assertEqual((status, out["removed"]), (200, 2), out)
        self.assertEqual([s["name"] for s in self.call("GET", "/v1/sites")[1]["sites"]], ["Twin one"])
        self.assertEqual(self.call("DELETE", "/v1/sites?name=Twin"), (404, {"error": "There is no such site."}))
        self.assertEqual(self.call("DELETE", "/v1/sites?name=Twin%20one")[1]["removed"], 1)
        self.assertEqual(self.owned(), [])
        self.assertEqual(tree_digest(self.site), before)
        for q in ("", "?name=", "?id=1", "?name=a&name=b", "?name=a&x=1"):
            self.assertEqual(self.call("DELETE", "/v1/sites" + q)[0], 422, q)

    def test_the_log_is_the_servers_own(self):
        body = self.publish()
        get(f"http://127.0.0.1:{self.ports[0]}/log-probe")
        status, log = self.call("GET", f"/v1/sites/{body['id']}/log")
        self.assertEqual(status, 200)
        self.assertTrue(any("/log-probe" in line for line in log["lines"]), log)

    def test_a_stopped_server_is_reported_not_served(self):
        body = self.publish()
        docker("stop", "-t", "1", body["site"]["container"]["name"])
        site = self.call("GET", "/v1/sites")[1]["sites"][0]
        self.assertFalse(site["served"])
        self.assertIn("exited", site["problem"])
        self.assertEqual(self.call("GET", "/v1/sites")[1]["server"]["state"], "stopped")

    def test_a_folder_that_disappears_is_a_problem_on_the_site(self):
        gone = os.path.join(self.root, "temp")
        os.makedirs(gone)
        write(os.path.join(gone, "index.html"), b"x")
        self.publish("Temp", gone, self.ports[2])
        shutil.rmtree(gone)
        site = self.call("GET", "/v1/sites")[1]["sites"][0]
        self.assertEqual(site["problem"], "The folder is not there.")


class Refusals(Base):
    """What the provider will not do: every case checks that nothing was created."""

    def refused(self, body, status, text):
        got, out = self.call("POST", "/v1/sites", body)
        self.assertEqual((got, out["error"]), (status, text))
        self.assertEqual(self.owned(), [], "a refused request still created a container")

    def test_folders_outside_the_configured_root(self):
        write(os.path.join(self.outside, "index.html"), b"secret")
        for folder in (self.outside, os.path.join(self.root, "..", "outside"), os.path.dirname(self.tmp), tempfile.gettempdir()):
            self.refused({"name": "x", "folder": folder, "port": self.ports[0]}, 403, "That folder is not one this node publishes.")
        # a sibling whose name merely starts with the root's name is not inside it
        sib = self.root + "-evil"
        os.makedirs(sib, exist_ok=True)
        write(os.path.join(sib, "index.html"), b"x")
        self.refused({"name": "x", "folder": sib, "port": self.ports[0]}, 403, "That folder is not one this node publishes.")

    def test_a_missing_path_outside_the_root_does_not_reveal_whether_it_exists(self):
        self.refused({"name": "x", "folder": os.path.join(os.path.abspath(os.sep), "definitely", "not", "there"), "port": self.ports[0]}, 403, "That folder is not one this node publishes.")

    def test_symlink_out_of_the_root(self):
        link = os.path.join(self.root, "escape")
        try:
            os.symlink(self.outside, link, target_is_directory=True)
        except (OSError, NotImplementedError) as e:
            self.skipTest(f"cannot create a symlink on this host: {e}")
        write(os.path.join(self.outside, "index.html"), b"secret")
        self.refused({"name": "x", "folder": link, "port": self.ports[0]}, 403, "That folder is not one this node publishes.")
        # an index.html that is a link out of the folder is not an index
        inner = os.path.join(self.root, "inner")
        os.makedirs(inner)
        os.symlink(os.path.join(self.outside, "index.html"), os.path.join(inner, "index.html"))
        self.refused({"name": "x", "folder": inner, "port": self.ports[0]}, 422, "The folder has no index.html.")

    def test_folder_shapes(self):
        self.refused({"name": "x", "folder": "", "port": self.ports[0]}, 422, "Give the full path of the folder.")
        self.refused({"name": "x", "folder": "blog", "port": self.ports[0]}, 422, "Use the full path of a folder, like /srv/sites/blog.")
        self.refused({"name": "x", "folder": os.path.abspath(os.sep), "port": self.ports[0]}, 422, "Choose a folder, not the root of the disk.")
        self.refused({"name": "x", "folder": self.site + ",readonly=false", "port": self.ports[0]}, 422,
                     "The folder path may not contain commas, quotes or control characters.")
        self.refused({"name": "x", "folder": self.site + "\n", "port": self.ports[0]}, 422,
                     "The folder path may not contain commas, quotes or control characters.")
        self.refused({"name": "x", "folder": "x" * 1025, "port": self.ports[0]}, 422, "The folder path is at most 1024 characters.")
        missing = os.path.join(self.root, "nope")
        self.refused({"name": "x", "folder": missing, "port": self.ports[0]}, 422, "The folder is not there.")
        a_file = os.path.join(self.root, "file.txt")
        write(a_file, b"x")
        self.refused({"name": "x", "folder": a_file, "port": self.ports[0]}, 422, "That is a file, not a folder.")
        self.refused({"name": "x", "folder": self.root, "port": self.ports[0]}, 422, "The folder has no index.html.")
        os.makedirs(os.path.join(self.root, "empty"))
        self.refused({"name": "x", "folder": os.path.join(self.root, "empty"), "port": self.ports[0]}, 422, "The folder has no index.html.")

    def test_the_root_of_the_disk_cannot_even_be_configured(self):
        with self.assertRaises(ValueError):
            provider.Config([os.path.abspath(os.sep)], [8081], IMAGE, OWNER, self.state, DOCKER_HOST)

    def test_names_ports_and_hostnames(self):
        s = self.site
        self.refused({"folder": s, "port": self.ports[0]}, 422, "Give the site a name.")
        self.refused({"name": "  ", "folder": s, "port": self.ports[0]}, 422, "Give the site a name.")
        self.refused({"name": "x" * 81, "folder": s, "port": self.ports[0]}, 422, "The name is at most 80 characters, on one line.")
        self.refused({"name": "a\nb", "folder": s, "port": self.ports[0]}, 422, "The name is at most 80 characters, on one line.")
        self.refused({"name": "x", "folder": s}, 422, "A site needs a port, a hostname, or both.")
        self.refused({"name": "x", "folder": s, "port": 0}, 422, "A site needs a port, a hostname, or both.")
        self.refused({"name": "x", "folder": s, "port": "80"}, 422, "The port is a number, like 8081.")
        self.refused({"name": "x", "folder": s, "port": True}, 422, "The port is a number, like 8081.")
        self.refused({"name": "x", "folder": s, "port": 80}, 403, "Port 80 is not one this node allows.")
        self.refused({"name": "x", "folder": s, "port": 22}, 403, "Port 22 is not one this node allows.")
        self.refused({"name": "x", "folder": s, "port": self.ports[4]}, 403, f"Port {self.ports[4]} is not one this node allows.")
        self.refused({"name": "x", "folder": s, "port": 70000}, 403, "Port 70000 is not one this node allows.")
        self.refused({"name": "x", "folder": s, "port": self.ports[0], "hostnames": ["blog.home"]}, 422,
                     "Hostnames need the shared-port server, which this node does not offer yet. Use a port.")

    def test_a_request_cannot_choose_the_image_command_mount_or_flags(self):
        for field, value in (("image", "alpine"), ("command", ["sh"]), ("mount", "/:/host"), ("args", ["--privileged"]),
                             ("bind", "0.0.0.0"), ("host", "0.0.0.0"), ("readonly", False), ("env", {"A": "b"})):
            self.refused({"name": "x", "folder": self.site, "port": self.ports[0], field: value}, 422, f"Unknown field: {field}.")

    def test_a_port_in_use_by_another_site_or_another_process(self):
        self.publish("First", self.site, self.ports[0])
        try:
            self.refused_dup = self.call("POST", "/v1/sites", {"name": "Second", "folder": self.site, "port": self.ports[0]})
            self.assertEqual(self.refused_dup, (409, {"error": f"Port {self.ports[0]} is the own port of First."}))
            self.assertEqual(len(self.owned()), 1)
            # a foreign publisher of the port: another test-owned container, not one of the provider's
            foreign = f"{OWNER}-foreign"
            code, out, err = docker("run", "-d", "--name", foreign, "--label", "a7-test=foreign", "-p", f"127.0.0.1:{self.ports[3]}:80", IMAGE)
            self.assertEqual(code, 0, err)
            try:
                got = self.call("POST", "/v1/sites", {"name": "Taken", "folder": self.site, "port": self.ports[3]})
            finally:
                remove_ids(out.splitlines()[-1])
            self.assertEqual(got[0], 409, got)
            self.assertIn("already in use", got[1]["error"])
            self.assertEqual(len(self.owned()), 1, "the failed start left a container behind")
        finally:
            self.remove_all()

    def test_remove_unknown_and_foreign_containers_are_never_touched(self):
        self.assertEqual(self.call("DELETE", "/v1/sites/999"), (404, {"error": "There is no such site."}))
        self.assertEqual(self.call("GET", "/v1/sites/999/log"), (404, {"error": "There is no such site."}))
        # a container that is not ours, named like ours, without the label: invisible and untouchable
        name = f"{OWNER}-site-777"
        code, out, err = docker("create", "--name", name, "alpine:3.19", "true")
        self.assertEqual(code, 0, err)
        cid = out.splitlines()[-1]
        try:
            self.assertEqual(self.call("DELETE", "/v1/sites/777"), (404, {"error": "There is no such site."}))
            self.assertTrue(self.exists(cid), "a foreign container was removed")
            self.assertEqual(self.call("GET", "/v1/sites")[1]["sites"], [])
        finally:
            remove_ids(cid)

    def test_the_limit_on_sites(self):
        original = provider.MAX_SITES
        provider.MAX_SITES = 1
        try:
            self.publish("One", self.site, self.ports[0])
            self.assertEqual(self.call("POST", "/v1/sites", {"name": "Two", "folder": self.site, "port": self.ports[1]}),
                             (422, {"error": "At most 1 sites."}))
        finally:
            provider.MAX_SITES = original
            self.remove_all()


class HealthClient(Base):
    """The provider's health probe stays on its own loopback port: a redirect is a status, never followed."""

    def serve(self, handler_cls):
        import http.server
        import threading
        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler_cls)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.addCleanup(lambda: (srv.shutdown(), srv.server_close()))
        return srv

    def test_a_redirect_is_reported_as_a_status_and_its_target_is_never_requested(self):
        import http.server
        seen = []

        class Target(http.server.BaseHTTPRequestHandler):  # a second test-owned loopback server that must stay untouched
            def do_GET(self):
                seen.append(self.path)
                self.send_response(200)
                self.end_headers()
                self.wfile.write(open(os.path.join(HealthClient.site, "index.html"), "rb").read())

            def log_message(self, *_):
                pass

        target = self.serve(Target)

        class Redirector(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                self.send_response(302)
                self.send_header("Location", f"http://127.0.0.1:{target.server_address[1]}/hop")
                self.send_header("Content-Length", "0")
                self.end_headers()

            def log_message(self, *_):
                pass

        redirector = self.serve(Redirector)
        got = self.server.pages._probe(redirector.server_address[1], self.site)
        self.assertEqual(got, (302, False))
        self.assertEqual(seen, [], "the probe followed a redirect")
        # the same opener, used directly, raises the 3xx as an error instead of following it
        with self.assertRaises(urllib.error.HTTPError) as cm:
            provider.NO_PROXY.open(f"http://127.0.0.1:{redirector.server_address[1]}/", timeout=3)
        cm.exception.close()
        self.assertEqual(seen, [])


class Cleanup(Base):
    """A failed or refused start never removes a container this call did not create (the reviewer's blocker)."""

    def cids(self):
        return os.listdir(os.path.join(self.state, "cids"))

    def next_id(self):
        try:
            return int(read(os.path.join(self.state, "next-id")).decode().strip())
        except OSError:
            return 1

    def foreign(self, name, *labels):
        args = ["create", "--name", name]
        for label in labels:
            args += ["--label", label]
        code, out, err = docker(*args, "alpine:3.19", "true")
        self.assertEqual(code, 0, err)
        return out.splitlines()[-1]

    def exists(self, cid):
        return container_exists(cid)

    def test_a_name_collision_with_a_foreign_container_changes_nothing(self):
        cases = (("no labels", ()), ("another owner's labels", ("pages.owner=a7t-other", "pages.request=theirs", "pages.id=1")),
                 ("our owner label but no site labels", (f"pages.owner={OWNER}", "pages.request=theirs")))
        for label, labels in cases:
            name = f"{OWNER}-site-{self.next_id()}"
            cid = self.foreign(name, *labels)
            try:
                got = self.call("POST", "/v1/sites", {"name": "x", "folder": self.site, "port": self.ports[0]})
                self.assertEqual(got[0], 409, (label, got))
                self.assertIn("was not created by this provider", got[1]["error"], label)
                self.assertTrue(self.exists(cid), f"{label}: the foreign container was removed")
                expected = [cid] if f"pages.owner={OWNER}" in labels else []  # that foreign container itself carries our label
                self.assertEqual(self.owned_by_provider(), expected, f"{label}: a container of the provider was left behind")
                self.assertEqual(self.cids(), [], f"{label}: a cidfile was left behind")
                self.assertEqual(self.call("GET", "/v1/sites")[1]["sites"], [], label)
                self.assertEqual(self.call("DELETE", f"/v1/sites/{name.rsplit('-', 1)[1]}"), (404, {"error": "There is no such site."}), label)
                self.assertTrue(self.exists(cid), f"{label}: a DELETE by the derived name touched the foreign container")
            finally:
                remove_ids(cid)

    def owned_by_provider(self):
        code, out, err = docker("ps", "-aq", "--no-trunc", "--filter", "label=pages.request")
        self.assertEqual(code, 0, f"docker ps failed: {err}")
        mine = []
        for i in out.split():
            code, owner, err = docker("inspect", "--format", "{{index .Config.Labels \"pages.owner\"}}", i)
            if code != 0 and "no such" in err.lower():
                continue  # removed between the two calls
            self.assertEqual(code, 0, f"docker inspect {i} failed: {err}")
            if owner == OWNER:
                mine.append(i)
        return mine

    def test_a_failed_start_removes_exactly_its_own_container_and_not_the_other_publisher(self):
        foreign = f"{OWNER}-publisher"
        code, out, err = docker("run", "-d", "--name", foreign, "--label", "a7-test=publisher", "-p", f"127.0.0.1:{self.ports[3]}:80", IMAGE)
        self.assertEqual(code, 0, err)
        fid = out.splitlines()[-1]
        try:
            got = self.call("POST", "/v1/sites", {"name": "Taken", "folder": self.site, "port": self.ports[3]})
            self.assertEqual(got[0], 409, got)
            code, running, err = docker("inspect", "--format", "{{.State.Running}}", fid)
            self.assertEqual((code, running), (0, "true"), f"the other publisher was disturbed: {err}")
            self.assertEqual(self.owned_by_provider(), [], "the failed start left its own container behind")
            self.assertEqual(self.cids(), [])
        finally:
            remove_ids(fid)

    def test_cleanup_needs_the_owner_and_this_requests_token(self):
        pages = self.server.pages
        mine = f"pages.owner={OWNER}"
        cid = self.foreign(f"{OWNER}-guard-1", mine, "pages.request=someone-else")
        other = self.foreign(f"{OWNER}-guard-2", "pages.owner=a7t-other", "pages.request=tok")
        bare = self.foreign(f"{OWNER}-guard-3")
        both = self.foreign(f"{OWNER}-guard-4", mine, "pages.request=tok")
        try:
            self.assertFalse(pages._remove_if_created(cid, "tok"), "same owner, other request")
            self.assertFalse(pages._remove_if_created(other, "tok"), "other owner, same token")
            self.assertFalse(pages._remove_if_created(bare, "tok"), "no labels")
            for bad in ("", None, "tok", "x" * 64, cid[:12], f"{OWNER}-guard-4", "../etc", "-f"):
                self.assertFalse(pages._remove_if_created(bad, "tok"), repr(bad))
            self.assertTrue(all(self.exists(c) for c in (cid, other, bare, both)), "a container that was not this request's was removed")
            self.assertTrue(pages._remove_if_created(both, "tok"), "the container this request created is removed by its id")
            self.assertFalse(self.exists(both))
            self.assertTrue(all(self.exists(c) for c in (cid, other, bare)))
        finally:
            remove_ids(cid, other, bare, both)

    def test_the_docker_calls_are_pinned_local_and_loopback(self):
        pages, seen = self.server.pages, []
        original = pages._docker

        def spy(*args, **kw):
            seen.append(args)
            return original(*args, **kw)

        pages._docker = spy
        try:
            body = self.publish()
            run = next(a for a in seen if a[0] == "run")
            self.assertEqual(run[run.index("--pull") + 1], "never")
            self.assertIn("--cidfile", run)
            self.assertIn(f"127.0.0.1:{self.ports[0]}:80", run)
            self.assertTrue(run[-1] == IMAGE and "--privileged" not in run and "--network" not in run and "-v" not in run)
            self.assertEqual({a[0] for a in seen}, {"ps", "inspect", "run"})
            seen.clear()
            self.call("DELETE", f"/v1/sites/{body['id']}")
            rm = next(a for a in seen if a[0] == "rm")
            self.assertRegex(rm[-1], r"^[0-9a-f]{64}$", "removal is by full container id")
        finally:
            pages._docker = original
            self.remove_all()

    def test_an_image_that_is_not_local_is_never_pulled(self):
        cfg = provider.Config([self.root], self.ports[:1], "nginx:a7-no-such-tag", OWNER + "x", os.path.join(self.tmp, "state-nopull"), DOCKER_HOST)
        pages = provider.Pages(cfg)
        with self.assertRaises(provider.Refused) as cm:
            pages.add_site({"name": "x", "folder": self.site, "port": self.ports[0]})
        self.assertEqual(cm.exception.status, 502)
        self.assertRegex(cm.exception.message, r"No such image|locally")
        code, out, err = docker("images", "-q", "nginx:a7-no-such-tag")
        self.assertEqual((code, out), (0, ""), f"docker images: {err}")
        self.assertEqual(inventory(OWNER + "x"), [])

    def test_the_daemon_is_the_configured_one_whatever_the_environment_says(self):
        from unittest import mock
        bad = "npipe:////./pipe/a7_pages_missing" if os.name == "nt" else "unix:///nonexistent/a7-pages.sock"
        for configured, ambient, reachable in ((bad, DOCKER_HOST, False), (DOCKER_HOST, bad, True)):
            cfg = provider.Config([self.root], self.ports[:1], IMAGE, OWNER + "y", os.path.join(self.tmp, "state-pin"), configured)
            with mock.patch.dict(os.environ, {"DOCKER_HOST": ambient, "DOCKER_CONTEXT": "ambient-context", "DOCKER_CONFIG": self.tmp}):
                pages = provider.Pages(cfg)
            self.assertEqual(pages.docker_reachable(), reachable, (configured, ambient))
            self.assertNotIn("DOCKER_HOST", pages.env)
            self.assertNotIn("DOCKER_CONTEXT", pages.env)
            self.assertEqual(pages.env["DOCKER_CONFIG"], pages.docker_config)
            self.assertNotEqual(pages.docker_config, self.tmp)


@unittest.skipUnless(os.name == "posix", "owner and mode checks are POSIX only; they are not enforced on Windows")
class RootTrust(unittest.TestCase):
    """Roots are operator-controlled: who may write them is constrained; an operator who can is not defended against."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="a7-roots-")
        self.state = os.path.join(self.tmp, "state")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def root(self, *parts, mode=0o755):
        path = os.path.join(self.tmp, *parts)
        os.makedirs(path)
        os.chmod(path, mode)
        return path

    def config(self, root, state=None):
        return provider.Config([root], [8081], IMAGE, OWNER, state or self.state, DOCKER_HOST)

    def test_a_private_root_is_accepted(self):
        self.config(self.root("ok"))

    def test_a_root_writable_by_group_or_others_is_refused(self):
        for mode in (0o775, 0o757, 0o777, 0o1777, 0o770):
            with self.assertRaises(ValueError, msg=oct(mode)) as cm:
                self.config(self.root(f"m{mode:o}", mode=mode))
            self.assertIn("writable by group or others", str(cm.exception))

    def test_an_ancestor_writable_by_others_is_refused_unless_sticky(self):
        loose = self.root("loose", mode=0o777)
        inner = os.path.join(loose, "site")
        os.makedirs(inner, mode=0o755)
        with self.assertRaises(ValueError) as cm:
            self.config(inner)
        self.assertIn(loose, str(cm.exception))
        sticky = self.root("sticky", mode=0o1777)
        inner = os.path.join(sticky, "site")
        os.makedirs(inner, mode=0o755)
        self.config(inner)  # like a root under /tmp

    def test_an_owner_other_than_this_user_or_root_is_refused(self):
        from unittest import mock
        with mock.patch.object(provider.os, "getuid", return_value=os.getuid() + 4242):
            with self.assertRaises(ValueError) as cm:
                self.config(self.root("someone"))
        self.assertIn("is owned by uid", str(cm.exception))

    def test_paths_too_close_to_the_disk_root_or_to_the_state_directory(self):
        for bad in ("/", "/tmp", "/usr", "/etc"):
            with self.assertRaises(ValueError, msg=bad):
                self.config(bad)
        root = self.root("r")
        with self.assertRaises(ValueError):
            self.config(root, state=os.path.join(root, "state"))  # state inside a root: publishing the provider's own state
        with self.assertRaises(ValueError):
            self.config(self.tmp, state=os.path.join(self.tmp, "r", "x"))  # a root containing the state directory
        with self.assertRaises(ValueError) as cm:
            self.config(self.root("a,b"))
        self.assertIn("commas", str(cm.exception))

    def test_a_symlinked_root_is_judged_by_where_it_leads(self):
        target = self.root("t", mode=0o777)
        link = os.path.join(self.tmp, "link")
        os.symlink(target, link)
        with self.assertRaises(ValueError):
            self.config(link)

    def test_the_state_directory_must_be_private(self):
        state = self.root("st", mode=0o755)
        with self.assertRaises(ValueError) as cm:
            provider.Pages(self.config(self.root("ok2"), state=state))
        self.assertIn("0700", str(cm.exception))


class Surface(Base):
    """The provider's own door: deny by default, nothing but its five operations."""

    def test_every_path_needs_the_bearer(self):
        for method, path in (("GET", "/v1/health"), ("GET", "/v1/sites"), ("POST", "/v1/sites"), ("DELETE", "/v1/sites/1"),
                             ("GET", "/v1/sites/1/log"), ("GET", "/"), ("GET", "/v1/docker"), ("POST", "/v1/exec")):
            for token in (None, "wrong", TOKEN[:-1], TOKEN + "x", ""):
                self.assertEqual(self.call(method, path, token=token, body={} if method == "POST" else None)[0], 401, (method, path, token))
        self.assertEqual(self.owned(), [])

    def test_there_is_no_generic_docker_process_or_file_endpoint(self):
        for method, path in (("GET", "/"), ("GET", "/v1"), ("GET", "/v1/docker"), ("POST", "/v1/docker"), ("POST", "/v1/exec"),
                             ("POST", "/v1/run"), ("GET", "/v1/containers"), ("GET", "/v1/files"), ("GET", "/v1/fs/etc/passwd"),
                             ("GET", "/v1/sites/abc"), ("GET", "/v1/sites/1/exec"), ("GET", "/v1/sites/../health"),
                             ("GET", "/v1/sites/1/log/../../x"), ("GET", "/metrics"), ("GET", "/v1/sites/1234567890")):
            status, body = self.call(method, path)
            self.assertEqual(status, 404, (method, path, body))
        self.assertEqual(self.call("GET", "/v1/sites")[0], 200)

    def test_methods_are_limited_per_route(self):
        self.assertEqual(self.call("PUT", "/v1/sites", {})[0], 405)
        self.assertEqual(self.call("GET", "/v1/sites/1")[0], 405)
        self.assertEqual(self.call("POST", "/v1/health", {})[0], 405)

    def test_bodies(self):
        self.assertEqual(self.call("POST", "/v1/sites", raw=b"[1]")[0], 400)
        self.assertEqual(self.call("POST", "/v1/sites", raw=b"{not json")[0], 400)
        self.assertEqual(self.call("POST", "/v1/sites", raw=b"{" + b" " * 20000 + b"}")[0], 413)
        self.assertEqual(self.owned(), [])

    def test_health_reports_docker(self):
        status, body = self.call("GET", "/v1/health")
        self.assertEqual((status, body["ok"], body["docker"], body["owner"]), (200, True, True, OWNER))

    def test_the_provider_listens_on_loopback_only(self):
        self.assertEqual(self.server.server_address[0], "127.0.0.1")

    def test_configuration_is_strict(self):
        ok = dict(roots=[self.root], ports=[8081], image=IMAGE, owner="a7t-abc", state_dir=self.state, docker_host=DOCKER_HOST)
        provider.Config(**ok)
        for bad in (dict(image="alpine:3.19"), dict(image="nginx:latest; rm"), dict(image="evil/nginx:1"), dict(owner="X"), dict(owner="a"),
                    dict(ports=[]), dict(ports=[0]), dict(ports=[70000]), dict(ports=["1-99999"]), dict(ports=["1-65535"]),
                    dict(roots=[]), dict(roots=["relative"]), dict(roots=[os.path.join(self.tmp, "absent")]),
                    dict(state_dir="relative"), dict(docker_host=""), dict(docker_host="tcp://10.0.0.5:2375"), dict(docker_host="ssh://x@y"), dict(docker_host="unix://relative")):
            with self.assertRaises(ValueError, msg=str(bad)):
                provider.Config(**{**ok, **bad})
        with self.assertRaises(ValueError):
            provider.Provider(provider.Config(**ok), "short")


if __name__ == "__main__":
    unittest.main(verbosity=2)
