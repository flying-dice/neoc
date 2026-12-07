"""Tests of the kit's own logic that need no image: the `lute` reference kind and doctor's name rules.

    python3 -m unittest discover -s tooling/module-kit -p 'test_*.py'

(Python 3.11 or newer, as the kit itself: it reads TOML with tomllib.) smoke.sh runs them inside the image too.
Lute and neoc are stood in for by small shell scripts, so nothing here builds or downloads anything. The tests that
check the kit against neoc itself (the built-in names, the resolver's reserved namespaces, the harness under neoc) run
the neoc that KIT_NEOC names (default `neoc` on PATH, the image's) and are skipped, saying so, when there is none; they
read neoc's sources from the checkout this file is in, and are skipped when it is not a NeoC checkout.

Measure what they run with the standard library (no coverage.py), from this folder:

    python3 -m trace --count --missing --coverdir=/tmp/kit-trace -m unittest test_neoc_kit
"""

import contextlib
import hashlib
import importlib.machinery
import importlib.util
import io
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

HERE = Path(__file__).resolve().parent
CHECKOUT = HERE.parents[1]


def load_kit():
    loader = importlib.machinery.SourceFileLoader("neoc_kit", str(HERE / "neoc-kit"))
    spec = importlib.util.spec_from_loader("neoc_kit", loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


kit = load_kit()


def program(path, output, exit_code=0):
    """An executable shell script that prints `output` and exits with `exit_code`, whatever it is run with."""
    path.write_text("#!/bin/sh\ncat <<'EOF'\n" + output + "\nEOF\nexit " + str(exit_code) + "\n")
    path.chmod(0o755)
    return path


def runtime(path, output, version="1.0.0", record=None):
    """A stand-in for neoc, Lute or LuaJIT: it prints `version` when asked for it (--version, -v) and otherwise `output`,
    after appending the folder it runs in and its arguments to the file `record`, if given."""
    note = f'echo "$(basename "$PWD") $*" >> "{record}"\n' if record else ""
    path.write_text(f'#!/bin/sh\ncase "$1" in --version|-v) echo "{version}"; exit 0;; esac\n{note}{ECHO_NONCE}'
                    f"cat <<'EOF' | sed \"s/{NONCE}/$nonce/\"\n{output}\nEOF\n")
    path.chmod(0o755)
    return path


# A stand-in side is a shell script; where its output holds NONCE it prints the `nonce=` argument the kit gave it, as
# `harness.lua` does in its completion record.
NONCE = "@NONCE@"
ECHO_NONCE = 'for word in "$@"; do case "$word" in nonce=*) nonce="${word#nonce=}";; esac; done\n'
DONE = "neoc-kit-harness: done"


def lines(**operations):
    """What the harness prints for operations given as name=(seconds, check), and its last line, the completion record."""
    return finished("\n".join(f"time {name} {seconds}\ncheck {name} {check}" for name, (seconds, check) in operations.items()))


def finished(output):
    """`output` and the last line the harness prints when it has run every operation."""
    record = f"{DONE} {NONCE}"
    return output + "\n" + record if output else record


def real_neoc():
    """The neoc the kit is told to use (KIT_NEOC, else `neoc` on PATH), or a skip."""
    found = shutil.which(os.environ.get("KIT_NEOC", "neoc"))
    if not found:
        raise unittest.SkipTest("no neoc: set KIT_NEOC to a neoc built from this checkout")
    return found


def neoc_source(path):
    """The text of a source file of this NeoC checkout, or a skip when this is not one."""
    source = CHECKOUT / path
    if not source.is_file():
        raise unittest.SkipTest(f"{path} is not here: not run from a NeoC checkout")
    return source.read_text()


class Module:
    """A throwaway module folder: bench/kit.toml and what it names."""

    def __init__(self, test, kit_toml, files=None):
        self.root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        test.addCleanup(lambda: shutil.rmtree(self.root, ignore_errors=True))
        self.dir = self.root / "bench"
        self.dir.mkdir()
        if "[[reference]]" not in kit_toml:   # the kit reads at least one reference
            kit_toml += '[[reference]]\nname = "cjson"\nkind = "openresty"\n'
        (self.dir / "kit.toml").write_text(kit_toml)
        for name, text in (files or {}).items():
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            if isinstance(text, bytes):
                target.write_bytes(text)
            else:
                target.write_text(text)

    def config(self):
        return kit.Config(self.dir / "kit.toml")


MODULE = '[module]\nname = "{name}"\npath = ".."\n{extra}\n'
LUTE_REFERENCE = '[[reference]]\nname = "lute-json"\nkind = "lute"\n{extra}\n'
STUB = SimpleNamespace(report=lambda: {}, describe=lambda: "kit")


class Isolated(unittest.TestCase):
    """A test that may set environment variables and the kit's caches: both are put back."""

    def setUp(self):
        env = mock.patch.dict(os.environ)
        env.start()
        self.addCleanup(env.stop)
        for name in ("LUTE", "NEOC_ALLOW", "KIT_LUTE_NOT_MEASURED", "GITHUB_ACTIONS", "GITHUB_STEP_SUMMARY"):
            os.environ.pop(name, None)
        kit._LUTE_VERSIONS.clear()
        kit._LUTE_DIGESTS.clear()

    def patch(self, *args, **kwargs):
        patcher = mock.patch.object(*args, **kwargs)
        self.addCleanup(patcher.stop)
        return patcher.start()


class ReservedNames(Isolated):
    def test_a_name_is_reserved_in_any_spelling_the_resolver_takes(self):
        for name in ("neoc", "@neoc", "@neoc/json", "lute", "@lute/fs", "std", "@std/json", "batteries", "STD", "@Lute"):
            self.assertIsNotNone(kit.reserved(name), name)
        for name in ("simd_json", "neoc_json", "stdlib", "lutes", "acme_std", "@simd_json", "@@std", "@@lute/fs"):
            self.assertIsNone(kit.reserved(name), name)

    def findings(self, kit_toml, files=None):
        self.patch(kit, "builtin_grant",
                   side_effect=lambda grant: "grantable" if grant in ("@lute/process", "@neoc/fs") else "unknown")
        return kit.check_names(Module(self, kit_toml, files).config())

    def test_a_clean_module_has_no_findings(self):
        self.assertEqual(self.findings(MODULE.format(name="simd_json", extra='allow = []')), [])

    def test_each_reserved_module_name_is_refused_with_the_reason_and_a_fix(self):
        for name in ("neoc", "lute", "std", "batteries"):
            found = self.findings(MODULE.format(name=name, extra=""))
            self.assertEqual(len(found), 1, name)
            rule, text = found[0]
            self.assertEqual(rule, "names")
            self.assertIn(f"reserved namespace @{name}", text)
            self.assertIn("@neoc, @lute, @std, @batteries", text)
            self.assertIn(f"acme_{name}", text)

    def test_a_reserved_lib_is_refused_like_a_reserved_name(self):
        # the library's own name is what a module is granted by (decision 033), so `lib` is held to the same rule
        found = self.findings(MODULE.format(name="simd_json", extra='lib = "std"'))
        self.assertEqual(len(found), 1)
        self.assertIn("[module] lib", found[0][1])
        self.assertIn("reserved namespace @std", found[0][1])
        self.assertEqual(self.findings(MODULE.format(name="simd_json", extra='lib = "simd_json_native"')), [])

    def test_a_module_name_with_an_at_sign_is_refused(self):
        found = self.findings(MODULE.format(name="@simd_json", extra=""))
        self.assertEqual(len(found), 1)
        self.assertIn("without an @", found[0][1])
        self.assertIn("'simd_json'", found[0][1])

    def test_a_reserved_alias_in_kit_toml_is_refused(self):
        found = self.findings(MODULE.format(name="simd_json", extra='alias = "std"'))
        self.assertEqual(len(found), 1)
        self.assertIn("[module] alias", found[0][1])
        self.assertIn("@std", found[0][1])

    def test_a_reserved_alias_in_a_luaurc_is_refused_even_with_comments_and_trailing_commas(self):
        luaurc = '// aliases\n{\n  "aliases": {\n    "simd_json": "./native/simd_json",\n    "lute": "./vendor/lute", // no\n  },\n}\n'
        found = self.findings(MODULE.format(name="simd_json", extra=""), {".luaurc": luaurc})
        self.assertEqual(len(found), 1)
        self.assertIn(".luaurc", found[0][1])
        self.assertIn("alias 'lute'", found[0][1])
        self.assertIn("@simd_json", found[0][1])

    def test_a_reserved_alias_in_a_config_luau_is_refused(self):
        config = 'return {\n  luau = {\n    aliases = {\n      Std = "./vendor/std", -- shadows Lute\'s\n      kept = "./kept",\n    },\n  },\n}\n'
        found = self.findings(MODULE.format(name="simd_json", extra='alias = "sj"'), {".config.luau": config})
        self.assertEqual(len(found), 1)
        self.assertIn(".config.luau declares the alias 'Std'", found[0][1])
        self.assertIn("reserved namespace @std", found[0][1])
        self.assertIn("require it as @sj", found[0][1])

    def test_a_config_file_in_the_project_or_the_repository_root_is_read_too(self):
        module = Module(self, MODULE.format(name="simd_json", extra='').replace('path = ".."', 'path = "../crate"'),
                        {"crate/Cargo.toml": "", ".luaurc": '{"aliases": {"batteries": "./b"}}',
                         "crate/.config.luau": 'return { luau = { aliases = { neoc = "./n" } } }'})
        subprocess.run(["git", "init", "-q", str(module.root)], check=True)
        found = kit.check_names(module.config())
        self.assertEqual(sorted(text.split(" declares")[0].split("/")[-1] for _, text in found), [".config.luau", ".luaurc"])
        self.assertEqual(len(found), 2)

    def test_a_config_file_that_cannot_be_read_is_never_called_clean(self):
        for name, text in ((".luaurc", "{ not json"), (".luaurc", b"\xff\xfe\x00"), (".luaurc", "[]"),
                           (".config.luau", "local aliases = {}\nreturn { luau = { aliases = aliases } }"),
                           (".config.luau", b"\xff\xfe")):
            found = self.findings(MODULE.format(name="simd_json", extra=""), {name: text})
            self.assertEqual(len(found), 1, (name, text))
            self.assertIn(f"{name} ", found[0][1])
            self.assertIn("does not call the project clean", found[0][1])

    def test_a_grant_that_is_not_a_built_in_module_is_refused(self):
        found = self.findings(MODULE.format(name="simd_json", extra="")
                              + '[bench]\nallow = ["@simd_json", "@neoc/fs", "@lute/process", "@std/json"]\n')
        self.assertEqual([text.split("has ")[1].split(",")[0].split(":")[0] for _, text in found],
                         ["'@simd_json'", "'@std/json'"])
        for _, text in found:
            self.assertIn("decision 033", text)
            self.assertIn("a third-party module is granted by its library name", text)
            self.assertIn("never an alias", text)
        self.assertIn("use 'simd_json'", found[0][1])
        self.assertIn("the library's own name, not the require path", found[1][1])

    def test_a_grant_that_needs_none_is_refused_saying_so(self):
        self.patch(kit, "builtin_grant", return_value="library")
        found = kit.check_names(Module(self, MODULE.format(name="m", extra="") + '[bench]\nallow = ["@std/json"]\n').config())
        self.assertEqual(len(found), 1)
        self.assertIn("takes no grant of its own", found[0][1])

    def test_a_grant_list_that_is_not_a_list_is_ignored(self):
        self.assertEqual(self.findings(MODULE.format(name="m", extra="") + '[bench]\nallow = "@x"\n'), [])

    def test_every_finding_is_reported_at_once(self):
        found = self.findings(MODULE.format(name="neoc", extra='alias = "@std"') + '[bench]\nallow = ["@neoc"]\n')
        self.assertEqual(len(found), 3)


class StandardSteps(unittest.TestCase):
    """The steps of require.feature, which a module's own feature must not repeat, both for the `LUA_CPATH` scenarios
    and for those through an alias (decision 033)."""

    def test_every_step_of_the_standard_require_feature_is_known(self):
        feature = CHECKOUT / "crates/neoc-module-spec/features/require.feature"
        if not feature.is_file():
            self.skipTest("not a NeoC checkout")
        steps = [line for line in feature.read_text().splitlines()
                 if re.match(r"^\s*(Given|When|Then|And|But)\s", line)]
        self.assertGreater(len(steps), 20)
        unknown = [line.strip() for line in steps if not kit.STANDARD_STEPS.match(line.replace("{module}", "m"))]
        self.assertEqual(unknown, [])

    def test_an_ordinary_step_is_not_taken_for_one(self):
        self.assertIsNone(kit.STANDARD_STEPS.match("    When I call m.encode({})"))


class LuaurcParsing(unittest.TestCase):
    def aliases(self, text):
        path = Path(tempfile.mkdtemp(prefix="neoc-kit-test-")) / ".luaurc"
        self.addCleanup(lambda: shutil.rmtree(path.parent, ignore_errors=True))
        path.write_bytes(text if isinstance(text, bytes) else text.encode())
        return kit.luaurc_aliases(path)

    def test_plain_json_comments_and_trailing_commas_read(self):
        self.assertEqual(self.aliases('{"aliases": {"a": "./a", "B": "./b"}}'), (["a", "B"], None))
        self.assertEqual(self.aliases('{"aliases": {"a": "./a",}, // c\n}'), (["a"], None))
        self.assertEqual(self.aliases('{"languageMode": "strict"}'), ([], None))

    def test_block_comments_and_slashes_inside_strings(self):
        text = '/* header\n   spanning lines */ {"aliases": {/* x */ "std": "http://x//y", "n": "/* not a comment */"}}'
        self.assertEqual(self.aliases(text), (["std", "n"], None))

    def test_a_byte_order_mark_is_skipped(self):
        self.assertEqual(self.aliases(b'\xef\xbb\xbf{"aliases": {"std": "./s"}}'), (["std"], None))

    def test_paths_is_read_as_aliases_are(self):
        self.assertEqual(self.aliases('{"paths": {"lute": "./l"}}'), (["lute"], None))

    def test_what_does_not_parse_is_refused_with_the_reason(self):
        for text in ('{"aliases": {"std": "./s"}} trailing', '{"aliases": {"std": "./s"', '/* unterminated {"aliases": {}}',
                     '{"aliases": {"std": "./s"}}}', ""):
            names, problem = self.aliases(text)
            self.assertEqual(names, [], text)
            self.assertIn("does not parse as JSON with comments and trailing commas", problem, text)

    def test_other_shapes_are_refused(self):
        self.assertEqual(self.aliases("[1]"), ([], "is not a JSON object"))
        self.assertEqual(self.aliases('{"aliases": []}'), ([], 'has a "aliases" that is not an object'))
        self.assertEqual(self.aliases('{"paths": 1}'), ([], 'has a "paths" that is not an object'))

    def test_a_file_that_cannot_be_decoded_or_opened_is_refused(self):
        names, problem = self.aliases(b"\xff\xfe\x00{")
        self.assertEqual(names, [])
        self.assertIn("cannot be read", problem)
        names, problem = kit.luaurc_aliases(Path(tempfile.gettempdir()) / "neoc-kit-no-such-folder" / ".luaurc")
        self.assertEqual(names, [])
        self.assertIn("cannot be read", problem)


class ConfigLuauParsing(unittest.TestCase):
    def aliases(self, text):
        path = Path(tempfile.mkdtemp(prefix="neoc-kit-test-")) / ".config.luau"
        self.addCleanup(lambda: shutil.rmtree(path.parent, ignore_errors=True))
        path.write_bytes(text if isinstance(text, bytes) else text.encode())
        return kit.config_luau_aliases(path)

    def test_the_documented_form_reads(self):
        self.assertEqual(self.aliases('return { luau = { aliases = { std = "./s", ["my-lib"] = "./m" } } }'),
                         (["std", "my-lib"], None))

    def test_comments_whitespace_a_shebang_style_comment_and_separators(self):
        text = ('--!strict\n--[[ block\n  comment ]] --[==[ another ]==]\nreturn {\n\tluau = {\n\t\tlanguagemode = "strict";\n'
                '\t\taliases = { lute = "./l"; Batteries = \'./b\', },\n\t\tlint = { Foo = true, Bar = false, Baz = nil, n = -1.5e3 },\n'
                '\t},\n};\n')
        self.assertEqual(self.aliases(text), (["lute", "Batteries"], None))

    def test_aliases_directly_in_the_table_and_paths_are_read_too(self):
        self.assertEqual(self.aliases('return { aliases = { a = "x" }, luau = { paths = { b = "y" } } }'),
                         (["a", "b"], None))

    def test_strings_with_escapes_and_long_strings(self):
        text = ('return { luau = { aliases = { ["s\\116d"] = "a\\n\\x41\\"", ["\\\\x"] = [[long\ntext]], ["q\\\'"] = [==[a]]b]==],'
                ' [ [[l]] ] = "k" } } }')
        names, problem = self.aliases(text)
        self.assertIsNone(problem)
        self.assertEqual(names, ["std", "\\x", "q'", "l"])
        for escape in ("n", "t", "r", "a", "b", "f", "v"):
            self.assertEqual(self.aliases('return { luau = { aliases = { ["\\%s"] = "x" } } }' % escape)[1], None, escape)

    def test_a_long_string_loses_only_its_first_newline(self):
        tokens = kit.luau_tokens("[[\nabc]]")
        self.assertEqual(tokens, [("string", "abc")])

    def test_positional_values_and_nested_tables_are_read(self):
        data, end = kit.luau_table(kit.luau_tokens('{ "a", { b = 1 }, c = { 2, 3 } }'), 0)
        self.assertEqual(data, {1: "a", 2: {"b": "1"}, "c": {1: "2", 2: "3"}})
        self.assertEqual(end, len(kit.luau_tokens('{ "a", { b = 1 }, c = { 2, 3 } }')))

    def test_anything_beyond_literals_cannot_be_validated(self):
        for text in ("local aliases = {}\nreturn { luau = { aliases = aliases } }",
                     "return { luau = { aliases = { std = require('x') } } }",
                     'return { luau = { aliases = { std = "a" .. "b" } } }',
                     "return { luau = { aliases = { [x] = 'y' } } }",
                     "return { luau = { aliases = { [1] = 'y' } } }",
                     'return { luau = { aliases = { ["\\q"] = "y" } } }',
                     "return { luau = { aliases = { std = ",
                     "return { luau = { aliases = { std = 'x' }",
                     "return",
                     "return {} extra",
                     "return {} {}",
                     "return { luau = { aliases = { std = 'x' } } } ; ;",
                     "return { @ }",
                     "return { luau = 'x',, }"):
            names, problem = self.aliases(text)
            self.assertEqual(names, [], text)
            self.assertIn("cannot read its aliases", problem, text)

    def test_a_missing_field_separator_is_refused_as_neoc_does(self):
        # neoc: Expected ',' after table constructor element
        for text in ('return { luau = { aliases = { std = "./s" lute = "./l" } } }',
                     'return { luau = { aliases = { std = "./s" ["lute"] = "./l" } } }',
                     'return { luau = { aliases = { "a" "b" } } }',
                     'return { luau = { aliases = { a = { b = "c" } d = "e" } } }',
                     'return { aliases = { std = "./s" } luau = {} }'):
            names, problem = self.aliases(text)
            self.assertEqual(names, [], text)
            self.assertIn("cannot read its aliases", problem, text)
            self.assertIn("separator", problem, text)

    def test_the_last_field_needs_no_separator(self):
        self.assertEqual(self.aliases('return { luau = { aliases = { std = "./s", lute = "./l" } } }'),
                         (["std", "lute"], None))
        self.assertEqual(self.aliases('return { luau = { aliases = { std = "./s"; lute = "./l"; } } }'),
                         (["std", "lute"], None))

    def test_a_trailing_semicolon_is_allowed(self):
        self.assertEqual(self.aliases("return { aliases = { std = 'x' } };"), (["std"], None))

    def test_an_alias_table_that_is_not_a_table_is_refused(self):
        self.assertEqual(self.aliases("return { aliases = 'x' }"), ([], 'has a "aliases" that is not a table'))
        self.assertEqual(self.aliases("return { luau = 'x' }"), ([], None))

    def test_a_file_that_cannot_be_decoded_is_refused(self):
        names, problem = self.aliases(b"\xff\xfe")
        self.assertEqual(names, [])
        self.assertIn("cannot read its aliases", problem)


class BuiltinGrants(Isolated):
    """`builtin_grant` asks neoc: with a stand-in here, with the real one in Resolver below."""

    def neoc(self):
        folder = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(folder, ignore_errors=True))
        script = folder / "neoc"
        script.write_text(
            '#!/bin/sh\n[ -z "$NEOC_ALLOW" ] || exit 0\ncase "$*" in\n'
            '  *\'"@lute/process"\'*) echo \'  x require: permission denied for module\' >&2; '
            'echo \'"@lute/process"\' >&2; exit 1;;\n'
            '  *\'"@std/json"\'*) exit 0;;\n'
            '  *\'"@batteries/glob"\'*) echo \'require: permission denied for module "@lute/fs"\' >&2; exit 1;;\n'
            '  *) echo "runtime error: not a valid alias" >&2; exit 1;;\nesac\n')
        script.chmod(0o755)
        return script

    def test_neoc_refusing_for_want_of_a_grant_says_it_is_a_built_in_module(self):
        self.patch(kit, "NEOC", str(self.neoc()))
        os.environ["NEOC_ALLOW"] = "@lute/process"   # a person's own environment must not change the answer
        self.assertEqual(kit.builtin_grant("@lute/process"), "grantable")

    def test_the_probe_runs_in_a_folder_with_an_empty_neoc_json_that_stops_the_upward_lookup(self):
        seen = Path(tempfile.mkdtemp(prefix="neoc-kit-test-")) / "seen"
        self.addCleanup(lambda: shutil.rmtree(seen.parent, ignore_errors=True))
        script = seen.parent / "neoc"
        script.write_text(f'#!/bin/sh\ncat neoc.json > "{seen}"\nexit 0\n')
        script.chmod(0o755)
        self.patch(kit, "NEOC", str(script))
        self.assertEqual(kit.builtin_grant("@lute/fs"), "library")
        self.assertEqual(json.loads(seen.read_text()), {})

    def test_a_module_of_lutes_library_is_not_a_grant_and_any_other_is_unknown(self):
        self.patch(kit, "NEOC", str(self.neoc()))
        self.assertEqual(kit.builtin_grant("@std/json"), "library")
        self.assertEqual(kit.builtin_grant("@batteries/glob"), "library")
        self.assertEqual(kit.builtin_grant("@simd_json"), "unknown")
        self.assertEqual(kit.builtin_grant("@lute/nope"), "unknown")

    def test_what_is_not_a_require_path_is_unknown_without_asking(self):
        self.patch(kit, "NEOC", "/nonexistent/neoc")
        for grant in ("@", "@a b", '@x"); os.exit(1) --', "@a//b", "@a/"):
            self.assertEqual(kit.builtin_grant(grant), "unknown", grant)

    def test_a_neoc_that_cannot_be_run_is_a_refusal_naming_why(self):
        self.patch(kit, "NEOC", "/nonexistent/neoc")
        with self.assertRaises(kit.Drift) as raised:
            kit.builtin_grant("@lute/process")
        self.assertIn("cannot ask /nonexistent/neoc", str(raised.exception))
        self.patch(kit.subprocess, "run", side_effect=subprocess.TimeoutExpired("neoc", 60))
        with self.assertRaises(kit.Drift):
            kit.builtin_grant("@lute/process")


