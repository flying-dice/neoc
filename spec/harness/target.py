"""The target switch: run the suites against local builds (default) or against the Docker images.

`pytest --target docker` runs `neoc` with `docker run` and every NeoCloud node as a container of a Docker Compose
stack of its own (see harness/stack.py). Images come from, in order:

  --neoc-image / env NEOC_IMAGE, --neocloud-image / env NEOCLOUD_IMAGE   a reference to use as it is (pulled when missing)
  --image-tag TAG                                                        <namespace>/neoc:TAG and <namespace>/neocloud:TAG
                                                                         (namespace: env NEOC_IMAGE_NAMESPACE, default ghcr.io/flying-dice)
  nothing given                                                          built from this working tree, tagged `spec-local`

Everything the run starts is registered here and removed at the end, on Ctrl-C and on SIGTERM too.
"""
from __future__ import annotations

import atexit
import os
import re
import shutil
import signal
import subprocess
import threading
from pathlib import Path
from typing import Callable, Dict, List, Optional

REPO = Path(__file__).resolve().parents[2]
LOCAL_TAG = "spec-local"

_state: Dict[str, object] = {"target": "local", "tag": None, "neoc": None, "neocloud": None, "native": None, "basetemp": None}
_images: Dict[str, str] = {}
_cleanups: List[Callable[[], None]] = []
_lock = threading.Lock()


def pytest_addoption(parser) -> None:
    group = parser.getgroup("target", "what the suites run against")
    group.addoption("--target", choices=("local", "docker"), default=os.environ.get("SPEC_TARGET", "local"),
                    help="local: binaries built from the working tree (default). docker: the images, with Compose stacks")
    group.addoption("--image-tag", default=os.environ.get("SPEC_IMAGE_TAG"),
                    help="docker target: use <namespace>/neoc:TAG and <namespace>/neocloud:TAG (published images)")
    group.addoption("--neoc-image", default=os.environ.get("NEOC_IMAGE"), help="docker target: the neoc image reference")
    group.addoption("--neocloud-image", default=os.environ.get("NEOCLOUD_IMAGE"), help="docker target: the neocloud image reference")
    group.addoption("--native-builder-image", default=os.environ.get("NEOC_NATIVE_BUILDER_IMAGE"),
                    help="docker target: an already built `native-test` stage of the neoc Dockerfile (default: built from this tree)")


def pytest_configure(config) -> None:
    _state["target"] = config.getoption("--target")
    _state["tag"] = config.getoption("--image-tag")
    _state["neoc"] = config.getoption("--neoc-image")
    _state["neocloud"] = config.getoption("--neocloud-image")
    _state["native"] = config.getoption("--native-builder-image")
    if is_docker():
        _install_signal_handlers()


def pytest_sessionfinish(session, exitstatus) -> None:
    cleanup()


def is_docker() -> bool:
    return _state["target"] == "docker"


def basetemp() -> Path:
    """pytest's temp root: mounted into every container at the same path, so host paths mean the same inside."""
    return Path(str(_state["basetemp"]))


def set_basetemp(path: Path) -> None:
    _state["basetemp"] = Path(os.path.realpath(str(path)))


# -- images -----------------------------------------------------------------------------------------------------

def _docker(*args: str, check: bool = True, **kw) -> subprocess.CompletedProcess:
    return subprocess.run(["docker"] + list(args), check=check, **kw)


