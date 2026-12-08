"""Story 012: Start a project of the right kind."""
import pytest

from harness.runner import finish

STORY = ("neoc", "012")

FILES = {
    "app": ["main.luau", "greet.luau", "greet.test.lua", "neoc.json", ".luaurc", ".vscode/settings.json", "README.md"],
    "luau-lib": ["my_lib.luau", "example.luau", "my_lib.test.lua", "neoc.json", ".luaurc", ".vscode/settings.json", "README.md"],
    "rust-lib": ["Cargo.toml", "src/lib.rs", ".cargo/config.toml", ".gitignore", "neoc.json", "example.luau", "README.md"],
    "app-rust": ["main.luau", "neoc.json", ".cargo/config.toml", "README.md", "rust/Cargo.toml", "rust/src/lib.rs", "rust/.gitignore"],
}


TYPES = ".neoc/types"


def written(root):
    """The project's own files: the type definitions in `.neoc/types/` are checked on their own."""
    return sorted(str(p.relative_to(root)) for p in root.rglob("*") if p.is_file() and not str(p.relative_to(root)).startswith(TYPES))


@pytest.mark.story(*STORY, ac=1)
def test_init_app_creates_the_files_and_the_app_runs(sandbox):
    """`neoc init my-app --kind app` creates `main.luau`, `greet.luau`, `greet.test.lua`, `neoc.json` (`{ "allow": [] }`), `.luaurc` (strict) and `README.md` in `my-app`, and `neoc run main.luau` then runs."""
    res = sandbox.neoc("init", "my-app", "--kind", "app")
    assert res.returncode == 0, res
    root = sandbox.work / "my-app"
    assert written(root) == sorted(FILES["app"])
    import json
    assert json.loads((root / "neoc.json").read_text()) == {"allow": []}
    assert "strict" in (root / ".luaurc").read_text()
    run = sandbox.run("main.luau", cwd=root)
    assert run.returncode == 0 and "hello from my-app" in run.stdout, run


@pytest.mark.story(*STORY, ac=1)
def test_the_generated_app_test_passes(sandbox):
    """...(the app's own `greet.test.lua`, run with `@neoc/test` allowed)."""
    sandbox.neoc("init", "my-app", "--kind", "app")
    res = sandbox.run("--allow", "@neoc/test", "greet.test.lua", cwd=sandbox.work / "my-app")
    assert res.returncode == 0 and "1 passed" in res.output, res


@pytest.mark.story(*STORY, ac=2)
def test_init_luau_lib_creates_a_module_a_test_and_an_example_that_runs(sandbox):
    """`--kind luau-lib` creates a module file named after the package, an `example.luau`, a test, `neoc.json` (allowing `@neoc/test` for the test), `.luaurc` and `README.md`, and `neoc run example.luau` runs."""
    res = sandbox.neoc("init", "my-lib", "--kind", "luau-lib")
    assert res.returncode == 0, res
    root = sandbox.work / "my-lib"
    assert written(root) == sorted(FILES["luau-lib"])
    import json
    assert json.loads((root / "neoc.json").read_text()) == {"allow": ["@neoc/test"]}
    ex = sandbox.run("example.luau", cwd=root)
    assert ex.returncode == 0, ex
    test = sandbox.run("my_lib.test.lua", cwd=root)  # @neoc/test comes from neoc.json: no flag
    assert test.returncode == 0 and "passed" in test.output, test


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.pty
@pytest.mark.parametrize("answers,kind", [(["2"], "luau-lib"), (["luau-lib"], "luau-lib"), (["9", "nonsense", "", "1"], "app"),
                                          (["app"], "app")])
def test_without_kind_at_a_terminal_it_lists_the_four_kinds_and_asks_again_on_anything_else(sandbox, answers, kind):
    """Without `--kind` at a terminal (stdin), neoc lists the four kinds and asks for a number or a name, asking again on anything else."""
    child = sandbox.spawn("init", "proj")
    child.expect("What do you want to make")
    for turn, answer in enumerate(answers):
        child.expect(">")  # a bad answer brings the prompt back
        if turn == 0:
            for name in ("app", "luau-lib", "rust-lib", "app-rust"):
                assert name in child.before
        child.sendline(answer)
    text, status = finish(child)
    assert status == 0, text
    assert "wrote" in text
    expect = sorted(FILES[kind]) if kind == "app" else sorted(f.replace("my_lib", "proj") for f in FILES[kind])
    assert written(sandbox.work / "proj") == expect


@pytest.mark.story(*STORY, ac=4)
def test_without_kind_and_without_a_terminal_it_stops_saying_what_to_pass(sandbox):
    """Without `--kind` and without a terminal, neoc stops with `say what to make with --kind app|luau-lib|rust-lib|app-rust`."""
    res = sandbox.neoc("init", "fresh")
    assert res.returncode == 1, res
    assert "say what to make with --kind app|luau-lib|rust-lib|app-rust" in res.stderr
    assert not (sandbox.work / "fresh").exists() or written(sandbox.work / "fresh") == []


@pytest.mark.story(*STORY, ac=5)
def test_the_name_is_the_folders_unless_name_says_otherwise_and_dashes_become_underscores(sandbox):
    """The name is the folder's unless `--name` says otherwise; a module's name is the name with `-` replaced by `_`."""
    assert sandbox.neoc("init", "fast-hash", "--kind", "luau-lib").returncode == 0
    assert (sandbox.work / "fast-hash" / "fast_hash.luau").exists()
    assert sandbox.neoc("init", "folder", "--kind", "luau-lib", "--name", "other-name").returncode == 0
    assert (sandbox.work / "folder" / "other_name.luau").exists()
    assert sandbox.neoc("init", "rustf", "--kind", "rust-lib", "--name", "my-mod").returncode == 0
    toml = (sandbox.work / "rustf" / "Cargo.toml").read_text()
    assert 'name = "my_mod"' in toml
    assert sandbox.neoc("init", "appf", "--kind", "app", "--name", "shown").returncode == 0
    assert "hello from shown" in sandbox.run("main.luau", cwd=sandbox.work / "appf").stdout


