"""Tests of the launcher (run.sh) with a stand-in node, java and docker: what it owns, what it leaves alone and what it
cleans up. Run with `python3 -m unittest discover crates/neocloud/features`. They start no real node and need no network."""
import json
import os
import stat
import subprocess
import sys
import time
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

RUN = Path(__file__).resolve().parent / "run.sh"
PY = sys.executable

# a node that answers /api/healthz on --listen (or on $FAKE_PORT: a container publishes its own port)
NODE = f"""#!{PY}
import http.server, os, sys
args = sys.argv[1:]
listen = args[args.index("--listen") + 1] if "--listen" in args else "127.0.0.1:" + os.environ["FAKE_PORT"]
host, port = listen.rsplit(":", 1)
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200); self.end_headers(); self.wfile.write(b"ok")
    def log_message(self, *a): pass
http.server.HTTPServer((host, int(port)), H).serve_forever()
"""

# `java -jar <jar> run ... -o <dir> ...`: writes one passing scenario's cucumber json there, or fails like Karate on FAKE_JAVA_EXIT
JAVA = f"""#!{PY}
import json, os, sys
args = sys.argv[1:]
out = args[args.index("-o") + 1]
if os.environ.get("FAKE_JAVA_EXIT"):
    sys.exit(int(os.environ["FAKE_JAVA_EXIT"]))
elements = [] if os.environ.get("FAKE_JAVA_EMPTY") else [{{"type": "scenario"}}]
json.dump([{{"elements": elements}}], open(os.path.join(out, "features.json"), "w"))
"""

# the docker commands run.sh uses; a container is a stand-in node process, its state is files under $FAKE_DOCKER
DOCKER = f"""#!{PY}
import json, os, socket, subprocess, sys, time
d = os.environ["FAKE_DOCKER"]
args = sys.argv[1:]
open(os.path.join(d, "calls.log"), "a").write(json.dumps(args) + "\\n")
cmd = args[0] if args[0] != "image" else "image inspect"
def pid_of(name):
    try: return int(open(os.path.join(d, name + ".pid")).read())
    except OSError: return 0
def alive(pid):
    try: os.kill(pid, 0); return True
    except OSError: return False
if cmd == "image inspect":
    sys.exit(0 if os.environ.get("FAKE_IMAGE_MISSING") is None else 1)
elif cmd == "create":
    name = args[args.index("--name") + 1]
    if os.environ.get("FAKE_CREATE_FAILS"):  # a name that is taken: nothing is created
        sys.stderr.write("Conflict. The container name is already in use\\n"); sys.exit(125)
    open(os.path.join(d, "id-" + name + ".created"), "w").write("1")
    print("id-" + name)
elif cmd == "start":
    name = args[-1]
    if os.environ.get("FAKE_START_FAILS"):
        sys.exit(1)
    s = socket.socket(); s.bind(("127.0.0.1", 0)); port = s.getsockname()[1]; s.close()
    p = subprocess.Popen([os.environ["FAKE_NODE"]], env={{**os.environ, "FAKE_PORT": str(port)}}, start_new_session=True)
    open(os.path.join(d, name + ".pid"), "w").write(str(p.pid)); open(os.path.join(d, name + ".port"), "w").write(str(port))
elif cmd == "port":
    print("127.0.0.1:" + open(os.path.join(d, args[1] + ".port")).read())
elif cmd == "inspect":
    print("true" if alive(pid_of(args[-1])) else "false")
elif cmd in ("stop", "rm"):
    name = args[-1]; pid = pid_of(name)
    if pid and alive(pid):
        os.kill(pid, 15)
    open(os.path.join(d, name + ".gone"), "w").write("1")
elif cmd == "logs":
    print("log")
"""