class Pinning(Isolated):
    """What the kit pins neoc-module to: a release's published tag, a dev build's commit (which must be pushed)."""

    COMMIT = "3f2a9c0de1b24a5f6789abcdef0123456789abcd"

    def kit_of(self, version, commit=None):
        commit = self.COMMIT if commit is None else commit
        os.environ["NEOC_KIT_VERSION"] = version
        out = f"neoc {version}\ncommit: {commit or 'unknown'}\nmodule ABI: neoc-module/1 luau/740 mlua/0.12.2\n"
        done = SimpleNamespace(stdout=out)
        with mock.patch.object(kit.subprocess, "run", return_value=done):
            return kit.Kit()

    def test_a_release_kit_pins_the_published_tag_not_the_commit(self):
        k = self.kit_of("0.3.0")
        self.assertEqual(k.pin(), f'neoc-module = {{ git = "{kit.NEOC_REPO}", tag = "v0.3.0" }}')
        self.assertEqual(k.advice("neoc-module-spec"),
                         f'neoc-module-spec = {{ git = "{kit.NEOC_REPO}", tag = "v0.3.0" }}')
        self.assertNotIn(self.COMMIT, k.advice())

    def test_a_prerelease_is_a_release_with_its_own_tag(self):
        self.assertIn('tag = "v0.3.0-rc.1"', self.kit_of("0.3.0-rc.1").pin())

    def test_a_dev_kit_pins_its_commit_and_says_it_must_be_pushed_first(self):
        for version in ("dev", "edge", "pr-34"):
            k = self.kit_of(version)
            self.assertEqual(k.pin(), f'neoc-module = {{ git = "{kit.NEOC_REPO}", rev = "{self.COMMIT}" }}')
            self.assertIn(f'rev = "{self.COMMIT}"', k.advice())
            self.assertIn("push that commit", k.advice())

    def test_a_dev_kit_with_no_commit_says_where_the_pin_comes_from(self):
        k = self.kit_of("dev", commit="")
        self.assertIn("NeoC commit this kit was built from", k.advice())
        self.assertNotIn("push that commit", k.advice())

    def test_a_missing_pin_is_reported_with_the_advice(self):
        for version, wanted in (("0.3.0", 'tag = "v0.3.0" }'), ("edge", "push that commit")):
            problems, notes = [], []
            kit.check_neoc_pin(self.kit_of(version), "Cargo.lock", {}, "neoc-module", problems, notes, True)
            self.assertIn(wanted, problems[0])


