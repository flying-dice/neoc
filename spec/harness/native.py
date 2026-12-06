"""Native-module fixtures, built with the person's own tools, as the vault says (neoc itself never runs cargo)."""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Dict, Optional

from . import dockerrun, target
from .runner import REPO

FIXTURE = REPO / "crates" / "neoc-module" / "tests" / "fixture"
LIB_NAME = "hello_native"  # require("hello_native") gives { greet(name), add(a, b) }


def supported() -> bool:
    """Docker target: the libraries are built in the builder image, for Linux, whatever the host is."""
    return target.is_docker() or sys.platform in ("darwin",) or sys.platform.startswith("linux")


def ext() -> str:
    """The library extension of the platform neoc runs on (docker target: Linux)."""
    return "so" if target.is_docker() or sys.platform != "darwin" else "dylib"


def in_builder(script: str, root: Path, cwd: Optional[Path] = None) -> None:
    """Docker target: run a shell script in the builder image (the neoc Dockerfile's native-test stage: toolchain and
    sources), as the invoking user, with the temp root mounted at its own path. Cargo's home and target live under `root`."""
    env = {"HOME": "/tmp", "CARGO_HOME": str(root / "cargo-home"), "CARGO_TARGET_DIR": str(root / "target")}
    cmd = dockerrun.argv(target.native_builder_image(), ["-c", script], mount=target.basetemp(), cwd=cwd or root, env=env,
                         exe="/bin/sh")
    done = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True)
    if done.returncode != 0:
        raise RuntimeError("builder script failed:\n%s\n%s" % (script, done.stdout[-3000:]))


def have_cc() -> bool:
    return target.is_docker() or bool(shutil.which("cc") or shutil.which("clang") or shutil.which("gcc"))


def compile_c(src: Path, out: Path, darwin_flags: list) -> None:
    """Compile one C file into a shared library: with the host's compiler, or in the builder image (Linux)."""
    if target.is_docker():
        in_builder("cc -shared -fPIC -o '%s' '%s'" % (out, src), src.parent)
        return
    cc = shutil.which("cc") or shutil.which("clang") or shutil.which("gcc")
    flags = darwin_flags if sys.platform == "darwin" else ["-shared", "-fPIC"]
    subprocess.run([cc] + flags + ["-o", str(out), str(src)], check=True)


def run_cargo(cmd, cwd: Path, env: Optional[Dict[str, str]] = None) -> None:
    """Run cargo, and say what it printed when it fails."""
    done = subprocess.run(cmd, cwd=str(cwd), env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          universal_newlines=True)
    if done.returncode != 0:
        raise RuntimeError("%s failed in %s:\n%s" % (" ".join(cmd), cwd, done.stdout[-3000:]))


EXAMPLES = REPO / "examples"
# The Rust examples: library name -> (example folder, the crate's folder in it).
RUST_EXAMPLES = {"fast_hash": ("fast_hash", "."), "hash_tool": ("hash-tool", "rust")}


def build_examples(root: Path) -> Dict[str, Path]:
    """The Rust examples' libraries, built with `cargo build --release` as their READMEs say, from each example's folder
    (cargo reads the macOS link setting in its .cargo/config.toml from there), into `root/target`: {library: path}.
    Docker target: in the builder image, for Linux."""
    built = {}
    for lib, (folder, crate) in RUST_EXAMPLES.items():
        cmd = ["cargo", "build", "--release", "--manifest-path", "%s/Cargo.toml" % crate, "--target-dir", str(root / "target")]
        if target.is_docker():
            in_builder("cd /src/examples/%s && %s" % (folder, " ".join(cmd)), root)
        else:
            env = {k: v for k, v in os.environ.items() if k != "RUSTFLAGS"}  # it would replace that config
            run_cargo(cmd, EXAMPLES / folder, env)
        built[lib] = root / "target" / "release" / ("lib%s.%s" % (lib, ext()))
    return built