def script(path: Path, body: str) -> Path:
    path.write_text(body, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


def alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


class LauncherTests(unittest.TestCase):
    def setUp(self):
        self._tmp = TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.tmp = Path(self._tmp.name)
        self.fakes = self.tmp / "fakes"
        self.fakes.mkdir()
        script(self.fakes / "neocloud", NODE)
        script(self.fakes / "java", JAVA)
        script(self.fakes / "docker", DOCKER)
        self.cache = self.tmp / "cache"
        self.cache.mkdir()
        (self.cache / "karate-2.1.4.jar").write_bytes(b"not a jar")  # present, so nothing is downloaded
        self.reports = self.tmp / "reports"
        self.docker = self.tmp / "docker"
        self.docker.mkdir()
        self.launch = self.tmp / "launch.txt"

    def run_launcher(self, *args, **extra):
        env = {"PATH": f"{self.fakes}:{os.environ['PATH']}", "HOME": str(self.tmp), "KARATE_CACHE": str(self.cache),
               "KARATE_REPORTS": str(self.reports), "NEOCLOUD_FEATURE_LAUNCH_REPORT": str(self.launch),
               "FAKE_DOCKER": str(self.docker), "FAKE_NODE": str(self.fakes / "neocloud")}
        env.update(extra)
        return subprocess.run([str(RUN), *args], env=env, capture_output=True, text=True, timeout=120)

    def binary_run(self, **extra):
        return self.run_launcher("crates/neocloud/features", NEOCLOUD_BIN=str(self.fakes / "neocloud"), **extra)

    def test_a_run_keeps_what_is_already_in_the_report_directory(self):
        (self.reports / "older-run").mkdir(parents=True)
        (self.reports / "older-run" / "result.json").write_text("{}")
        (self.reports / "notes.txt").write_text("mine")
        result = self.binary_run()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.reports / "notes.txt").read_text(), "mine")
        self.assertTrue((self.reports / "older-run" / "result.json").is_file())
        runs = [p for p in self.reports.iterdir() if p.name.startswith("run.")]
        self.assertEqual(len(runs), 1)
        self.assertTrue((runs[0] / "features.json").is_file())
        self.assertIn("1 scenarios ran", result.stdout)

    def test_a_run_that_ran_no_scenario_fails_even_beside_older_reports(self):
        (self.reports).mkdir()
        (self.reports / "old.json").write_text(json.dumps([{"elements": [{"type": "scenario"}]}]))  # not this run's
        result = self.binary_run(FAKE_JAVA_EMPTY="1")
        self.assertEqual(result.returncode, 1)
        self.assertIn("no scenario ran", result.stderr)

    def test_nodes_are_stopped_and_their_data_removed_when_the_run_fails(self):
        result = self.binary_run(FAKE_JAVA_EXIT="3")
        self.assertEqual(result.returncode, 3)
        *pids, work = self.launch.read_text().split()
        self.assertEqual(len(pids), 2)
        self.assertFalse([pid for pid in pids if alive(int(pid))])
        self.assertFalse(Path(work).exists())

    def calls(self):
        return [json.loads(line) for line in (self.docker / "calls.log").read_text().splitlines()]

    def test_the_image_mode_runs_each_node_as_a_container_and_removes_both(self):
        result = self.run_launcher("crates/neocloud/features", NEOCLOUD_IMAGE="neocloud:test")
        self.assertEqual(result.returncode, 0, result.stderr)
        calls = self.calls()
        creates = [c for c in calls if c[0] == "create"]
        self.assertEqual(len(creates), 2)
        for create in creates:
            self.assertIn("neocloud:test", create)
            self.assertIn("127.0.0.1::8080", create)  # loopback only, a port Docker picks
            self.assertNotIn("-v", create)  # no mount of the caller's files
        ids = ["id-" + c[c.index("--name") + 1] for c in creates]
        self.assertEqual(len(set(ids)), 2)
        for cid in ids:
            self.assertTrue((self.docker / f"{cid}.gone").exists(), f"{cid} was not removed")
            self.assertIn(["rm", "-f", "-v", cid], calls)
        self.assertIn("--cluster-key", " ".join(creates[1]))
        pids = [int((self.docker / f"{cid}.pid").read_text()) for cid in ids]
        for _ in range(50):
            if not any(alive(pid) for pid in pids):
                break
            time.sleep(0.1)
        self.assertFalse([pid for pid in pids if alive(pid)])

    def test_the_image_mode_removes_the_containers_when_the_run_fails(self):
        result = self.run_launcher("crates/neocloud/features", NEOCLOUD_IMAGE="neocloud:test", FAKE_JAVA_EXIT="4")
        self.assertEqual(result.returncode, 4)
        removed = list(self.docker.glob("*.gone"))
        self.assertEqual(len(removed), 2)

    def preexisting_container(self):
        """A container this run did not create, with a process behind it, as a stray from another run or the caller."""
        p = subprocess.Popen([str(self.fakes / "neocloud")], env={**os.environ, "FAKE_PORT": "0"}, start_new_session=True)
        self.addCleanup(lambda: (p.kill(), p.wait()))
        (self.docker / "other-id.pid").write_text(str(p.pid))
        return p

    def test_a_failed_create_leaves_a_container_it_did_not_make_alone(self):
        other = self.preexisting_container()
        result = self.run_launcher("crates/neocloud/features", NEOCLOUD_IMAGE="neocloud:test", FAKE_CREATE_FAILS="1")
        self.assertNotEqual(result.returncode, 0)
        touched = [c for c in self.calls() if c[0] in ("stop", "rm", "kill")]
        self.assertEqual(touched, [], "cleanup acted on a container this run never created")
        self.assertIsNone(other.poll())
        self.assertFalse((self.docker / "other-id.gone").exists())

    def test_a_failed_start_removes_only_the_container_this_run_created(self):
        other = self.preexisting_container()
        result = self.run_launcher("crates/neocloud/features", NEOCLOUD_IMAGE="neocloud:test", FAKE_START_FAILS="1")
        self.assertNotEqual(result.returncode, 0)
        calls = self.calls()
        create = next(c for c in calls if c[0] == "create")
        own = "id-" + create[create.index("--name") + 1]
        removed = [c[-1] for c in calls if c[0] == "rm"]
        self.assertEqual(removed, [own])
        self.assertIsNone(other.poll())
        self.assertFalse((self.docker / "other-id.gone").exists())

    def test_the_image_and_a_binary_are_not_both_accepted_and_the_image_must_exist(self):
        both = self.run_launcher("crates/neocloud/features", NEOCLOUD_IMAGE="neocloud:test", NEOCLOUD_BIN=str(self.fakes / "neocloud"))
        self.assertEqual(both.returncode, 2)
        missing = self.run_launcher("crates/neocloud/features", NEOCLOUD_IMAGE="neocloud:none", FAKE_IMAGE_MISSING="1")
        self.assertEqual(missing.returncode, 2)
        self.assertIn("does not exist locally", missing.stderr)


if __name__ == "__main__":
    unittest.main()