class Doctor(Isolated):
    def doctor(self, kit_toml, strict=False):
        cfg = Module(self, kit_toml).config()
        self.patch(kit, "kit", return_value=STUB)
        self.patch(kit, "builtin_grant",
                   side_effect=lambda grant: "grantable" if grant in ("@lute/process", "@neoc/fs") else "unknown")
        with contextlib.redirect_stdout(io.StringIO()) as out, contextlib.redirect_stderr(io.StringIO()):
            with mock.patch.object(kit, "check_pins") as pins, mock.patch.object(kit, "check_template",
                                                                                 return_value=[]) as template:
                try:
                    return kit.doctor(cfg, strict), pins, template, out.getvalue()
                except kit.Drift as drift:
                    return drift, pins, template, out.getvalue()

    def test_a_reserved_name_refuses_before_anything_else_is_checked(self):
        for strict in (False, True):
            drift, pins, _, _ = self.doctor(MODULE.format(name="lute", extra=""), strict)
            self.assertIsInstance(drift, kit.Drift)
            self.assertIn("1 name(s) refused", str(drift))
            self.assertIn("reserved namespace @lute", str(drift))
            pins.assert_not_called()

    def test_an_at_grant_that_is_not_a_built_in_refuses_without_strict(self):
        drift, _, _, _ = self.doctor(MODULE.format(name="simd_json", extra="") + '[bench]\nallow = ["@simd_json"]\n')
        self.assertIsInstance(drift, kit.Drift)
        self.assertIn("never an alias", str(drift))

    def test_a_built_in_grant_is_accepted(self):
        code, pins, template, out = self.doctor(MODULE.format(name="simd_json", extra="")
                                                + '[bench]\nallow = ["@lute/process"]\n')
        self.assertEqual(code, 0)
        pins.assert_called_once()
        template.assert_called_once()
        self.assertIn("names: none reserved", out)
        self.assertIn("DRY: every rule holds", out)

    def test_dry_findings_warn_and_with_strict_refuse(self):
        cfg = Module(self, MODULE.format(name="m", extra="")).config()
        self.patch(kit, "kit", return_value=STUB)
        self.patch(kit, "check_pins")
        self.patch(kit, "check_template", return_value=[("layout", "README.md is missing")])
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(kit.doctor(cfg, False), 0)
            with self.assertRaises(kit.Drift) as raised:
                kit.doctor(cfg, True)
        self.assertIn("[layout] README.md is missing", err.getvalue())
        self.assertIn("1 DRY rule finding(s)", str(raised.exception))

    def test_main_exits_2_on_a_reserved_name(self):
        module = Module(self, MODULE.format(name="std", extra=""))
        self.patch(kit, "kit", return_value=STUB)
        self.patch(kit.sys, "argv", ["neoc-kit", "--config", str(module.dir / "kit.toml"), "doctor"])
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            code = kit.main()
        self.assertEqual(code, 2)
        self.assertIn("reserved namespace @std", err.getvalue())


class LuteBinary(Isolated):
    def setUp(self):
        super().setUp()
        self.module = Module(self, MODULE.format(name="m", extra="") + LUTE_REFERENCE.format(extra=""),
                             {"bench/bench.lute.luau": "-- lute side\n"})
        self.cfg = self.module.config()
        self.ref = self.cfg.references[0]
        self.lute = program(self.module.root / "lute", "1.0.0")

    def test_no_lute_named_is_a_clear_refusal(self):
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_binary(self.cfg, self.ref)
        self.assertIn("set LUTE=/path/to/lute", str(raised.exception))
        self.assertIn('lute = "path"', str(raised.exception))

    def test_the_environment_names_the_binary(self):
        os.environ["LUTE"] = str(self.lute)
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), str(self.lute.resolve()))

    def test_kit_toml_names_the_binary_relative_to_itself_and_the_environment_wins(self):
        other = program(self.module.root / "other-lute", "1.0.0")
        self.cfg.bench["lute"] = "../lute"
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), str(self.lute.resolve()))
        self.ref["lute"] = "../other-lute"
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), str(other.resolve()))
        os.environ["LUTE"] = str(self.lute)
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), str(self.lute.resolve()))

    def test_a_missing_file_is_refused_naming_where_it_came_from(self):
        os.environ["LUTE"] = str(self.module.root / "nowhere")
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_binary(self.cfg, self.ref)
        self.assertIn("LUTE names", str(raised.exception))
        self.assertIn("not an executable file", str(raised.exception))
        del os.environ["LUTE"]
        self.cfg.bench["lute"] = "nowhere"
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_binary(self.cfg, self.ref)
        self.assertIn("lute in kit.toml names", str(raised.exception))

    def test_a_file_that_is_not_executable_is_refused(self):
        self.lute.chmod(0o644)
        os.environ["LUTE"] = str(self.lute)
        with self.assertRaises(kit.Drift):
            kit.lute_binary(self.cfg, self.ref)

    def test_only_the_pinned_release_is_accepted(self):
        for version in ("0.9.0", "1.0.1", ""):
            kit._LUTE_VERSIONS.clear()
            program(self.lute, version)
            os.environ["LUTE"] = str(self.lute)
            with self.assertRaises(kit.Drift) as raised:
                kit.lute_binary(self.cfg, self.ref)
            self.assertIn(f"not the pinned Lute {kit.LUTE_VERSION}", str(raised.exception))

    def test_a_binary_that_fails_its_version_is_refused(self):
        program(self.lute, "1.0.0", exit_code=3)
        os.environ["LUTE"] = str(self.lute)
        with self.assertRaises(kit.Drift):
            kit.lute_binary(self.cfg, self.ref)

    def test_a_binary_that_cannot_be_run_is_refused(self):
        os.environ["LUTE"] = str(self.lute)
        self.patch(kit.subprocess, "run", side_effect=OSError("exec format error"))
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_binary(self.cfg, self.ref)
        self.assertIn("reports 'no version'", str(raised.exception))

    def test_the_published_arm64_binaries_are_refused_for_benchmarking_naming_the_remedy(self):
        os.environ["LUTE"] = str(self.lute)
        digest = hashlib.sha256(self.lute.read_bytes()).hexdigest()
        self.patch(kit, "LUTE_UNOPTIMISED", {digest: "macos-aarch64"})
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_binary(self.cfg, self.ref)
        text = str(raised.exception)
        self.assertIn("published macos-aarch64 binary", text)
        self.assertIn("unoptimised", text)
        self.assertIn(".issues/lute/the-arm64-release-binary-is-unoptimised.md", text)
        self.assertIn("crates/neoc/benchmarks/lute/Dockerfile", text)
        self.assertIn("from its tag as a release", text)
        # running a script is not benchmarking: `kit lute` takes it
        self.assertEqual(kit.lute_binary(self.cfg, self.ref, benchmarking=False), str(self.lute.resolve()))

    def test_the_pinned_arm64_digests_are_the_ones_scripts_lute_sh_pins(self):
        pinned = CHECKOUT / "scripts" / "lute.sh"
        if not pinned.is_file():
            self.skipTest("scripts/lute.sh is not in this checkout (local PR 13)")
        text = pinned.read_text()
        for platform, digest in ((v, k) for k, v in kit.LUTE_UNOPTIMISED.items()):
            block = re.search(rf"{platform}\)\n\s+sha=\w+\n\s+binsha=(\w+)", text)
            self.assertIsNotNone(block, platform)
            self.assertEqual(block[1], digest, platform)

    def test_a_good_binary_is_checked_once(self):
        os.environ["LUTE"] = str(self.lute)
        self.assertEqual(kit.lute_binary(self.cfg, self.ref), kit.lute_binary(self.cfg, self.ref))
        self.assertEqual(len(kit._LUTE_DIGESTS), 1)

    def test_the_script_defaults_to_the_bench_scripts_name_and_must_exist(self):
        self.assertEqual(kit.lute_script_name(self.cfg, self.ref), "bench.lute.luau")
        self.assertEqual(kit.lute_script(self.cfg, self.ref), "bench.lute.luau")
        self.ref["script"] = "other.luau"
        with self.assertRaises(kit.Drift) as raised:
            kit.lute_script(self.cfg, self.ref)
        self.assertIn("other.luau", str(raised.exception))
        self.assertIn("@std, @batteries, @lute/*", str(raised.exception))
        self.assertIn("process.args", str(raised.exception))

    def test_a_script_in_a_folder_keeps_its_folder_in_the_default(self):
        self.cfg.script = "cases/bench.lua"
        self.assertEqual(kit.lute_script_name(self.cfg, self.ref), "cases/bench.lute.luau")
        self.ref["script"] = "elsewhere/x.luau"
        self.assertEqual(kit.lute_script_name(self.cfg, self.ref), "elsewhere/x.luau")

    def test_a_lute_reference_needs_no_environment_and_an_unknown_kind_lists_the_kinds(self):
        self.assertEqual(kit.build_reference(self.cfg, self.ref), {})
        with self.assertRaises(SystemExit) as raised:
            kit.build_reference(self.cfg, dict(name="x", kind="go"))
        self.assertIn("openresty, lua, lute", str(raised.exception))

    def test_the_other_kinds_get_their_environment(self):
        openresty = kit.build_reference(self.cfg, dict(name="cjson", kind="openresty"))
        self.assertEqual(sorted(openresty), ["LUA_CPATH", "LUA_PATH"])
        source = self.module.root / "lua-sources"
        source.mkdir()
        lua = kit.build_reference(self.cfg, dict(name="x", kind="lua", path="../lua-sources", lua_path=["?.lua"]))
        self.assertEqual(lua["LUA_PATH"], f"./?.lua;{source.resolve()}/?.lua;;")
        self.assertEqual(lua["LUA_CPATH"], ";;")

    def test_the_side_runs_the_script_on_lute_with_the_options_and_every_side_is_told_its_runtime(self):
        os.environ["LUTE"] = str(self.lute)
        sides = kit.commands(self.cfg, {"neoc": {}, "lute-json": {}}, ["only=op"])
        command, env = sides["lute-json"]
        self.assertEqual(command, [str(self.lute.resolve()), "run", "bench.lute.luau", "runtime=lute", "only=op"])
        self.assertEqual(env, {})
        neoc_command = sides["neoc"][0]
        self.assertEqual(neoc_command[:3], [kit.NEOC, "run", "--no-prompt"])
        self.assertEqual(neoc_command[-3:], ["bench.lua", "runtime=neoc", "only=op"])

    def test_an_openresty_reference_runs_on_luajit_told_its_runtime(self):
        module = Module(self, MODULE.format(name="m", extra="") + '[[reference]]\nname = "cjson"\nkind = "openresty"\n')
        cfg = module.config()
        command, _ = kit.commands(cfg, {"neoc": {}, "cjson": kit.build_reference(cfg, cfg.references[0])}, [])["cjson"]
        self.assertEqual(command, [kit.LUAJIT, "bench.lua", "runtime=luajit"])

    def test_the_bench_allow_list_reaches_the_neoc_side(self):
        module = Module(self, MODULE.format(name="m", extra="") + '[bench]\nallow = ["@lute/fs", "@neoc/fs"]\n')
        cfg = module.config()
        command, _ = kit.commands(cfg, {"neoc": {}}, [])["neoc"]
        self.assertEqual(command[command.index("--allow") + 1], "m,@neoc/time,@lute/fs,@neoc/fs")

    def test_build_refuses_a_missing_lute_before_building_the_module(self):
        built = self.patch(kit, "build_module")
        with self.assertRaises(kit.Drift):
            kit.build(self.cfg)
        built.assert_not_called()

    def test_build_builds_the_module_and_every_reference_or_the_ones_named(self):
        os.environ["LUTE"] = str(self.lute)
        self.patch(kit, "build_module", return_value={"LUA_CPATH": "x"})
        self.assertEqual(kit.build(self.cfg), {"neoc": {"LUA_CPATH": "x"}, "lute-json": {}})
        self.assertEqual(kit.build(self.cfg, only={"neoc"}), {"neoc": {"LUA_CPATH": "x"}})

    def test_a_reference_that_is_not_measured_is_not_built_and_needs_no_lute(self):
        os.environ["KIT_LUTE_NOT_MEASURED"] = "no optimised Lute here"
        self.patch(kit, "build_module", return_value={})
        self.assertEqual(kit.build(self.cfg), {"neoc": {}})
        self.assertEqual(kit.not_measured(self.cfg), {"lute-json": "no optimised Lute here"})
        with self.assertRaises(SystemExit) as raised:
            kit.build(self.cfg, only={"lute-json"})
        self.assertIn("NOT MEASURED", str(raised.exception))
        self.assertIn("--side neoc", str(raised.exception))
        self.assertEqual(kit.build(self.cfg, only={"neoc"}), {"neoc": {}})

    def test_nothing_is_not_measured_unless_the_reason_is_given(self):
        self.assertIsNone(kit.lute_not_measured())
        os.environ["KIT_LUTE_NOT_MEASURED"] = "  "
        self.assertEqual(kit.not_measured(self.cfg), {})
        os.environ["KIT_LUTE_NOT_MEASURED"] = " why "
        self.assertEqual(kit.lute_not_measured(), "why")