BAD_NAMES = [("", "empty"), ("a b", "space"), ("a.b", "dot"), ("a/b", "slash"), ("1abc", "digit-first"), ("fn", "rust-keyword"),
             ("struct", "rust-keyword-2"), ("local", "luau-keyword"), ("end", "luau-keyword-2"), ("mlua", "crate-mlua"),
             ("neoc_module", "crate-neoc-module"), ("neoc-module", "crate-neoc-module-dash"), ("std", "crate-std"),
             ("core", "crate-core"), ("alloc", "crate-alloc")]


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.parametrize("kind", ["luau-lib", "rust-lib", "app-rust"])
@pytest.mark.parametrize("name", [n for n, _ in BAD_NAMES], ids=[i for _, i in BAD_NAMES])
def test_a_bad_module_name_is_refused_with_a_message(sandbox, kind, name):
    """For the kinds that have a module (every kind but `app`), a name that is empty, uses characters other than letters, digits, `_` and `-`, starts with a digit, is a keyword in Rust or Luau, or would collide with a crate (`mlua`, `neoc_module`, `std`, `core`, `alloc`) is refused with a message."""
    res = sandbox.neoc("init", "proj", "--kind", kind, "--name", name)
    assert res.returncode == 1 and res.stderr.startswith("error:"), res
    assert not (sandbox.work / "proj").exists() or written(sandbox.work / "proj") == []


@pytest.mark.story(*STORY, ac=6)
def test_the_app_kind_checks_no_name_because_nothing_is_named_after_it(sandbox):
    """(Status today: the `app` kind accepts any name, since nothing is named after it.)"""
    res = sandbox.neoc("init", "proj", "--kind", "app", "--name", "1 a b!")
    assert res.returncode == 0, res


@pytest.mark.story(*STORY, ac=7)
@pytest.mark.parametrize("kind", ["app", "luau-lib", "rust-lib", "app-rust"])
def test_init_never_overwrites_a_file(sandbox, kind):
    """`neoc init` never overwrites a file: when any file it would write exists, it writes nothing and names the files."""
    assert sandbox.neoc("init", "proj", "--kind", kind, "--name", "proj").returncode == 0
    root = sandbox.work / "proj"
    victim = root / "neoc.json"
    victim.write_text('{ "allow": ["mine"] }')
    (root / "README.md").unlink()  # one of the files is missing, one is mine: nothing may be written, not even the missing one
    res = sandbox.neoc("init", "proj", "--kind", kind, "--name", "proj")
    assert res.returncode == 1, res
    assert "already there, and not overwritten" in res.stderr and "neoc.json" in res.stderr
    assert victim.read_text() == '{ "allow": ["mine"] }'
    assert not (root / "README.md").exists()


@pytest.mark.story(*STORY, ac=8)
def test_the_directory_is_created_when_it_does_not_exist(sandbox):
    """The directory is created when it does not exist."""
    res = sandbox.neoc("init", "deep/er/proj", "--kind", "app")
    assert res.returncode == 0 and (sandbox.work / "deep" / "er" / "proj" / "main.luau").is_file(), res


@pytest.mark.story(*STORY, ac=9)
@pytest.mark.parametrize("kind", ["app", "luau-lib", "rust-lib", "app-rust"])
def test_it_prints_how_many_files_in_which_folder_and_lists_them(sandbox, kind):
    """When done it prints how many files it wrote, in which folder, and lists them."""
    res = sandbox.neoc("init", "my-lib", "--kind", kind)
    assert res.returncode == 0, res
    lines = res.stdout.splitlines()
    count = len(FILES[kind])
    assert lines[0] == "wrote %d files in my-lib:" % count
    listed = sorted(l.strip() for l in lines[1:] if l.startswith("  "))
    assert listed == sorted(f.replace("my_lib", "my_lib") for f in FILES[kind])


@pytest.mark.story(*STORY, ac=10)
@pytest.mark.parametrize("kind", ["app", "luau-lib"])
def test_a_luau_project_gets_the_type_definitions_and_the_settings_that_point_at_them(sandbox, kind):
    """An `app` or a `luau-lib` also gets the type definitions of every runtime API in `.neoc/types/` (`neoc/<m>.luau`, `lute/<m>.luau`, `globals.d.luau` and `VERSION`), its `.luaurc` aliases `neoc` and `lute` to them, and `.vscode/settings.json` names `globals.d.luau`, the standard platform and the new solver; neoc says how many it wrote."""
    import json
    res = sandbox.neoc("init", "proj", "--kind", kind)
    assert res.returncode == 0, res
    root = sandbox.work / "proj"
    types = root / TYPES
    for path in ["neoc/fs.luau", "neoc/http.luau", "lute/fs.luau", "lute/net/init.luau", "globals.d.luau", "VERSION"]:
        assert (types / path).is_file(), path
    rc = json.loads((root / ".luaurc").read_text())
    assert rc["languageMode"] == "strict"
    assert rc["aliases"] == {"neoc": "./.neoc/types/neoc", "lute": "./.neoc/types/lute"}
    settings = json.loads((root / ".vscode" / "settings.json").read_text())
    assert settings["luau-lsp.platform.type"] == "standard"
    assert settings["luau-lsp.fflags.enableNewSolver"] is True
    assert settings["luau-lsp.types.definitionFiles"] == {"neoc": ".neoc/types/globals.d.luau"}
    assert "type definition files in" in res.stdout, res
