"""Story 011: Refuse a native module built for another neoc."""
import re
import shutil

import pytest

from harness import native as nat
from harness.runner import flat

STORY = ("neoc", "011")
STALE = "neoc-module/1 luau/1 mlua/0.0.0"  # what the stale-abi fixture exports


def require_hello(sandbox, lib):
    sandbox.put_native(lib)
    return sandbox.script('local ok, err = pcall(require, "hello_native")\nprint(ok)\nprint(err)', "--allow", "hello_native")


@pytest.mark.story(*STORY, ac=1)
@pytest.mark.native
def test_a_library_that_exports_the_abi_string_is_checked_before_its_entry_runs(sandbox, native_libs):
    """A library that exports `neoc_module_abi` is checked before its `luaopen_` entry runs."""
    good = require_hello(sandbox, native_libs.good)
    assert good.stdout.splitlines()[0] == "true", good  # same string as neoc's: loads
    stale = require_hello(sandbox, native_libs.stale)
    assert stale.stdout.splitlines()[0] == "false"  # a different one never gets to be a module
    assert "hello_native" in stale.stdout


@pytest.mark.story(*STORY, ac=2)
@pytest.mark.native
def test_a_library_with_a_different_abi_string_is_refused_naming_both_strings(sandbox, native_libs):
    """A library whose string (`neoc-module/<interface> luau/<release> mlua/<version>`) differs from the running neoc's is refused, and the error names both strings."""
    ours = nat.abi_string(native_libs.good)
    assert re.fullmatch(r"neoc-module/\d+ luau/\S+ mlua/\d+\.\d+\.\d+", ours)
    out = flat(require_hello(sandbox, native_libs.stale).stdout)
    assert "built for `%s`" % STALE in out
    assert "this neoc is `%s`" % ours in out


@pytest.mark.story(*STORY, ac=3)
@pytest.mark.native
def test_the_error_says_to_rebuild_against_the_matching_neoc_module(sandbox, native_libs):
    """The error says to rebuild against the `neoc-module` that matches this neoc."""
    out = flat(require_hello(sandbox, native_libs.stale).stdout)
    assert "Rebuild it against the neoc-module crate that matches this neoc" in out


@pytest.mark.story(*STORY, ac=4)
@pytest.mark.native
def test_the_error_names_the_mlua_version_to_pin(sandbox, native_libs):
    """The error also names the `mlua` version to pin (the one in the string)."""
    ours = nat.abi_string(native_libs.good)
    version = ours.rsplit("mlua/", 1)[1]
    out = flat(require_hello(sandbox, native_libs.stale).stdout)
    assert 'mlua = "=%s"' % version in out


@pytest.mark.story(*STORY, ac=5)
@pytest.mark.native
def test_a_library_without_the_abi_export_is_not_a_neoc_module(sandbox, native_libs):
    """A library that does not export `neoc_module_abi` is refused with an error that says it is not a neoc module."""
    out = flat(require_hello(sandbox, native_libs.noabi).stdout)
    assert out.startswith("false") and "is not a neoc module" in out and "neoc_module_abi" in out


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.native
def test_a_refused_librarys_entry_never_runs(sandbox, ctor_library):
    """A refused library is never initialised: none of its code runs (its `luaopen_` entry)."""
    shutil.copy(str(ctor_library), str(sandbox.work / ("ctor_lib.%s" % nat.ext())))
    opened = sandbox.root / "opened"
    res = sandbox.script('print(pcall(require, "ctor_lib"))', "--allow", "ctor_lib", env={"NEOC_SPEC_MARK_OPEN": str(opened)})
    assert "is not a neoc module" in res.flat, res
    assert not opened.exists()


@pytest.mark.story(*STORY, ac=6)
@pytest.mark.native
def test_a_refused_librarys_load_time_initialisers_never_run_either(sandbox, ctor_library):
    """...none of its code runs (not even a load-time initialiser)."""
    shutil.copy(str(ctor_library), str(sandbox.work / ("ctor_lib.%s" % nat.ext())))
    mark = sandbox.root / "mark"
    sandbox.script('print(pcall(require, "ctor_lib"))', "--allow", "ctor_lib", env={"NEOC_SPEC_MARK": str(mark)})
    assert not mark.exists()


@pytest.mark.story(*STORY, ac=7)
@pytest.mark.native
def test_a_library_that_cannot_be_opened_names_the_file_and_the_systems_reason(sandbox):
    """A library that cannot be opened at all is refused with an error that names the file and the system's reason."""
    sandbox.write("broken_lib.%s" % nat.ext(), "this is not a shared library")
    res = sandbox.script('print(pcall(require, "broken_lib"))', "--allow", "broken_lib")
    out = flat(res.stdout)
    assert out.startswith("false"), res
    assert "native module broken_lib (broken_lib.%s) cannot be opened:" % nat.ext() in out
    reason = out.split("cannot be opened:", 1)[1].strip()
    assert len(reason) > 5  # dlopen's own words