class Staging(Isolated):
    def test_the_harness_is_put_beside_every_script_and_at_the_root(self):
        module = Module(self, MODULE.format(name="m", extra="") + "[bench]\nscript = \"cases/bench.lua\"\n"
                        + LUTE_REFERENCE.format(extra='script = "lute/run.luau"') + LUTE_REFERENCE.replace(
                            "lute-json", "other").format(extra=""),
                        {"bench/cases/bench.lua": "-- neoc\n", "bench/lute/run.luau": "-- lute\n",
                         "bench/cases/bench.lute.luau": "-- other\n", "bench/out/old": "ignored"})
        self.patch(kit, "KIT", HERE)
        self.patch(kit, "CACHE", module.root / "cache")
        folder = kit.stage(module.config())
        for beside in (folder, folder / "cases", folder / "lute"):
            self.assertEqual((beside / "harness.lua").read_text(), (HERE / "harness.lua").read_text(), beside)
        self.assertTrue((folder / "cases" / "bench.lute.luau").is_file())
        self.assertFalse((folder / "out").exists())

    def staged(self, bench, reference, env=None):
        module = Module(self, MODULE.format(name="m", extra="") + f'[bench]\nscript = "{bench}"\n'
                        + LUTE_REFERENCE.format(extra=reference),
                        {"bench/cases/bench.lua": "-- neoc\n", "fixtures/bench.lute.luau": "-- lute\n"})
        self.patch(kit, "KIT", HERE)
        self.patch(kit, "CACHE", module.root / "cache")
        os.environ.update(env or {})
        return module, module.config()

    def test_a_script_outside_the_scratch_folder_is_refused_and_nothing_is_written_beside_it(self):
        # `cache/run/../../fixtures` is the module's own fixtures folder: the harness must not land beside the original
        module, cfg = self.staged("cases/bench.lua", 'script = "../../fixtures/bench.lute.luau"')
        with self.assertRaises(kit.Drift) as raised:
            kit.stage(cfg)
        self.assertIn("outside the scratch folder", str(raised.exception))
        self.assertIn("../../fixtures/bench.lute.luau", str(raised.exception))
        self.assertFalse((module.root / "fixtures" / "harness.lua").exists())
        module, cfg = self.staged("../../fixtures/bench.lua", "")
        with self.assertRaises(kit.Drift):
            kit.stage(cfg)
        self.assertFalse((module.root / "fixtures" / "harness.lua").exists())

    def test_a_reference_that_is_not_measured_is_not_staged(self):
        module, cfg = self.staged("cases/bench.lua", 'script = "../../fixtures/bench.lute.luau"',
                                  {"KIT_LUTE_NOT_MEASURED": "no Lute here"})
        folder = kit.stage(cfg)
        self.assertTrue((folder / "cases" / "harness.lua").is_file())
        self.assertFalse((module.root / "fixtures" / "harness.lua").exists())

    def test_a_second_run_starts_from_a_fresh_folder(self):
        module = Module(self, MODULE.format(name="m", extra=""), {"bench/bench.lua": "-- neoc\n"})
        self.patch(kit, "KIT", HERE)
        self.patch(kit, "CACHE", module.root / "cache")
        (kit.stage(module.config()) / "left-over").write_text("x")
        self.assertFalse((kit.stage(module.config()) / "left-over").exists())


class OperationOutcomes(unittest.TestCase):
    """`reference_state` and `judge`, on the trials the harness printed."""

    @staticmethod
    def trial(time=None, check=None, error=None, unsupported=()):
        return {"time": time or {}, "check": check or {}, "error": error or {}, "unsupported": set(unsupported)}

    def test_what_a_reference_did_across_the_trials(self):
        timed = self.trial(time={"op": 1.0})
        self.assertEqual(kit.reference_state([timed, timed], "op"), ("timed", None))
        self.assertEqual(kit.reference_state([timed, self.trial(error={"op": "boom"})], "op"), ("raised", "boom"))
        self.assertEqual(kit.reference_state([self.trial(unsupported=["op"])] * 2, "op"), ("not provided", None))
        self.assertEqual(kit.reference_state([self.trial(time={"other": 1.0})] * 2, "op"), ("not provided", None))
        state, message = kit.reference_state([timed, self.trial()], "op")
        self.assertEqual(state, "raised")
        self.assertIn("some trials and not in others", message)

    def test_parsing_reads_the_four_kinds_of_line_and_ignores_the_rest(self):
        out = "time a 0.5\ncheck a x done\nunsupported b\nerror c boom\nsomething else\ndone\n"
        self.assertEqual(kit.parse(out), {"time": {"a": 0.5}, "check": {"a": "x done"}, "unsupported": {"b"},
                                          "error": {"c": "boom"}})
        self.assertEqual(kit.parse(""), {"time": {}, "check": {}, "unsupported": set(), "error": {}})

    def judge(self, ours, theirs, gated=True, warn=None, check=("a", "a")):
        neoc = [self.trial(time={"op": ours}, check={"op": check[0]})] * 2
        ref = [theirs if isinstance(theirs, dict) else self.trial(time={"op": theirs}, check={"op": check[1]})] * 2
        return kit.judge("op", {"name": "r"}, neoc, ref, gated, 1.5, warn)

    def test_a_reference_that_does_not_offer_the_operation_does_not_gate_it(self):
        entry, result, ref_us, ratio, problem = self.judge(1.0, self.trial(unsupported=["op"]))
        self.assertEqual((entry["gated"], entry["provided"], result, problem), (False, False, "n/a: not provided", None))
        self.assertEqual((ref_us, ratio), ("–", "–"))

    def test_a_gated_reference_that_raises_fails(self):
        entry, result, _, _, problem = self.judge(1.0, self.trial(error={"op": "x" * 100}))
        self.assertEqual(problem, "fail")
        self.assertEqual(result, "FAIL: raised `" + "x" * 60 + "`")
        self.assertEqual((entry["gated"], entry["error"], entry["provided"]), (True, "x" * 100, True))

    def test_an_ungated_reference_that_raises_is_reported_and_passes(self):
        entry, result, _, _, problem = self.judge(1.0, self.trial(error={"op": "boom"}), gated=False)
        self.assertEqual((problem, result), (None, "not gated: raised `boom`"))
        self.assertFalse(entry["gated"])

    def test_timed_operations_are_judged_by_ratio_and_result(self):
        self.assertEqual(self.judge(1.0, 1.0)[4], None)
        self.assertEqual(self.judge(1.0, 1.0)[1], "pass")
        self.assertEqual(self.judge(1.0, 1.0, gated=False)[1], "pass (not gated)")
        entry, result, ref_us, ratio, problem = self.judge(1.3, 1.0, warn=1.1)
        self.assertEqual((problem, result, ratio, ref_us), ("warn", "WARN: slower than 1.1×", "1.300", "1000000.0"))
        self.assertTrue(entry["warned"])
        self.assertEqual(self.judge(1.3, 1.0, gated=False, warn=1.1)[1], "pass (not gated)")
        self.assertEqual(self.judge(2.0, 1.0)[1:2] + self.judge(2.0, 1.0)[4:], ("FAIL: slower than 1.5×", "fail"))
        self.assertEqual(self.judge(2.0, 1.0, gated=False)[1], "not gated: slower than 1.5×")
        entry, result, _, _, problem = self.judge(1.0, 1.0, check=("mine", "theirs" * 100))
        self.assertEqual((result, problem, entry["same_result"]), ("FAIL: results differ", "fail", False))
        self.assertEqual(len(entry["their_check"]), 200)

    def test_the_operations_a_report_has_no_ratio_for_are_listed(self):
        cfg = SimpleNamespace(references=[{"name": "a"}, {"name": "b", "gate": ["y"]}, {"name": "c", "gate": []}])
        report = {"operations": {"x": {"a": {"ratio": 1.0}, "b": {}, "c": {}},
                                 "y": {"a": {}, "b": {"result": "n/a"}, "c": {}}}}
        self.assertEqual(kit.no_ratio(cfg, report), ["y against a", "y against b"])


class FakeRuntimes(Isolated):
    """The stand-ins `environment` and a constrained bench need: lscpu, taskset, prlimit and a LuaJIT that reports."""

    def bin(self, root, **programs):
        folder = root / "bin"
        folder.mkdir(exist_ok=True)
        for name, text in programs.items():
            (folder / name).write_text("#!/bin/sh\n" + text)
            (folder / name).chmod(0o755)
        os.environ["PATH"] = f"{folder}:{os.environ['PATH']}"
        return folder

    def linux(self, root):
        self.patch(kit.os, "sched_getaffinity", create=True, side_effect=lambda pid: {0, 1, 2})
        self.bin(root, lscpu='echo "Vendor ID: GenuineIntel"\necho "Model name:   Test CPU @ 3GHz"\necho "no colon"[0]\n',
                 taskset='shift 2\nexec "$@"\n',
                 prlimit='while [ "$1" != "--" ]; do shift; done\nshift\nexec "$@"\n')


