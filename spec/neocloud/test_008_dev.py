"""Story 008: Develop with a local node that redeploys on save."""
import subprocess
import threading
import time

import pytest

from harness import target
from neocloud.helpers import HTTP, clean_env, echo_app, free_port, manifest, requests, routed, until, write_tree

STORY = "008"


class Dev:
    def __init__(self, binary, cwd, dirs):
        self.cwd, self.port, self.out = cwd, free_port(), ""
        self.proc = subprocess.Popen([str(binary), "dev"] + dirs + ["--listen", "127.0.0.1:%d" % self.port],
                                     cwd=str(cwd), stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                     universal_newlines=True, env=clean_env(), bufsize=1)
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        for line in self.proc.stdout:
            self.out += line

    @property
    def url(self):
        return "http://127.0.0.1:%d" % self.port

    def get(self, path):
        return requests.get(self.url + path, timeout=10)

    def stop(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(30)
            except subprocess.TimeoutExpired:
                self.proc.kill()


@pytest.fixture(scope="module")
def dev(neocloud_bin, tmp_path_factory):
    if target.is_docker():
        pytest.skip("docker target: `neocloud dev` is the laptop mode (a foreground process with a downloaded embedded Postgres "
                    "that watches host folders on save); the images run `serve`. The local target covers it")
    root = tmp_path_factory.mktemp("dev")
    app = write_tree(root / "devapp", {
        "main.luau": routed('''
          if req.path == "/" then return "v1" end
          if req.path == "/log" then print("hello from the dev app") return "logged" end
          if req.path == "/kv" then require("neocloud:kv").put("a", 1) return "kv" end''', 'local _ = 1'),
        "neocloud.json": manifest(apis=HTTP + ["neocloud:kv"]),
    })
    d = Dev(neocloud_bin, root, ["devapp"])
    assert until(lambda: "/apps/devapp/" in d.out, 90, 0.5), "dev never printed the app's URL:\n" + d.out
    assert until(lambda: d.get("/apps/devapp/").status_code == 200, 30), d.out
    d.app_dir = app
    yield d
    d.stop()


@pytest.mark.story("neocloud", STORY, ac=1)
def test_dev_starts_a_node_with_a_local_database_deploys_the_folder_and_prints_the_url(dev):
    """`neocloud dev <dir>…` starts a node with an embedded database in `./.neocloud`, deploys each folder and prints
    each app's URL."""
    assert (dev.cwd / ".neocloud").is_dir()
    assert "/apps/devapp/" in dev.out
    assert dev.get("/apps/devapp/").text == "v1"


@pytest.mark.story("neocloud", STORY, ac=2)
def test_saving_a_file_redeploys_within_two_seconds(dev):
    """Saving a file redeploys that app within 2 seconds."""
    main = dev.app_dir / "main.luau"
    main.write_text(main.read_text().replace('"v1"', '"v2"'))
    began = time.time()
    assert until(lambda: dev.get("/apps/devapp/").text == "v2", 8, 0.1), dev.out
    assert time.time() - began <= 2.0 + 0.5, "took %.1f s" % (time.time() - began)


@pytest.mark.story("neocloud", STORY, ac=3)
def test_the_apps_logs_stream_into_the_terminal(dev):
    """The apps' logs stream into the terminal."""
    assert dev.get("/apps/devapp/log").text == "logged"
    assert until(lambda: "hello from the dev app" in dev.out, 10), dev.out


@pytest.mark.story("neocloud", STORY, ac=4)
def test_everything_the_app_declares_is_granted_and_recorded_as_dev(dev):
    """Everything the app declares is granted in this mode ..."""
    assert dev.get("/apps/devapp/kv").text == "kv"
    hist = requests.get(dev.url + "/api/apps/devapp/grants-history", timeout=10).json()["history"]
    assert {e["module"] for e in hist if e["by"] == "dev"} >= {"neocloud:http", "neocloud:kv"}


@pytest.mark.story("neocloud", STORY, ac=4)
def test_the_output_says_everything_is_granted(dev):
    """...and the output says so."""
    assert "grant" in dev.out.lower(), dev.out