class NativeLibs:
    """Three builds of the fixture crate: one good, one with a stale ABI string, one with no `neoc_module_abi`."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.files: Dict[str, Path] = {}

    def build(self, variant: str, features: Optional[str]) -> Path:
        tdir = self.root / "target"  # one target dir: the dependencies (mlua) are built once, the crate per variant
        cmd = ["cargo", "build", "--target-dir", str(tdir)]
        if features:
            cmd += ["--features", features]
        if target.is_docker():
            in_builder("cd /src/crates/neoc-module/tests/fixture && %s" % " ".join(cmd), self.root)
        else:
            run_cargo(cmd, FIXTURE)
        built = tdir / "debug" / ("lib%s.%s" % (LIB_NAME, ext()))
        lib = self.root / variant / built.name
        lib.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(str(built), str(lib))
        self.files[variant] = lib
        return lib

    @property
    def good(self) -> Path:
        return self.files["good"]

    @property
    def stale(self) -> Path:
        return self.files["stale"]

    @property
    def noabi(self) -> Path:
        return self.files["noabi"]

    @property
    def filename(self) -> str:
        return "lib%s.%s" % (LIB_NAME, ext())


def build_ctor_library(root: Path) -> Optional[Path]:
    """A tiny C library with a load-time initialiser that touches the file named by $NEOC_SPEC_MARK
    (and its luaopen_ entry the file named by $NEOC_SPEC_MARK_OPEN).

    It exports no `neoc_module_abi`, so neoc must refuse it (vault: story 011); whether the initialiser ran first shows
    in whether the mark file appears. None when there is no C compiler.
    """
    if not have_cc():
        return None
    src = root / "ctor.c"
    src.write_text(
        '#include <stdio.h>\n#include <stdlib.h>\n'
        '__attribute__((constructor)) static void init(void) {\n'
        '  const char *p = getenv("NEOC_SPEC_MARK");\n'
        '  if (p) { FILE *f = fopen(p, "w"); if (f) { fputs("ran", f); fclose(f); } }\n}\n'
        'int luaopen_ctor_lib(void *L) {\n'
        '  const char *p = getenv("NEOC_SPEC_MARK_OPEN");\n'
        '  if (p) { FILE *f = fopen(p, "w"); if (f) { fputs("ran", f); fclose(f); } }\n  return 0;\n}\n', encoding="utf-8")
    out = root / ("libctor_lib.%s" % ext())
    compile_c(src, out, ["-dynamiclib"])
    return out


def abi_string(good_lib: Path) -> str:
    """The ABI string the running neoc expects, read from a library built for it (the fixture crate)."""
    import re
    match = re.search(rb"neoc-module/\d+ luau/\S+? mlua/\d+\.\d+\.\d+", good_lib.read_bytes())
    if not match:
        raise RuntimeError("no ABI string in %s" % good_lib)
    return match.group(0).decode()


def build_multi_library(root: Path, abi: str) -> Optional[Path]:
    """A tiny C native module, right ABI string, with entries luaopen_a_b, luaopen_b_c, luaopen_a and luaopen_multi.

    Each entry returns its own name as a string, so a test sees which entry neoc called. Copy it to any file name.
    """
    if not have_cc():
        return None
    src = root / "multi.c"
    src.write_text(
        'typedef struct lua_State lua_State;\nextern void lua_pushstring(lua_State *, const char *);\n'
        'const char *neoc_module_abi(void) { return "%s"; }\n'
        '#define ENTRY(n) int luaopen_##n(lua_State *L) { lua_pushstring(L, #n); return 1; }\n'
        'ENTRY(a_b) ENTRY(b_c) ENTRY(a) ENTRY(multi)\n' % abi, encoding="utf-8")
    out = root / ("libmulti.%s" % ext())
    compile_c(src, out, ["-dynamiclib", "-undefined", "dynamic_lookup"])
    return out


def build_panic_library(libs: "NativeLibs") -> Path:
    """The fixture crate with one more function, `boom()`, that panics: copied, patched and built in the shared target dir."""
    src = libs.root / "panic_src"
    shutil.copytree(str(FIXTURE), str(src), ignore=shutil.ignore_patterns("target"))
    toolchain = REPO / "rust-toolchain.toml"  # the copy lives outside the repo: keep the repo's compiler
    if toolchain.exists():
        shutil.copy(str(toolchain), str(src / "rust-toolchain.toml"))
    manifest = src / "Cargo.toml"
    neoc_module = "/src/crates/neoc-module" if target.is_docker() else str(REPO / "crates" / "neoc-module")
    manifest.write_text(manifest.read_text().replace('path = "../.."', 'path = "%s"' % neoc_module))
    lib_rs = src / "src" / "lib.rs"
    lib_rs.write_text(lib_rs.read_text().replace(
        "    Ok(exports)", '    exports.set("boom", lua.create_function(|_, ()| -> LuaResult<()> { panic!("kaboom") })?)?;\n    Ok(exports)', 1))
    cmd = ["cargo", "build", "--target-dir", str(libs.root / "target")]
    if target.is_docker():
        in_builder("cd '%s' && %s" % (src, " ".join(cmd)), libs.root)
    else:
        run_cargo(cmd, src)
    built = libs.root / "target" / "debug" / ("lib%s.%s" % (LIB_NAME, ext()))
    out = libs.root / "panic" / built.name
    out.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(str(built), str(out))
    return out