class Environment(FakeRuntimes):
    def test_the_environment_describes_the_machine_neoc_luajit_and_lute(self):
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        self.linux(root)
        self.patch(kit, "NEOC", str(runtime(root / "neoc", "", version="neoc 9.9.9")))
        self.patch(kit, "LUAJIT", str(runtime(root / "luajit", "", version="LuaJIT 2.1")))
        env = kit.environment(dict(pinned_cpu=2, data_limit=5), "Lute 1.0.0")
        self.assertEqual(env["cpu"], "GenuineIntel Test CPU @ 3GHz")
        self.assertEqual((env["neoc"], env["luajit"], env["lute"]), ("neoc 9.9.9", "LuaJIT 2.1", "Lute 1.0.0"))
        self.assertEqual((env["visible_cpus"], env["pinned_cpu"], env["data_limit"]), (3, 2, 5))
        self.assertEqual(env["arch"], kit.platform.machine())
        self.assertIsInstance(env["docker_desktop"], bool)
        for key in ("cgroup_cpu_max", "cgroup_cpuset", "cgroup_memory_max", "kernel"):
            self.assertIn(key, env)

    def test_a_machine_that_names_no_cpu_model_is_known_by_its_architecture(self):
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        self.linux(root)
        self.bin(root, lscpu="echo nothing useful\n")
        self.patch(kit, "NEOC", str(runtime(root / "neoc", "", version="neoc")))
        self.patch(kit, "LUAJIT", str(root / "no-luajit"))
        env = kit.environment(dict(pinned_cpu=None, data_limit=None))
        self.assertEqual(env["cpu"], kit.platform.machine())
        self.assertIsNone(env["luajit"])
        self.assertIsNone(env["lute"])

    def test_a_version_is_the_commands_output_or_none(self):
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        tool = runtime(root / "tool", "", version="  tool 1.2  ")
        self.assertEqual(kit.version_of([str(tool), "-v"]), "tool 1.2")
        self.assertIsNone(kit.version_of([str(runtime(root / "silent", "", version=""))]))
        self.assertIsNone(kit.version_of([str(root / "missing"), "-v"]))


