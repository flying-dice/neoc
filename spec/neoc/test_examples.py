"""The projects in examples/ do what their READMEs say, against the neoc under test.

Each test copies examples/ into its sandbox (so the docker target sees it) and runs the example there. The two Rust
examples are built with cargo once per session by the `example_libs` fixture (neoc never runs cargo), and the built
library is put where the example's `package.cpath` line looks, cargo's own `target/release/`. NeoCloud's example (neocloud-demo) is bundled here; deploying
it is a NeoCloud test.
"""
import hashlib
import shutil

import pytest

from harness import native as nat

LUA_PATH = {"LUA_PATH": "../text_utils/?.luau;;"}  # the library beside the app, by Lua's own LUA_PATH
GREETING = 'hello from The Greeter App, Version Één: the-greeter-app-version-een (5 words, "The Greeter…")'


def examples(sandbox):
    """A copy of examples/ in the sandbox, without any build output."""
    copy = sandbox.work / "examples"
    shutil.copytree(str(nat.EXAMPLES), str(copy), ignore=shutil.ignore_patterns("target"))
    return copy


def install(copy, example_libs, lib):
    """Put a built library where its example's `package.cpath` line looks: cargo's default target/release/."""
    folder, crate = nat.RUST_EXAMPLES[lib]
    out = copy / folder / crate / "target" / "release"
    out.mkdir(parents=True, exist_ok=True)
    shutil.copy(str(example_libs[lib]), str(out / example_libs[lib].name))


@pytest.mark.story("neoc", "023", ac=1)
def test_text_utils_test_passes(sandbox):
    """A file named `*.test.lua` ... that uses `lib:test` ends with `N passed`..."""
    res = sandbox.run("text_utils.test.lua", cwd=examples(sandbox) / "text_utils")
    assert res.returncode == 0 and "3 passed" in res.output, res


@pytest.mark.story("neoc", "008", ac=1)
def test_text_utils_example_requires_its_neighbour(sandbox):
    """With the default `package.path`, `require("greet")` loads `./greet.luau`..."""
    res = sandbox.run("example.luau", cwd=examples(sandbox) / "text_utils")
    assert res.returncode == 0 and res.stdout.strip() == "hello-world\tThe quick…\t4", res


@pytest.mark.story("neoc", "009", ac=5)
def test_greeter_app_uses_text_utils_through_lua_path(sandbox):
    """`LUA_PATH="../text_utils/?.luau;;" neoc run main.luau` loads `text_utils` from the sibling folder and still finds the script's neighbours."""
    app = examples(sandbox) / "greeter-app"
    res = sandbox.run("main.luau", cwd=app, env=LUA_PATH)
    assert res.returncode == 0 and res.stdout.strip() == GREETING, res
    res = sandbox.run("--allow", "lib:test", "greet.test.lua", cwd=app, env=LUA_PATH)
    assert res.returncode == 0 and "1 passed" in res.output, res


@pytest.mark.story("neoc", "014", ac=(1, 2))
def test_greeter_app_bundles_into_one_file_that_runs_without_lua_path(sandbox):
    """`neoc bundle main.luau -o app.luau` writes one `.luau` file ...; `neoc run app.luau` runs the bundle with no `LUA_PATH` and no neighbouring files."""
    bundle = sandbox.root / "greeter.luau"
    res = sandbox.neoc("bundle", "main.luau", "-o", bundle, cwd=examples(sandbox) / "greeter-app", env=LUA_PATH)
    assert res.returncode == 0, res
    res = sandbox.run("--allow", "lib:unicode", bundle, cwd=sandbox.root)
    assert res.returncode == 0 and res.stdout.strip() == GREETING, res


@pytest.mark.story("neoc", "014", ac=1)
def test_neocloud_demo_bundles_text_utils_in_through_lua_path(sandbox):
    """`neoc bundle main.luau -o app.luau` writes one `.luau` file that holds the script and every Luau file it requires..."""
    bundle = sandbox.root / "neocloud-demo.luau"
    res = sandbox.neoc("bundle", "main.luau", "-o", bundle, cwd=examples(sandbox) / "neocloud-demo", env=LUA_PATH)
    assert res.returncode == 0 and "text_utils" in bundle.read_text(encoding="utf-8"), res


@pytest.mark.story("neoc", "010", ac=(1, 5))
@pytest.mark.native
def test_fast_hash_loads_from_its_cpath_line_and_is_refused_unless_allowed(sandbox, example_libs):
    """With `package.cpath = "./target/release/lib?.dylib;..."`, `require("my_lib")` opens `libmy_lib` from cargo's own output folder; a native library is allowed by its bare name."""
    copy = examples(sandbox)
    install(copy, example_libs, "fast_hash")
    res = sandbox.run("example.luau", cwd=copy / "fast_hash")  # its neoc.json allows it
    assert res.returncode == 0 and res.stdout.strip() == "9555e8555c62dcfd\t3\t0.1.0", res
    elsewhere = sandbox.root / "elsewhere"  # no neoc.json here or above it
    elsewhere.mkdir()
    cpath = copy / "fast_hash" / "target" / "release" / ("lib?.%s" % nat.ext())
    res = sandbox.run("--no-prompt", "-e", 'package.cpath = "%s"; require("fast_hash")' % cpath, cwd=elsewhere)
    assert res.returncode != 0 and 'permission denied for module "fast_hash"' in res.flat_stderr, res


@pytest.mark.story("neoc", "015", ac=(2, 4))
@pytest.mark.native
def test_hash_tool_runs_and_compiles_to_an_executable_that_needs_nothing_beside_it(sandbox, example_libs):
    """The app is the entry and every Luau file it requires, the modules `neoc.json` allows, and the native libraries among them; the executable runs with no `neoc.json`, no `target/` folder, no Luau files and no cargo beside it."""
    copy = examples(sandbox)
    install(copy, example_libs, "hash_tool")
    sample = sandbox.write("sample.txt", "hash me\n")
    line = "%s  %s" % (hashlib.sha256(b"hash me\n").hexdigest(), sample)
    res = sandbox.run("main.luau", "--", sample, cwd=copy / "hash-tool")
    assert res.returncode == 0 and res.stdout.strip() == line, res
    exe = sandbox.root / "hash-tool-exe"
    res = sandbox.neoc("compile", copy / "hash-tool", "-o", exe)
    assert res.returncode == 0, res
    shutil.rmtree(str(copy))  # nothing of the project is left
    res = sandbox.neoc(sample, exe=exe, cwd=sandbox.root)
    assert res.returncode == 0 and res.stdout.strip() == line, res

