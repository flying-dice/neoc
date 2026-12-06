"""Story 013: Build my native module with cargo and no surprises."""
import json
import os
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from harness import native as nat
from harness import target
from harness.runner import REPO

STORY = ("neoc", "013")

RUST_LIB = ["Cargo.toml", "src/lib.rs", ".cargo/config.toml", ".gitignore", "neoc.json", "example.luau", "README.md"]


def init(sandbox, kind, name="fast-hash", where=None):
    res = sandbox.neoc("init", where or name, "--kind", kind, "--name", name)
    assert res.returncode == 0, res
    return Path(where) if where else sandbox.work / name


def files(root):
    return sorted(str(p.relative_to(root)) for p in root.rglob("*") if p.is_file())


@pytest.mark.story(*STORY, ac=1)
def test_init_rust_lib_writes_the_crate_files(sandbox):
    """`neoc init --kind rust-lib` writes `Cargo.toml`, `src/lib.rs`, `.cargo/config.toml`, `.gitignore`, `neoc.json`, `example.luau` and `README.md`."""
    assert files(init(sandbox, "rust-lib")) == sorted(RUST_LIB)


@pytest.mark.story(*STORY, ac=2)
def test_package_lib_and_lua_module_name_are_one_identifier_and_the_crate_type_is_cdylib(sandbox):
    """In `Cargo.toml` the package name, the `[lib]` name and the Lua module name are one identifier, and the crate type is `cdylib`."""
    root = init(sandbox, "rust-lib", name="fast-hash")
    toml = (root / "Cargo.toml").read_text()
    package = re.search(r'^\[package\].*?^name = "([^"]+)"', toml, re.M | re.S).group(1)
    lib = re.search(r'^\[lib\].*?^name = "([^"]+)"', toml, re.M | re.S).group(1)
    assert package == lib == "fast_hash"
    assert re.search(r'^crate-type = \["cdylib"\]', toml, re.M)
    lib_rs = (root / "src" / "lib.rs").read_text()
    assert "module!(%s, api)" % lib in lib_rs  # what makes luaopen_<name>
    assert json.loads((root / "neoc.json").read_text()) == {"allow": [lib]}
    assert 'require("%s")' % lib in (root / "example.luau").read_text()


@pytest.mark.story(*STORY, ac=3)
def test_neoc_module_is_the_one_pin_and_brings_mlua(sandbox):
    """`neoc-module` is the crate's one NeoC dependency and brings exactly the mlua this neoc was built with: `Cargo.toml` has no `mlua` of its own, and its default `module` feature turns on `neoc-module/module` (mlua's module mode)."""
    for kind, manifest in (("rust-lib", "Cargo.toml"), ("app-rust", "rust/Cargo.toml")):
        toml = (init(sandbox, kind, name="k-" + kind.replace("-", "_")) / manifest).read_text()
        dependencies = [l for l in toml.splitlines() if re.match(r"^[A-Za-z0-9_-]+ = ", l) and not l.startswith(("name", "version", "edition", "crate-type", "default", "module"))]
        assert [l.split(" = ")[0] for l in dependencies] == ["neoc-module"], toml
        assert not re.search(r"^mlua", toml, re.M), toml
        assert 'default = ["module"]' in toml and 'module = ["neoc-module/module"]' in toml, toml


@pytest.mark.story(*STORY, ac=4)
def test_lib_rs_is_an_mlua_ir_module_and_module_macro(sandbox):
    """`src/lib.rs` declares the API as `#[mlua_ir::module("<name>")] mod api { ... }` and ends with `neoc_module::module!(<name>, api);`, the style of every module repository."""
    text = (init(sandbox, "rust-lib", name="fast-hash") / "src" / "lib.rs").read_text()
    assert '#[mlua_ir::module("fast_hash")]' in text and "mod api {" in text
    assert text.rstrip().endswith("neoc_module::module!(fast_hash, api);")
    assert "lua_module" not in text and "abi!" not in text


@pytest.mark.story(*STORY, ac=5)
def test_cargo_config_passes_undefined_dynamic_lookup_on_macos(sandbox):
    """On macOS `.cargo/config.toml` passes `-undefined dynamic_lookup`, so `cargo build --release` links."""
    config = (init(sandbox, "rust-lib") / ".cargo" / "config.toml").read_text()
    assert 'cfg(target_os = "macos")' in config and "-undefined dynamic_lookup" in config


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.cargo
@pytest.mark.native
@pytest.mark.skipif(os.environ.get("SPEC_SKIP_CARGO") == "1", reason="SPEC_SKIP_CARGO=1")
def test_a_scaffolded_crate_builds_with_cargo_build_release_and_neoc_runs_it(sandbox, native_libs):
    """...so `cargo build --release` links (the test that drives cargo: scaffold, build, then `neoc run example.luau`)."""
    if not nat.supported():
        pytest.skip("native modules are Linux and macOS only")
    if target.is_docker():
        pytest.skip("docker target: this builds the scaffolded crate with the host's cargo (offline, from its cache), which makes "
                    "a host library the image's neoc cannot load; the local target runs it")
    root = init(sandbox, "rust-lib", name="fast-hash")
    # outside a checkout the neoc-module dependency is a git dependency (no network here): point it at this checkout
    manifest = root / "Cargo.toml"
    manifest.write_text(re.sub(r"^neoc-module = .*$", 'neoc-module = { path = "%s" }' % (REPO / "crates" / "neoc-module"),
                               manifest.read_text(), flags=re.M))
    shutil.copy(str(REPO / "rust-toolchain.toml"), str(root / "rust-toolchain.toml")) if (REPO / "rust-toolchain.toml").exists() else None
    env = dict(os.environ, CARGO_TARGET_DIR=str(sandbox.root / "cargo-target"))
    env.pop("RUSTFLAGS", None)  # it would replace .cargo/config.toml: one of the footguns the README names
    done = subprocess.run(["cargo", "build", "--release", "--offline"], cwd=str(root), env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, universal_newlines=True)
    assert done.returncode == 0, done.stdout[-3000:]
    # example.luau points package.cpath at ./target/release: put cargo's output there, as a default target dir would
    out = root / "target" / "release"
    out.mkdir(parents=True)
    built = sandbox.root / "cargo-target" / "release" / ("libfast_hash." + nat.ext())
    shutil.copy(str(built), str(out / built.name))
    res = sandbox.run("example.luau", cwd=root)
    assert res.returncode == 0 and "hello, world" in res.stdout, res