class LuteBench(FakeRuntimes):
    """`bench` against a Lute reference, with stand-ins for neoc and Lute that print the harness's lines."""

    def run_bench(self, neoc_out, lute_out, kit_toml_extra="", lute_version="1.0.0", constrained=False, bench="",
                  files=None, github=False, reference=LUTE_REFERENCE, lute_script=None, neoc_script=None,
                  spec=False):
        module = Module(self, MODULE.format(name="m", extra="") + "[bench]\nmax_ratio = 1.5\nwarn_ratio = 1.1\ntrials = 2\n"
                        + bench + reference.format(extra=kit_toml_extra),
                        {"bench/bench.lua": "-- neoc side\n", "bench/bench.lute.luau": "-- lute side\n", **(files or {})})
        self.module = module
        cfg = module.config()
        self.neoc_calls, self.lute_calls = module.root / "neoc.calls", module.root / "lute.calls"
        neoc = runtime(module.root / "neoc", neoc_out, version="neoc 0.0.0", record=self.neoc_calls)
        lute = runtime(module.root / "lute", lute_out, version=lute_version, record=self.lute_calls)
        if neoc_script:
            neoc.write_text(neoc_script)   # a different program in the same executable file
        if lute_script:
            lute.write_text(lute_script)   # a different program in the same executable file
        os.environ["LUTE"] = str(lute)
        if github:
            os.environ["GITHUB_ACTIONS"] = "true"
            os.environ["GITHUB_STEP_SUMMARY"] = str(module.root / "summary.md")
        self.linux(module.root)
        self.patch(kit, "NEOC", str(neoc))
        self.patch(kit, "LUAJIT", str(runtime(module.root / "luajit", finished(""), version="LuaJIT 2.1", record=module.root / "luajit.calls")))
        self.patch(kit, "CACHE", module.root / "cache")
        self.patch(kit, "KIT", HERE)
        self.patch(kit, "kit", return_value=STUB)
        self.patch(kit, "build_module", return_value={})
        args = SimpleNamespace(unconstrained=not constrained, trials=2, cpu=None, memory=1 << 30,
                               no_bench=False, coverage=False)
        # `spec` runs the real bench, then the module's cucumber spec (cargo, here a recorded stand-in)
        self.cargo_calls = []
        real_run = subprocess.run

        def run(command, **kwargs):
            if command[0] != "cargo":
                return real_run(command, **kwargs)
            self.cargo_calls.append((command, kwargs))
            return SimpleNamespace(returncode=0)

        with contextlib.redirect_stdout(io.StringIO()) as out, contextlib.redirect_stderr(io.StringIO()) as err, \
                mock.patch.object(kit.subprocess, "run", side_effect=run):
            code = kit.spec(cfg, args) if spec else kit.bench(cfg, args)
        report = json.loads((cfg.out / "bench.json").read_text())
        return code, report, out.getvalue(), err.getvalue()

    def entry(self, report, operation="op"):
        return report["operations"][operation]["lute-json"]

    def test_a_module_as_fast_as_lute_passes(self):
        code, report, table, _ = self.run_bench(lines(op=(0.002, "same")), lines(op=(0.002, "same")))
        self.assertEqual(code, 0)
        self.assertEqual(self.entry(report)["result"], "pass")
        self.assertEqual(report["environment"]["lute"], "1.0.0")
        self.assertEqual(report["not_measured"], {})
        self.assertIn("| op | lute-json |", table)
        self.assertIn("Lute 1.0.0", table)
        self.assertNotIn("NOT MEASURED", table)

    def test_a_module_slower_than_the_warning_ratio_warns_and_passes(self):
        code, report, _, err = self.run_bench(lines(op=(0.0013, "same")), lines(op=(0.001, "same")))
        self.assertEqual(code, 0)
        self.assertTrue(self.entry(report)["warned"])
        self.assertIn("warning: op against lute-json: 1.300× its time", err)

    def test_warnings_are_annotations_and_the_table_goes_to_the_step_summary_in_github_actions(self):
        code, _, out, _ = self.run_bench(lines(op=(0.0013, "same")), lines(op=(0.001, "same")), github=True)
        self.assertEqual(code, 0)
        self.assertIn("::warning title=neoc module kit bench::op against lute-json", out)
        self.assertIn("| op | lute-json |", (self.module.root / "summary.md").read_text())

    def test_a_module_slower_than_max_ratio_fails(self):
        code, report, _, _ = self.run_bench(lines(op=(0.002, "same")), lines(op=(0.001, "same")))
        self.assertEqual(code, 1)
        self.assertEqual(self.entry(report)["result"], "FAIL: slower than 1.5×")

    def test_a_result_that_differs_from_lutes_fails(self):
        code, report, _, _ = self.run_bench(lines(op=(0.001, "mine")), lines(op=(0.001, "lutes")))
        self.assertEqual(code, 1)
        self.assertEqual(self.entry(report)["result"], "FAIL: results differ")

    def test_an_ungated_operation_is_reported_but_never_fails(self):
        code, report, _, _ = self.run_bench(lines(op=(0.002, "same")), lines(op=(0.001, "same")), "gate = []")
        self.assertEqual(code, 0)
        self.assertEqual(self.entry(report)["result"], "not gated: slower than 1.5×")

    def test_a_gated_operation_that_raises_on_lute_fails(self):
        code, report, table, _ = self.run_bench(lines(op=(0.001, "same")), finished("error op attempt to call a nil value"))
        self.assertEqual(code, 1)
        entry = self.entry(report)
        self.assertEqual(entry["result"], "FAIL: raised `attempt to call a nil value`")
        self.assertEqual((entry["gated"], entry["error"]), (True, "attempt to call a nil value"))
        self.assertIn("FAIL: raised", table)

    def test_an_ungated_operation_that_raises_on_lute_does_not_fail(self):
        code, report, _, _ = self.run_bench(lines(op=(0.001, "same")), finished("error op boom"), "gate = []")
        self.assertEqual(code, 0)
        self.assertEqual(self.entry(report)["result"], "not gated: raised `boom`")

    def test_an_operation_lute_reports_as_unsupported_is_not_gated(self):
        code, report, _, _ = self.run_bench(lines(op=(0.002, "same")), finished("unsupported op"))
        self.assertEqual(code, 0)
        entry = self.entry(report)
        self.assertEqual((entry["result"], entry["gated"], entry["provided"]), ("n/a: not provided", False, False))

    def test_an_operation_missing_from_the_lute_script_is_not_provided_and_the_others_still_run(self):
        code, report, table, _ = self.run_bench(lines(op=(0.002, "same"), other=(0.002, "same")),
                                                lines(other=(0.002, "same")))
        self.assertEqual(code, 0)
        self.assertEqual(self.entry(report)["result"], "n/a: not provided")
        self.assertFalse(self.entry(report)["gated"])
        self.assertEqual(self.entry(report, "other")["result"], "pass")
        self.assertIn("| op | lute-json |", table)
        self.assertNotIn("ratio", self.entry(report))

    def test_lute_references_that_are_not_measured_are_reported_as_such_and_never_as_a_pass(self):
        os.environ["KIT_LUTE_NOT_MEASURED"] = "Lute's arm64 binary is unoptimised"
        code, report, table, err = self.run_bench(lines(op=(0.002, "same")), "never run", github=True)
        self.assertEqual(code, 0)
        entry = self.entry(report)
        self.assertEqual((entry["measured"], entry["gated"]), (False, False))
        self.assertTrue(entry["result"].startswith("NOT MEASURED: Lute's arm64 binary is unoptimised"))
        self.assertNotIn("ratio", entry)
        self.assertEqual(report["not_measured"], {"lute-json": "Lute's arm64 binary is unoptimised"})
        self.assertIsNone(report["environment"]["lute"])
        self.assertTrue(table.startswith("> **NOT MEASURED: lute-json.** Lute's arm64 binary is unoptimised."))
        self.assertIn("| op | lute-json | 2000.0 | – | – | NOT MEASURED |", table)
        self.assertNotRegex(table, r"\| (pass|WARN|FAIL)")
        self.assertIn("reference lute-json NOT MEASURED", err)
        self.assertIn("::warning title=neoc module kit bench::reference lute-json NOT MEASURED", table)
        self.assertTrue((self.module.root / "summary.md").read_text().startswith("> **NOT MEASURED"))
        self.assertFalse(self.lute_calls.exists())   # the Lute side never ran

    def crashed(self, stdout="", stderr="uncaught error after a wait", code=0):
        """A stand-in Lute script that raises after a wait: Lute v1.0.0 prints the error and exits 0
        (.issues/lute/an-uncaught-error-after-a-wait-exits-0.md), and never reaches the harness's last line."""
        out = f"cat <<'EOF' | sed \"s/{NONCE}/$nonce/\"\n{stdout}\nEOF\n" if stdout else ""
        return (f'#!/bin/sh\ncase "$1" in --version|-v) echo "1.0.0"; exit 0;; esac\n{ECHO_NONCE}{out}'
                f'echo "{stderr}" >&2\nexit {code}\n')

    def bench_with_crashed_lute(self, **crash):
        """`bench` against a Lute stand-in that crashed after a wait (a missing fixture read after yielding)."""
        module = Module(self, MODULE.format(name="m", extra="") + "[bench]\nmax_ratio = 1.5\ntrials = 2\n"
                        + LUTE_REFERENCE.format(extra=""),
                        {"bench/bench.lua": "-- neoc side\n", "bench/bench.lute.luau": "-- lute side\n"})
        cfg = module.config()
        neoc = runtime(module.root / "neoc", lines(op=(0.002, "same")), version="neoc 0.0.0")
        lute = module.root / "lute"
        lute.write_text(self.crashed(**crash))
        lute.chmod(0o755)
        os.environ["LUTE"] = str(lute)
        self.linux(module.root)
        self.patch(kit, "NEOC", str(neoc))
        self.patch(kit, "CACHE", module.root / "cache")
        self.patch(kit, "KIT", HERE)
        self.patch(kit, "kit", return_value=STUB)
        self.patch(kit, "build_module", return_value={})
        args = SimpleNamespace(unconstrained=True, trials=2, cpu=None, memory=1 << 30)
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit) as raised:
                kit.bench(cfg, args)
        return str(raised.exception), cfg

    def test_a_lute_script_that_raises_after_a_wait_and_exits_0_fails_the_bench(self):
        # without a completion signal the crash left no rows, read as "not provided", and the gate passed
        message, cfg = self.bench_with_crashed_lute()
        self.assertIn("the lute-json side", message)
        self.assertIn("exited with 0 but did not finish", message)
        self.assertIn("uncaught error after a wait", message)
        self.assertFalse((cfg.out / "bench.json").exists())

    def test_a_lute_script_that_crashes_after_timing_some_operations_fails_the_bench(self):
        message, _ = self.bench_with_crashed_lute(stdout=lines(op=(0.002, "same")).removesuffix(f"\n{DONE} {NONCE}"))
        self.assertIn("did not finish", message)

    def test_a_side_that_wrote_to_stderr_has_not_finished_even_with_the_last_line(self):
        message, _ = self.bench_with_crashed_lute(stdout=lines(op=(0.002, "same")))
        self.assertIn("did not finish", message)
        self.assertIn("uncaught error after a wait", message)

    def test_a_side_that_exits_nonzero_is_refused_with_its_status(self):
        message, _ = self.bench_with_crashed_lute(code=3)
        self.assertIn("the lute-json side of the bench script exited with 3", message)

    def side(self, name, body):
        """A stand-in side in a folder of its own: it prints `body`, where NONCE is the `nonce=` argument it is given."""
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        side = root / name
        side.write_text(f'#!/bin/sh\n{ECHO_NONCE}cat <<\'EOF\' | sed "s/{NONCE}/$nonce/"\n{body}\nEOF\n')
        side.chmod(0o755)
        return side

    def test_a_side_that_prints_the_completion_record_and_nothing_to_stderr_has_finished(self):
        side = self.side("side", f"time op 0.1\ncheck op done\n{DONE} {NONCE}")
        # the output before the record is what the side measured; the record itself is not part of it
        self.assertEqual(kit.run_side("neoc", [str(side)]), "time op 0.1\ncheck op done\n")

    def test_the_kit_hands_every_run_its_own_nonce_after_the_other_arguments(self):
        side = self.side("side", "")
        seen = set()
        for _ in range(3):
            side.write_text(f'#!/bin/sh\n{ECHO_NONCE}echo "$@"\necho "{DONE} $nonce"\n')
            seen.add(kit.run_side("neoc", [str(side), "runtime=neoc", "only=op"]).strip())
        self.assertEqual(len(seen), 3)   # a fresh nonce for each run
        for printed in seen:
            self.assertRegex(printed, r"^runtime=neoc only=op nonce=[0-9a-f]{16}$")

    def test_a_line_that_says_done_is_not_the_completion_record(self):
        for body in ("time op 0.1\ncheck op done", "time op 0.1\ndone", f"time op 0.1\n{DONE}",
                     f"time op 0.1\n{DONE} not-the-nonce", f"time op 0.1\n{DONE} {NONCE} ",
                     f"time op 0.1\n x{DONE} {NONCE}", f"time op 0.1\n{DONE} {NONCE}x"):
            with self.assertRaises(SystemExit, msg=body) as raised:
                kit.run_side("neoc", [str(self.side("side", body))])
            self.assertIn("exited with 0 but did not finish", str(raised.exception), body)

    def test_a_side_that_prints_a_fake_record_without_the_right_nonce_has_not_finished(self):
        forged = self.side("forged", f"time op 0.1\ncheck op same\n{DONE} 0000000000000000\n{DONE}\ndone")
        with self.assertRaises(SystemExit) as raised:
            kit.run_side("neoc", [str(forged)])
        message = str(raised.exception)
        self.assertIn("the neoc side of the bench script exited with 0 but did not finish", message)
        self.assertIn(f"{DONE} <nonce>", message)

    def test_a_plain_done_line_before_the_completion_record_is_just_output(self):
        side = self.side("early", f"done\ntime op 0.1\ncheck op same\ndone\n{DONE} {NONCE}\ncleanup")
        printed = kit.run_side("neoc", [str(side)])
        self.assertEqual(printed, "done\ntime op 0.1\ncheck op same\ndone\n")
        self.assertEqual(kit.parse(printed), {"time": {"op": 0.1}, "check": {"op": "same"}, "unsupported": set(),
                                              "error": {}})

    def test_output_after_the_completion_record_is_incidental(self):
        # a benchmark that logs its cleanup after the harness has finished still finished
        cleaned = self.side("cleaned", f"time op 0.1\ncheck op same\n{DONE} {NONCE}\ncleaned up 3 files")
        for command in ([str(cleaned)], [str(cleaned), "runtime=lute"]):
            self.assertEqual(kit.run_side("side", command), "time op 0.1\ncheck op same\n")

    def test_a_luajit_or_neoc_side_that_warns_on_stderr_has_still_finished(self):
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        warns = root / "warns"
        warns.write_text(f"#!/bin/sh\n{ECHO_NONCE}echo 'time op 0.1'\necho \"{DONE} $nonce\"\n"
                         f"echo 'warning: deprecated' >&2\n")
        warns.chmod(0o755)
        for runtime_word in ("runtime=luajit", "runtime=neoc"):
            self.assertEqual(kit.run_side("side", [str(warns), runtime_word]), "time op 0.1\n")
        # the same stderr on a Lute side is where Lute prints the trace of the uncaught error it exits 0 after
        with self.assertRaises(SystemExit) as raised:
            kit.run_side("side", [str(warns), "runtime=lute"])
        self.assertIn("did not finish", str(raised.exception))
        self.assertIn("warning: deprecated", str(raised.exception))

    def test_a_reference_with_no_supported_operations_runs_the_real_harness_and_every_operation_is_not_provided(self):
        # a reference that omits every unsupported operation hands the harness an empty list: it still prints `done`
        reference = f'''#!/bin/sh
case "$1" in --version|-v) echo "1.0.0"; exit 0;; esac
shift
exec "{real_neoc()}" run --no-prompt --allow @lute/process,@neoc/time "$@"
'''
        script = ('local harness = require("./harness")\nlocal process = require("@lute/process")\n'
                  'harness.run({}, process.args)\n')
        code, report, table, _ = self.run_bench(lines(op=(0.002, "same")), "", lute_script=reference,
                                                files={"bench/bench.lute.luau": script})
        self.assertEqual(code, 0)
        entry = self.entry(report)
        self.assertEqual((entry["result"], entry["gated"], entry["provided"]), ("n/a: not provided", False, False))
        self.assertIn("| op | lute-json |", table)

    @staticmethod
    def neoc_stand_in():
        """A neoc that is the real one, so the harness runs for real."""
        return f'''#!/bin/sh
case "$1" in --version|-v) echo "neoc 0.0.0"; exit 0;; esac
exec "{real_neoc()}" "$@"
'''

    def test_a_neoc_side_with_an_empty_operation_list_fails_the_bench_and_writes_its_reports(self):
        # the operations measured come from the neoc side: an empty list there would skip every comparison and pass
        code, report, table, err = self.run_bench("", lines(op=(0.002, "same")), neoc_script=self.neoc_stand_in(),
                                                  files={"bench/bench.lua": 'require("harness").run({})\n'})
        self.assertEqual(code, 1)
        self.assertEqual(report["operations"], {})
        self.assertIn("the neoc side of the bench script timed no operation", err)
        self.assertTrue(table.startswith("> **NOTHING MEASURED.**"))
        self.assertEqual((self.module.config().out / "bench.md").read_text() + "\n", table)   # `bench` prints what it wrote

    def test_a_neoc_side_whose_operations_all_raise_or_are_unsupported_fails_the_bench_and_writes_its_reports(self):
        for output, logged in ((finished("unsupported op"), None), (finished("error op boom"), "neoc op failed: boom")):
            code, report, table, err = self.run_bench(output, lines(op=(0.002, "same")))
            self.assertEqual(code, 1, output)
            self.assertEqual(report["operations"], {}, output)
            self.assertIn("timed no operation", err)
            self.assertIn("NOTHING MEASURED", table)
            if logged:
                self.assertIn(logged, err)

    def test_spec_runs_the_functional_tests_and_then_fails_when_the_neoc_side_timed_no_operation(self):
        cases = (("an empty operation list", "", self.neoc_stand_in(), {"bench/bench.lua": 'require("harness").run({})\n'}),
                 ("every operation raising", finished("error op boom"), None, {}))
        for case, neoc_out, neoc_script, files in cases:
            code, report, _, err = self.run_bench(neoc_out, lines(op=(0.002, "same")), spec=True, files=files,
                                                  neoc_script=neoc_script)
            self.assertNotEqual(code, 0, case)
            self.assertEqual(report["operations"], {}, case)
            # the functional tests ran, without the performance scenarios
            self.assertEqual(len(self.cargo_calls), 1, case)
            command, kwargs = self.cargo_calls[0]
            self.assertEqual(command[:2], ["cargo", "test"], case)
            self.assertNotIn("SPEC_BENCH_REPORT", kwargs["env"], case)
            self.assertIn("the performance scenarios (@kit) are not run, because the neoc side timed no operation", err,
                          case)
            self.assertIn("the bench failed a gate or an operation raised", err, case)

    def test_a_reference_that_prints_done_while_preparing_a_fixture_is_still_compared_fully(self):
        # a plain `done` line ahead of the records once ended the parse early: the operation read `n/a: not provided`
        # and the gate passed whatever the timing was
        slower = "done\nfixture ready\n" + lines(op=(0.001, "same"))
        code, report, _, _ = self.run_bench(lines(op=(0.002, "same")), slower)
        self.assertEqual(code, 1)
        self.assertEqual(self.entry(report)["result"], "FAIL: slower than 1.5×")
        code, report, _, _ = self.run_bench(lines(op=(0.001, "same")), slower)
        self.assertEqual((code, self.entry(report)["result"]), (0, "pass"))

    def test_a_reference_that_prints_a_fake_completion_record_fails_the_bench(self):
        forged = f"time op 0.001\ncheck op same\n{DONE} 0000000000000000\n{DONE}\ndone"
        with self.assertRaises(SystemExit) as raised:
            self.run_bench(lines(op=(0.002, "same")), forged)
        self.assertIn("the lute-json side of the bench script exited with 0 but did not finish", str(raised.exception))

    def test_cleanup_output_after_done_does_not_change_a_sides_measurements(self):
        trailing = "\ntime spent cleaning up\ncheck op other\n"
        code, report, _, _ = self.run_bench(lines(op=(0.002, "same")) + trailing,
                                            lines(op=(0.002, "same")))   # only neoc's trailing check would differ
        self.assertEqual(code, 0)
        self.assertEqual(self.entry(report)["result"], "pass")

    def test_a_luajit_reference_that_warns_on_stderr_and_prints_the_completion_record_passes_the_bench(self):
        warns = (f'#!/bin/sh\n{ECHO_NONCE}echo "warning: deprecated" >&2\necho "time op 0.002"\necho "check op same"\n'
                 f'echo "{DONE} $nonce"\necho "closed"\n')
        module = Module(self, MODULE.format(name="m", extra="") + "[bench]\nmax_ratio = 1.5\ntrials = 2\n"
                        + '[[reference]]\nname = "cjson"\nkind = "openresty"\n', {"bench/bench.lua": "-- neoc side\n"})
        neoc = runtime(module.root / "neoc", lines(op=(0.002, "same")), version="neoc 0.0.0")
        luajit = module.root / "luajit"
        luajit.write_text(warns)
        luajit.chmod(0o755)
        self.linux(module.root)
        self.patch(kit, "NEOC", str(neoc))
        self.patch(kit, "LUAJIT", str(luajit))
        self.patch(kit, "CACHE", module.root / "cache")
        self.patch(kit, "KIT", HERE)
        self.patch(kit, "kit", return_value=STUB)
        self.patch(kit, "build_module", return_value={})
        args = SimpleNamespace(unconstrained=True, trials=2, cpu=None, memory=1 << 30)
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(kit.bench(module.config(), args), 0)
        report = json.loads((module.config().out / "bench.json").read_text())
        self.assertEqual(report["operations"]["op"]["cjson"]["result"], "pass")

    def test_a_wrong_lute_version_refuses_the_bench(self):
        with self.assertRaises(kit.Drift):
            self.run_bench(lines(op=(0.001, "same")), lines(op=(0.001, "same")), lute_version="0.9.0")

    def test_a_failing_neoc_operation_fails_the_bench(self):
        code, _, _, err = self.run_bench("error op boom\n" + lines(other=(0.001, "same")), lines(other=(0.001, "same")))
        self.assertEqual(code, 1)
        self.assertIn("neoc op failed: boom", err)

    def test_a_constrained_run_is_pinned_and_capped_and_says_so(self):
        code, report, table, _ = self.run_bench(lines(op=(0.002, "same")), lines(op=(0.002, "same")), constrained=True)
        self.assertEqual(code, 0)
        self.assertEqual((report["environment"]["pinned_cpu"], report["environment"]["data_limit"]), (2, 1 << 30))
        self.assertIn("pinned to CPU 2, data ≤ 1024 MiB", table)
        self.assertIn("warning over 1.1", table)

    def test_an_unconstrained_run_says_so(self):
        _, _, table, _ = self.run_bench(lines(op=(0.002, "same")), lines(op=(0.002, "same")))
        self.assertIn("UNCONSTRAINED", table)

    def test_a_script_in_a_folder_runs_with_the_harness_beside_it_and_its_runtime_named(self):
        code, report, _, _ = self.run_bench(
            lines(op=(0.002, "same")), lines(op=(0.002, "same")), bench='script = "cases/bench.lua"\n',
            files={"bench/cases/bench.lua": "-- neoc\n", "bench/cases/bench.lute.luau": "-- lute\n"})
        self.assertEqual(code, 0)
        self.assertEqual(self.entry(report)["result"], "pass")
        lute_call = self.lute_calls.read_text().splitlines()[0]
        self.assertRegex(lute_call, r"run cases/bench\.lute\.luau runtime=lute nonce=[0-9a-f]{16}$")
        self.assertIn("cases/bench.lua runtime=neoc", self.neoc_calls.read_text())
        staged = Path(self.module.root / "cache" / "run")
        self.assertTrue((staged / "cases" / "harness.lua").is_file())
        self.assertTrue((staged / "harness.lua").is_file())

    def test_an_openresty_reference_is_benched_on_luajit_told_its_runtime(self):
        code, report, _, _ = self.run_bench(
            lines(op=(0.002, "same")), finished(""), reference='[[reference]]\nname = "cjson"\nkind = "openresty"\n{extra}\n')
        # the stand-in LuaJIT finishes without timing the operation, so it does not provide it: n/a, and not gated
        self.assertEqual(code, 0)
        self.assertEqual(report["operations"]["op"]["cjson"]["result"], "n/a: not provided")
        self.assertIn("bench.lua runtime=luajit", (self.module.root / "luajit.calls").read_text())


