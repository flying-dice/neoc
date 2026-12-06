"""Shared fixtures for the executable requirements (spec/README.md says how to run them)."""
import os
import sys

import pytest

from harness import dockerrun
from harness import native as native_mod
from harness import runner, target

pytest_plugins = ["harness.traceability", "harness.target"]


@pytest.fixture(scope="session", autouse=True)
def _target_ready(tmp_path_factory):
    """Docker target: remember pytest's temp root (it is mounted into containers) and clear leftovers of killed runs."""
    if target.is_docker():
        target.set_basetemp(tmp_path_factory.getbasetemp())
        target.sweep_dead_projects()


@pytest.fixture(scope="session")
def neoc_bin(tmp_path_factory):
    """What a test runs as `neoc`: NEOC_BIN, or built once with `cargo build -p neoc`; with `--target docker`, a script
    that runs the neoc image (see harness/dockerrun.py)."""
    if sys.platform.startswith("win"):
        pytest.skip("the neoc suite assumes a POSIX system (vault: Windows is open question 15)")
    if target.is_docker():
        return dockerrun.write_wrapper(tmp_path_factory.mktemp("neoc-bin") / "neoc", target.image("neoc"), target.basetemp())
    return runner.build_neoc()


@pytest.fixture(scope="session")
def neoc_binary(neoc_bin, tmp_path_factory):
    """The real executable file: `neoc_bin` itself, or (docker target) the binary copied out of the image."""
    if target.is_docker():
        return target.extract_from_image(target.image("neoc"), "/usr/local/bin/neoc", tmp_path_factory.mktemp("neoc-real") / "neoc")
    return neoc_bin


@pytest.fixture
def sandbox(tmp_path, neoc_bin, neoc_binary):
    """A scratch HOME and working directory with a scrubbed environment (see harness.runner.Sandbox)."""
    return runner.Sandbox(tmp_path, neoc_bin, neoc_binary)


@pytest.fixture(scope="session")
def native_libs(tmp_path_factory):
    """The native-module fixture crate built three ways (good, stale ABI, no ABI) into a temp target dir."""
    if not native_mod.supported():
        pytest.skip("dynamic native modules are supported on Linux and macOS only (vault decision 009)")
    libs = native_mod.NativeLibs(tmp_path_factory.mktemp("native"))
    libs.build("good", None)
    libs.build("stale", "stale-abi")
    libs.build("noabi", "no-abi")
    return libs


@pytest.fixture(scope="session")
def ctor_library(tmp_path_factory):
    if not native_mod.supported():
        pytest.skip("dynamic native modules are supported on Linux and macOS only (vault decision 009)")
    lib = native_mod.build_ctor_library(tmp_path_factory.mktemp("ctor"))
    if lib is None:
        pytest.skip("no C compiler (cc) to build a library with a load-time initialiser")
    return lib


@pytest.fixture(scope="session")
def multi_library(tmp_path_factory, native_libs):
    """A C native module (right ABI string) whose entries are luaopen_a_b, luaopen_b_c, luaopen_a, luaopen_multi."""
    lib = native_mod.build_multi_library(tmp_path_factory.mktemp("multi"), native_mod.abi_string(native_libs.good))
    if lib is None:
        pytest.skip("no C compiler (cc) to build a library with several entry points")
    return lib


@pytest.fixture(scope="session")
def panic_library(native_libs):
    """The fixture crate with a `boom()` function that panics, built after the others (shared target dir)."""
    return native_mod.build_panic_library(native_libs)


@pytest.fixture(scope="session")
def example_libs(tmp_path_factory):
    """The Rust examples' libraries (examples/fast_hash, examples/hash-tool), built once: {library: path}."""
    if not native_mod.supported():
        pytest.skip("dynamic native modules are supported on Linux and macOS only (vault decision 009)")
    if os.environ.get("SPEC_SKIP_CARGO") == "1":
        pytest.skip("SPEC_SKIP_CARGO=1")
    return native_mod.build_examples(tmp_path_factory.mktemp("examples"))


@pytest.fixture(scope="session")
def neoc_abi(neoc_binary):
    """The ABI string this neoc expects (`neoc-module/<n> luau/<release> mlua/<version>`), read from the binary itself."""
    return native_mod.abi_string(neoc_binary)


@pytest.fixture
def checkout_dir(request):
    """A scratch folder inside this repository's checkout (spec/.scratch/<test>), removed afterwards.

    For the one thing that depends on where a project is made: inside a checkout `neoc init` writes a relative path
    dependency on neoc-module (story 013).
    """
    import re
    import shutil
    from pathlib import Path
    if target.is_docker():
        pytest.skip("docker target: the scaffold is made by the image's neoc and a checkout is the host's; the local target covers it")
    base = Path(__file__).resolve().parent / ".scratch"
    path = base / re.sub(r"\W", "_", request.node.name)
    shutil.rmtree(str(path), ignore_errors=True)
    path.mkdir(parents=True)
    yield path
    shutil.rmtree(str(path), ignore_errors=True)
    try:
        base.rmdir()
    except OSError:
        pass