def _have(ref: str) -> bool:
    return subprocess.run(["docker", "image", "inspect", ref], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0


def _namespace() -> str:
    return os.environ.get("NEOC_IMAGE_NAMESPACE") or "ghcr.io/flying-dice"


def image(kind: str) -> str:
    """The image reference for `neoc` or `neocloud`, built or pulled on first use."""
    with _lock:
        if kind in _images:
            return _images[kind]
        given = _state[kind]
        tag = _state["tag"]
        if given:
            ref = str(given)
        elif tag:
            ref = "%s/%s:%s" % (_namespace(), kind, tag)
        else:
            ref = "%s:%s" % (kind, LOCAL_TAG)
        if not given and not tag:
            dockerfile = "Dockerfile" if kind == "neoc" else "crates/neocloud/Dockerfile"
            # the context has no .git: the image is told the commit it is built from (what `neoc init` pins to)
            _docker("build", "-f", str(REPO / dockerfile), "--build-arg", "REVISION=%s" % _revision(), "-t", ref, str(REPO))
        elif not _have(ref):
            _docker("pull", ref)
        _images[kind] = ref
        return ref


def _revision() -> str:
    """The commit of the working tree (`unknown` outside a checkout)."""
    done = subprocess.run(["git", "rev-parse", "HEAD"], cwd=str(REPO), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, universal_newlines=True)
    return done.stdout.strip() if done.returncode == 0 and done.stdout.strip() else "unknown"


def native_builder_image() -> str:
    """The `native-test` stage of the neoc Dockerfile (toolchain, sources, the fixture crate), always built from this tree."""
    with _lock:
        if "native" not in _images and _state["native"]:
            _images["native"] = str(_state["native"])
        if "native" not in _images:
            ref = "neoc-native-builder:%s" % LOCAL_TAG
            _docker("build", "--target", "native-test", "-f", str(REPO / "Dockerfile"), "-t", ref, str(REPO))
            _images["native"] = ref
        return _images["native"]


def extract_from_image(ref: str, path_in_image: str, dest: Path) -> Path:
    """Copy one file out of an image (never runs it)."""
    if dest.exists():
        return dest
    dest.parent.mkdir(parents=True, exist_ok=True)
    cid = subprocess.run(["docker", "create", ref], check=True, stdout=subprocess.PIPE, universal_newlines=True).stdout.strip()
    try:
        _docker("cp", "%s:%s" % (cid, path_in_image), str(dest), stdout=subprocess.DEVNULL)
    finally:
        _docker("rm", "-f", cid, check=False, stdout=subprocess.DEVNULL)
    return dest


# -- cleanup ----------------------------------------------------------------------------------------------------

def register_cleanup(fn: Callable[[], None]) -> None:
    with _lock:
        _cleanups.append(fn)


def cleanup() -> None:
    """Run every registered cleanup once, newest first, in parallel threads (a `down -v` takes seconds)."""
    with _lock:
        todo = list(reversed(_cleanups))
        _cleanups.clear()
    threads = [threading.Thread(target=_safely, args=(fn,)) for fn in todo]
    for t in threads:
        t.start()
    for t in threads:
        t.join()


def _safely(fn: Callable[[], None]) -> None:
    try:
        fn()
    except Exception:
        pass


atexit.register(cleanup)


def _install_signal_handlers() -> None:
    def stop(signum, frame):  # run atexit handlers (compose teardown) on SIGTERM / SIGHUP as on Ctrl-C
        raise SystemExit(128 + signum)

    for sig in (signal.SIGTERM, signal.SIGHUP):
        try:
            signal.signal(sig, stop)
        except (ValueError, OSError):  # not the main thread
            pass


def sweep_dead_projects() -> None:
    """Remove compose projects `spec-<pid>-<n>` left by a run that was killed (its pid no longer exists)."""
    out = subprocess.run(["docker", "compose", "ls", "-a", "--format", "json"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                         universal_newlines=True)
    if out.returncode != 0 or not out.stdout.strip():
        return
    import json
    for proj in json.loads(out.stdout):
        m = re.match(r"^spec-(\d+)-\d+$", proj.get("Name", ""))
        if not m:
            continue
        try:
            os.kill(int(m.group(1)), 0)
            continue  # a live run's
        except ProcessLookupError:
            pass
        except PermissionError:
            continue
        subprocess.run(["docker", "compose", "-p", proj["Name"], "down", "-v", "--remove-orphans", "-t", "1"],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