class SpecRun(Isolated):
    """`spec`: what it builds and benches, and what it hands the module's cucumber spec."""

    def setUp(self):
        super().setUp()
        self.module = Module(self, MODULE.format(name="m", extra="") + LUTE_REFERENCE.format(extra=""))
        self.cfg = self.module.config()
        self.cfg.out.mkdir()
        self.calls = []
        self.patch(kit, "NEOC", "neoc")
        self.patch(kit, "CACHE", self.module.root / "cache")
        self.patch(kit, "COVERAGE_PROFILES", self.module.root / "profiles")
        self.patch(kit, "check_pins")
        self.patch(kit, "build_module", return_value={})
        self.patch(kit, "log")
        self.patch(kit, "run")
        self.patch(kit, "llvm_tool", side_effect=lambda name: Path(name))
        self.patch(kit, "coverage_report", return_value=0)
        self.patch(kit, "build_instrumented", return_value=self.module.root / "instrumented.so")
        self.cargo = 0

    def report(self, **pairs):
        (self.cfg.out / "bench.json").write_text(json.dumps({"operations": {"op": {"neoc": {}, "lute-json": pairs}}}))

    def run_spec(self, bench_code=0, report=None, **flags):
        args = SimpleNamespace(**{"no_bench": False, "coverage": False, **flags})
        self.patch(kit, "bench", side_effect=lambda cfg, a: (self.report(**(report or {"ratio": 1.0})), bench_code)[1])

        def subprocess_run(command, **kwargs):
            self.calls.append((command, kwargs))
            if command[0] == "cargo":
                profiles = kit.COVERAGE_PROFILES
                if "LLVM_PROFILE_FILE" in kwargs.get("env", {}) and profiles.is_dir():
                    (profiles / "1-1.profraw").write_text("")
                return SimpleNamespace(returncode=self.cargo)
            return SimpleNamespace(stdout=json.dumps({"data": []}) if "export" in command else "shown")

        with mock.patch.object(kit.subprocess, "run", side_effect=subprocess_run):
            return kit.spec(self.cfg, args)

    def cargo_env(self):
        return next(kwargs["env"] for command, kwargs in self.calls if command[0] == "cargo")

    def test_the_spec_is_given_the_bench_report_when_every_gated_pair_has_a_ratio(self):
        self.assertEqual(self.run_spec(), 0)
        env = self.cargo_env()
        self.assertEqual(env["SPEC_BENCH_REPORT"], str(self.cfg.out / "bench.json"))
        self.assertEqual((env["SPEC_MODULE"], env["SPEC_CONFIG"]), ("m", str(self.cfg.path)))

    def test_a_pair_with_no_ratio_withholds_the_performance_scenarios_and_says_why(self):
        self.assertEqual(self.run_spec(report={"result": "n/a: not provided", "gated": False}), 0)
        self.assertNotIn("SPEC_BENCH_REPORT", self.cargo_env())
        self.assertIn("op against lute-json", str(kit.log.call_args_list))

    def test_an_inherited_bench_report_never_reaches_the_spec(self):
        os.environ["SPEC_BENCH_REPORT"] = "/elsewhere/bench.json"
        self.assertEqual(self.run_spec(report={"result": "n/a: not provided", "gated": False}), 0)
        self.assertNotIn("SPEC_BENCH_REPORT", self.cargo_env())
        self.calls.clear()
        self.assertEqual(self.run_spec(no_bench=True), 0)
        self.assertNotIn("SPEC_BENCH_REPORT", self.cargo_env())
        self.calls.clear()
        self.assertEqual(self.run_spec(), 0)   # this run's own report replaces it
        self.assertEqual(self.cargo_env()["SPEC_BENCH_REPORT"], str(self.cfg.out / "bench.json"))

    def test_a_failed_bench_fails_the_spec_even_when_the_cucumber_spec_passes(self):
        self.assertEqual(self.run_spec(bench_code=1), 1)
        self.assertIn("the bench failed a gate", str(kit.log.call_args_list))

    def test_a_failed_cucumber_spec_fails_it(self):
        self.cargo = 101
        self.assertEqual(self.run_spec(), 101)

    def test_without_the_bench_the_module_is_built_and_there_is_no_report(self):
        self.assertEqual(self.run_spec(no_bench=True), 0)
        kit.build_module.assert_called_once()
        self.assertNotIn("SPEC_BENCH_REPORT", self.cargo_env())

    def test_coverage_without_the_bench_checks_the_pins_only_and_runs_the_instrumented_library(self):
        self.assertEqual(self.run_spec(no_bench=True, coverage=True), 0)
        kit.check_pins.assert_called_once()
        kit.build_module.assert_not_called()
        env = self.cargo_env()
        self.assertEqual(env["SPEC_LIBRARY"], str(self.module.root / "instrumented.so"))
        self.assertTrue(env["LLVM_PROFILE_FILE"].endswith("%p-%m.profraw"))
        kit.coverage_report.assert_called_once()
        self.assertTrue(self.cfg.checked)

    def test_coverage_that_misses_lines_fails_the_spec(self):
        kit.coverage_report.return_value = 1
        self.assertEqual(self.run_spec(no_bench=True, coverage=True), 1)

    def test_coverage_with_the_bench_builds_and_benches_first(self):
        self.assertEqual(self.run_spec(coverage=True), 0)
        self.assertIn("SPEC_BENCH_REPORT", self.cargo_env())

    def test_coverage_with_no_profile_written_is_a_refusal(self):
        self.patch(kit.shutil, "rmtree")
        self.patch(kit.Path, "glob", return_value=[])
        with self.assertRaises(SystemExit) as raised:
            self.run_spec(no_bench=True, coverage=True)
        self.assertIn("no coverage profile was written", str(raised.exception))


class Commands(Isolated):
    """`command` and `passthrough` send each command to its function."""

    def setUp(self):
        super().setUp()
        self.module = Module(self, MODULE.format(name="m", extra="") + LUTE_REFERENCE.format(extra="")
                             + '[[reference]]\nname = "cjson"\nkind = "openresty"\n')
        self.config = str(self.module.dir / "kit.toml")

    def dispatch(self, *argv, **targets):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            patches = {name: mock.patch.object(kit, name, return_value=value) for name, value in targets.items()}
            started = {name: patch.start() for name, patch in patches.items()}
            try:
                code = kit.command(self.config, list(argv))
            finally:
                for patch in patches.values():
                    patch.stop()
        return code, started, out.getvalue()

    def test_each_command_reaches_its_function(self):
        code, started, _ = self.dispatch("units", "--", "--save-baseline=x", units=3)
        self.assertEqual((code, started["units"].call_args[0][1]), (3, ["--save-baseline=x"]))
        self.assertEqual(self.dispatch("lint", lint=4)[0], 4)
        code, started, _ = self.dispatch("coverage-units", "--", "--html", coverage_units=5)
        self.assertEqual((code, started["coverage_units"].call_args[0][1]), (5, ["--html"]))
        code, started, _ = self.dispatch("doctor", "--strict", doctor=6)
        self.assertEqual((code, started["doctor"].call_args[0][1]), (6, True))
        self.assertEqual(self.dispatch("bench", "--trials", "3", bench=7)[0], 7)
        code, started, _ = self.dispatch("spec", "--no-bench", "--coverage", spec=8)
        args = started["spec"].call_args[0][1]
        self.assertEqual((code, args.no_bench, args.coverage), (8, True, True))
        code, started, _ = self.dispatch("profile", "op", "--side", "neoc", "--iterations", "5", profile=9)
        self.assertEqual((code, started["profile"].call_args[0][1].operation), (9, "op"))
        code, _, out = self.dispatch("build", build={"neoc": {}})
        self.assertEqual((code, json.loads(out)), (0, {"neoc": {}}))

    def test_the_passthrough_commands_name_the_tool(self):
        for tool in ("neoc", "lute", "luajit", "resty"):
            code, started, _ = self.dispatch(tool, "a", "b", passthrough=0)
            self.assertEqual(started["passthrough"].call_args[0][1:], (tool, ["a", "b"]))

    def test_sh_is_a_shell(self):
        with mock.patch.object(kit.os, "execvp", side_effect=SystemExit("exec")) as execvp:
            with self.assertRaises(SystemExit):
                kit.command(self.config, ["sh", "-c", "true"])
        execvp.assert_called_once_with("bash", ["bash", "-c", "true"])

    def passthrough(self, tool, rest=("x",), reference_name=None):
        class Exec(Exception):
            pass
        cfg = kit.Config(self.config)
        os.environ.pop("KIT_REFERENCE", None)
        if reference_name:
            os.environ["KIT_REFERENCE"] = reference_name
        with mock.patch.object(kit.os, "execvp", side_effect=lambda binary, argv: (_ for _ in ()).throw(Exec((binary, argv)))):
            with self.assertRaises(Exec) as raised:
                kit.passthrough(cfg, tool, list(rest))
        return raised.exception.args[0]

    def test_neoc_runs_with_the_module_on_the_path(self):
        self.patch_env()
        with mock.patch.object(kit, "build_module", return_value={"LUA_CPATH": "/m/neoc-?.so"}):
            self.assertEqual(self.passthrough("neoc"), (kit.NEOC, [kit.NEOC, "x"]))
        self.assertEqual(os.environ["LUA_CPATH"], "/m/neoc-?.so")

    def patch_env(self):
        env = mock.patch.dict(os.environ)
        env.start()
        self.addCleanup(env.stop)

    def test_lute_runs_the_pinned_binary_even_when_it_is_the_unoptimised_one_because_it_only_runs_a_script(self):
        self.patch_env()
        lute = program(self.module.root / "lute", "1.0.0")
        os.environ["LUTE"] = str(lute)
        self.patch_digests(lute)
        self.assertEqual(self.passthrough("lute", ("run", "s.luau")), (str(lute.resolve()), [str(lute.resolve()), "run", "s.luau"]))

    def patch_digests(self, lute):
        patcher = mock.patch.object(kit, "LUTE_UNOPTIMISED", {hashlib.sha256(lute.read_bytes()).hexdigest(): "linux-aarch64"})
        patcher.start()
        self.addCleanup(patcher.stop)
        kit._LUTE_VERSIONS.clear()

    def test_lute_without_a_lute_reference_still_needs_a_named_binary(self):
        self.patch_env()
        self.module = Module(self, MODULE.format(name="m", extra=""))
        self.config = str(self.module.dir / "kit.toml")
        os.environ.pop("LUTE", None)
        with self.assertRaises(kit.Drift) as raised:
            kit.passthrough(kit.Config(self.config), "lute", [])
        self.assertIn("reference lute", str(raised.exception))

    def test_luajit_and_resty_run_with_a_reference_loadable(self):
        self.patch_env()
        with mock.patch.object(kit, "build_reference", return_value={"LUA_PATH": "p"}) as built:
            self.assertEqual(self.passthrough("luajit"), (kit.LUAJIT, [kit.LUAJIT, "x"]))
            self.assertEqual(built.call_args[0][1]["name"], "lute-json")   # the first reference, by default
            self.assertEqual(self.passthrough("resty", reference_name="cjson"), (kit.RESTY, [kit.RESTY, "x"]))
            self.assertEqual(built.call_args[0][1]["name"], "cjson")
        self.assertEqual(os.environ["LUA_PATH"], "p")


