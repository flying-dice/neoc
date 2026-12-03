"""Story 019: Embed the runtime with my own policy and source.

The criteria describe a Rust embedding API (a policy object, a source, a native loader), not anything the `neoc` binary
exposes, so a black-box suite over the binary cannot drive them. The binary is itself an embedder, and its own policy and
source are exercised by the other stories (001-003 policy, 007 and 014 source, 025 workers); the criteria themselves are
covered by the cargo tests of the crates that hold the API.
"""
import pytest

REASON = "Rust embedding API of the library crates; not reachable through the neoc binary (black-box suite)"



@pytest.mark.story("neoc", "019", ac=1)
def test_embedder_chooses_builtin_modules():
    """An embedder chooses which built-in modules `package.preload` offers."""
    pytest.skip(REASON)


@pytest.mark.story("neoc", "019", ac=2)
def test_embedder_supplies_a_policy():
    """An embedder supplies a policy that is asked for the module name and the call site as a module is about to load, and for a native library as it is about to open, and that either permits or gives a reason for refusing."""
    pytest.skip(REASON)


@pytest.mark.story("neoc", "019", ac=3)
def test_embedder_supplies_where_luau_files_are_read_from():
    """An embedder supplies where Luau files are read from (the file system, memory, or its own); `./` in `package.path` is that source's root."""
    pytest.skip(REASON)


@pytest.mark.story("neoc", "019", ac=4)
def test_with_no_source_no_luau_file_is_read():
    """With no source supplied, no Luau file is read."""
    pytest.skip(REASON)


@pytest.mark.story("neoc", "019", ac=5)
def test_native_code_loads_only_with_a_native_loader():
    """Native code loads only when the embedder supplies a native loader."""
    pytest.skip(REASON)


@pytest.mark.story("neoc", "019", ac=6)
def test_embedder_can_supply_lua_path_values():
    """An embedder that carries its own configuration can supply the values `LUA_PATH` and `LUA_CPATH` would give."""
    pytest.skip(REASON)


@pytest.mark.story("neoc", "019", ac=7)
def test_a_worker_is_built_with_the_same_choices():
    """A worker the script starts is built with the same choices as the script."""
    pytest.skip(REASON)