@pytest.mark.story(*STORY, ac=6)
def test_the_generated_files_name_the_footguns(sandbox):
    """Comments in the generated files name the footguns: a mismatched name, `RUSTFLAGS` replacing the config, `panic = "abort"`, `unwrap` in a callback."""
    root = init(sandbox, "rust-lib")
    toml = (root / "Cargo.toml").read_text()
    lib_rs = (root / "src" / "lib.rs").read_text()
    readme = (root / "README.md").read_text()
    assert "Keep the three in sync" in toml  # the mismatched name
    assert 'panic = "abort"' in toml and "Do NOT" in toml
    assert "unwrap" in lib_rs
    assert "RUSTFLAGS" in readme and "REPLACES" in (root / ".cargo" / "config.toml").read_text()


@pytest.mark.story(*STORY, ac=7)
def test_init_app_rust_writes_an_app_pointing_at_rust_target_release_and_the_crate_in_rust(sandbox):
    """`--kind app-rust` writes a Luau app that points `package.cpath` at `./rust/target/release/`, plus the library crate in `rust/`."""
    root = init(sandbox, "app-rust", name="duo")
    assert files(root) == sorted(["main.luau", "neoc.json", ".cargo/config.toml", "README.md", "rust/Cargo.toml", "rust/src/lib.rs", "rust/.gitignore"])
    main = (root / "main.luau").read_text()
    assert "./rust/target/release/lib?.dylib" in main and "./rust/target/release/lib?.so" in main and "package.cpath" in main
    assert 'name = "duo"' in (root / "rust" / "Cargo.toml").read_text()


@pytest.mark.story(*STORY, ac=8)
def test_no_neoc_command_runs_cargo_builds_a_library_or_edits_a_cargo_lock(sandbox):
    """No `neoc` command runs cargo, builds a library or edits a `Cargo.lock`."""
    fake = sandbox.root / "bin"
    log = sandbox.root / "cargo-was-run"
    sandbox.write(fake / "cargo", '#!/bin/sh\necho "$@" >> "%s"\nexit 1\n' % log, mode=0o755)
    env = {"PATH": "%s:%s" % (fake, os.environ.get("PATH", ""))}
    for kind in ("rust-lib", "app-rust"):
        assert sandbox.neoc("init", "p-" + kind.replace("-", "_"), "--kind", kind, env=env).returncode == 0
    root = sandbox.work / "p-rust_lib"
    sandbox.write(root / "Cargo.lock", "# mine\n")
    sandbox.neoc("run", "example.luau", cwd=root, env=env)  # fails: the library is not built; it must not build it
    sandbox.neoc("compile", cwd=root, env=env)
    sandbox.neoc("bundle", "example.luau", "-o", "out.luau", cwd=root, env=env)
    assert not log.exists(), "cargo was run: " + log.read_text()
    assert not (root / "target").exists()
    assert (root / "Cargo.lock").read_text() == "# mine\n"
    assert not (sandbox.work / "p-app_rust" / "rust" / "target").exists() and not (sandbox.work / "p-app_rust" / "rust" / "Cargo.lock").exists()


@pytest.mark.story(*STORY, ac=9)
@pytest.mark.parametrize("kind,rel", [("rust-lib", "neoc.json"), ("app-rust", "neoc.json")])
def test_neoc_json_of_a_rust_kind_allows_the_new_module_by_name(sandbox, kind, rel):
    """`neoc.json` of a Rust kind allows the new module by name."""
    root = init(sandbox, kind, name="my-mod")
    assert json.loads((root / rel).read_text()) == {"allow": ["my_mod"]}


@pytest.mark.story(*STORY, ac=10)
def test_neoc_module_dependency_is_a_relative_path_inside_a_checkout(sandbox, checkout_dir):
    """The `neoc-module` dependency is a path relative to the crate when the project is made inside a checkout of this repository..."""
    root = checkout_dir / "proj"
    res = sandbox.neoc("init", root, "--kind", "rust-lib", "--name", "proj")
    assert res.returncode == 0, res
    line = [l for l in (root / "Cargo.toml").read_text().splitlines() if l.startswith("neoc-module")][0]
    rel = re.search(r'path = "([^"]+)"', line).group(1)
    assert not os.path.isabs(rel)
    assert (root / rel).resolve() == (REPO / "crates" / "neoc-module").resolve()


@pytest.mark.story(*STORY, ac=10)
def test_neoc_module_dependency_is_a_git_revision_elsewhere(sandbox):
    """...and otherwise a git dependency on the revision this neoc was built from."""
    root = init(sandbox, "rust-lib")
    line = [l for l in (root / "Cargo.toml").read_text().splitlines() if l.startswith("neoc-module")][0]
    assert re.search(r'git = "https://[^"]+"', line) and re.search(r'rev = "[0-9a-f]{40}"', line), line