class Resolver(Isolated):
    """The reserved namespaces and the built-in names are neoc's, and the kit asks neoc: these tests tie the two."""

    def reserved_by_neoc(self):
        mounts = re.search(r'pub const MOUNTS: &\[&str\] = &\[([^\]]*)\];', neoc_source("crates/neoc-vm-lute/src/lib.rs"))
        alias = re.search(r'pub const ALIAS: &str = "(\w+)";', neoc_source("crates/neoc-vm-core/src/lute.rs"))
        own = re.search(r'pub const ALIAS: &str = "(\w+)";', neoc_source("crates/neoc-vm-core/src/modules.rs"))
        self.assertTrue(mounts and alias and own,
                        "the resolver's reserved names are no longer declared as this test reads them")
        self.assertIn("alias.to_ascii_lowercase()", neoc_source("crates/neoc-vm-core/src/luau_require.rs"),
                      "the resolver no longer lowercases an alias: doctor's case-insensitive check must follow")
        return set(re.findall(r'"(\w+)"', mounts[1])) | {alias[1], own[1]}

    def test_the_reserved_namespaces_are_those_the_resolver_mounts(self):
        mounted = self.reserved_by_neoc()
        self.assertEqual(mounted, {"std", "batteries", "lute", "neoc"})
        self.assertEqual(set(kit.RESERVED_NAMESPACES), mounted)

    def project(self, alias):
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        (root / ".luaurc").write_text(json.dumps({"aliases": {alias: "./mine"}}))
        (root / "mine").mkdir()
        (root / "mine" / "json.luau").write_text("return 'mine'\n")
        (root / "main.luau").write_text(f"print(tostring(require('@{alias}/json')))\n")
        return root

    def required(self, alias):
        root = self.project(alias)
        done = subprocess.run([real_neoc(), "run", "--no-prompt", "main.luau"], cwd=root, capture_output=True, text=True)
        return done.stdout.strip()

    def test_neoc_ignores_a_project_alias_in_every_reserved_namespace_and_any_case_and_takes_others(self):
        for alias in ("std", "STD", "Std", "lute", "LUTE", "Lute", "neoc", "NEOC", "Neoc"):
            self.assertIsNotNone(kit.reserved(alias), alias)
            self.assertNotEqual(self.required(alias), "mine", f"neoc let a project's {alias!r} alias win")
        # `@batteries` is Lute's library's own alias: a script reaches it only through its own configuration, as under
        # Lute (story 030, step 13), so the project's alias is taken; the kit still reserves the name for modules
        for alias in ("batteries", "BATTERIES"):
            self.assertIsNotNone(kit.reserved(alias), alias)
            self.assertEqual(self.required(alias), "mine", alias)
        for alias in ("stdlib", "lutes", "acme_std", "neocs"):
            self.assertEqual(self.required(alias), "mine", alias)

    def test_the_kit_asks_neoc_which_names_are_built_in_modules(self):
        self.patch(kit, "NEOC", real_neoc())
        os.environ["NEOC_ALLOW"] = "@lute/process"
        self.assertEqual(kit.builtin_grant("@lute/process"), "grantable")
        self.assertEqual(kit.builtin_grant("@lute/fs"), "grantable")
        self.assertEqual(kit.builtin_grant("@neoc/fs"), "grantable")
        self.assertEqual(kit.builtin_grant("@std/json"), "library")
        # a script cannot require `@batteries` (Lute's library's own alias), so it is no module a script is granted
        for grant in ("@lute/nope", "@simd_json", "@neoc/nope", "@neoc", "@lute", "@batteries/glob"):
            self.assertEqual(kit.builtin_grant(grant), "unknown", grant)

    def test_a_parent_neoc_json_that_grants_the_built_in_does_not_change_the_answer(self):
        # TMPDIR inside a project whose neoc.json allows @lute/fs: neoc's upward lookup would find that grant
        self.patch(kit, "NEOC", real_neoc())
        project = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(project, ignore_errors=True))
        (project / "neoc.json").write_text('{ "allow": ["@lute/fs"] }')
        (project / "tmp").mkdir()
        self.patch(tempfile, "tempdir", str(project / "tmp"))
        self.assertEqual(kit.builtin_grant("@lute/fs"), "grantable")
        self.assertEqual(kit.builtin_grant("@neoc/fs"), "grantable")

    def test_every_built_in_lute_module_neoc_registers_is_grantable(self):
        self.patch(kit, "NEOC", real_neoc())
        modules = sorted(CHECKOUT.glob("crates/neoc-vm-lute-native/*/Cargo.toml"))
        if not modules:
            self.skipTest("no native Lute modules in this checkout")
        for manifest in modules:
            name = manifest.parent.name
            if name == "net":
                continue   # `@lute/net` is a folder with a module of its own and `client`, `server`: asked below
            self.assertEqual(kit.builtin_grant(f"@lute/{name}"), "grantable", name)
        self.assertEqual(kit.builtin_grant("@lute/net"), "grantable")

    def test_neoc_with_lute_process_granted_still_runs_the_neoc_branch_of_the_harness(self):
        # the finding: the harness took the Lute branch under neoc whenever @lute/process was granted and no option
        # was given; it now names its runtime from the kit's option, and from nothing it has loaded
        neoc = real_neoc()
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        shutil.copy2(HERE / "harness.lua", root / "harness.lua")
        for required in ("harness", "./harness"):   # by name, as bench.lua does, and by path
            (root / "b.lua").write_text(f'local harness = require("{required}")\n'
                                        'harness.run { { name = "op", fn = function(x) return x end, input = 1 } }\n'
                                        'print("runtime " .. harness.runtime)\n')
            for allow in ("@neoc/time", "@lute/process,@neoc/time"):
                for options in ([], ["runtime=neoc"]):
                    done = subprocess.run([neoc, "run", "--no-prompt", "--allow", allow, "b.lua", *options], cwd=root,
                                          capture_output=True, text=True)
                    case = (required, allow, options)
                    self.assertEqual(done.returncode, 0, (case, done.stderr))
                    self.assertIn("runtime neoc", done.stdout, case)
                    self.assertRegex(done.stdout, r"time op \d")
                    self.assertIn("check op 1", done.stdout)

    def test_the_harness_under_neoc_with_runtime_lute_reads_the_arguments_a_lute_script_passes(self):
        neoc = real_neoc()
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        shutil.copy2(HERE / "harness.lua", root / "harness.lua")
        (root / "l.luau").write_text(
            'local harness = require("./harness")\nlocal process = require("@lute/process")\n'
            'harness.run({ { name = "op", fn = function(x) return x end, input = 2 } }, process.args)\n'
            'print("runtime " .. harness.runtime)\n')
        done = subprocess.run([neoc, "run", "--no-prompt", "--allow", "@lute/process", "l.luau", "runtime=lute",
                               "iterations=3"], cwd=root, capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("runtime lute", done.stdout)
        self.assertIn("check op 2", done.stdout)

    def test_the_harness_prints_its_completion_record_last_with_the_nonce_and_not_when_it_raised(self):
        neoc = real_neoc()
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        shutil.copy2(HERE / "harness.lua", root / "harness.lua")
        (root / "b.lua").write_text('require("harness").run {\n'
                                    '  { name = "op", fn = function(x) return x end, input = 1 },\n'
                                    '  { name = "missing" },\n'
                                    '  { name = "bad", fn = function() error("boom") end },\n}\n')

        def run(*options):
            return subprocess.run([neoc, "run", "--no-prompt", "--allow", "@neoc/time", "b.lua", "runtime=neoc", *options],
                                  cwd=root, capture_output=True, text=True)

        done = run("nonce=abc123")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(done.stdout.splitlines()[-1], "neoc-kit-harness: done abc123")
        self.assertIn("unsupported missing", done.stdout)   # an operation a side does not offer, and it finished
        self.assertEqual(done.stdout.count("done"), 1)
        self.assertEqual(run("only=op", "nonce=abc123").stdout.splitlines()[-1], "neoc-kit-harness: done abc123")
        # run by hand, with no nonce, the record has none
        self.assertEqual(run().stdout.splitlines()[-1], "neoc-kit-harness: done")
        refused = run("only=nope", "nonce=abc123")
        self.assertNotEqual(refused.returncode, 0)
        self.assertNotIn("done", refused.stdout)

    def test_the_harness_given_no_operations_finishes_unless_one_was_asked_for_by_name(self):
        neoc = real_neoc()
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        shutil.copy2(HERE / "harness.lua", root / "harness.lua")
        (root / "b.lua").write_text('require("harness").run {}\n')

        def run(*options):
            return subprocess.run([neoc, "run", "--no-prompt", "--allow", "@neoc/time", "b.lua", "runtime=neoc", *options],
                                  cwd=root, capture_output=True, text=True)

        done = run()
        self.assertEqual((done.returncode, done.stdout, done.stderr), (0, "neoc-kit-harness: done\n", ""))
        refused = run("only=op")
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("no operation named op", refused.stderr)
        self.assertNotIn("done", refused.stdout)

    def test_a_neoc_without_std_time_names_the_fix(self):
        neoc = real_neoc()
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        shutil.copy2(HERE / "harness.lua", root / "harness.lua")
        (root / "b.lua").write_text('require("./harness").run { { name = "op", fn = function() end } }\n')
        done = subprocess.run([neoc, "run", "--no-prompt", "b.lua"], cwd=root, capture_output=True, text=True)
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("runtime=neoc needs @neoc/time", done.stderr)

    def test_an_unknown_runtime_is_an_error(self):
        neoc = real_neoc()
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        shutil.copy2(HERE / "harness.lua", root / "harness.lua")
        (root / "b.lua").write_text('require("harness").run { { name = "op", fn = function() end } }\n')
        done = subprocess.run([neoc, "run", "--no-prompt", "--allow", "@neoc/time", "b.lua", "runtime=go"], cwd=root,
                              capture_output=True, text=True)
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("unknown runtime go", done.stderr)

    def test_a_script_that_requires_the_harness_by_path_passes_the_arguments_neoc_hides_from_modules(self):
        # a module neoc runs by path has a global table of its own, which has no `_NEOC_ARGS`
        neoc = real_neoc()
        root = Path(tempfile.mkdtemp(prefix="neoc-kit-test-"))
        self.addCleanup(lambda: shutil.rmtree(root, ignore_errors=True))
        shutil.copy2(HERE / "harness.lua", root / "harness.lua")
        (root / "b.lua").write_text('require("./harness").run({ { name = "op", fn = function() end } }, _NEOC_ARGS)\n')
        done = subprocess.run([neoc, "run", "--no-prompt", "--allow", "@neoc/time", "b.lua", "runtime=go"], cwd=root,
                              capture_output=True, text=True)
        self.assertIn("unknown runtime go", done.stderr)


if __name__ == "__main__":
    unittest.main()
