"""Story 019: Exercise the public Rust embedding API."""
import pytest

from harness.embedding import check


@pytest.mark.story("neoc", "019", ac=1)
def test_embedder_chooses_builtin_modules():
    """An embedder chooses which built-in modules `package.preload` offers."""
    check("embedder_chooses_builtin_modules")


@pytest.mark.story("neoc", "019", ac=2)
def test_embedder_supplies_a_policy():
    """An embedder supplies a policy that is asked for the module name and the call site as a module is about to load, and for a native library as it is about to open, and that either permits or gives a reason for refusing."""
    check("embedder_supplies_policy")


@pytest.mark.story("neoc", "019", ac=3)
def test_embedder_supplies_where_luau_files_are_read_from():
    """An embedder supplies where Luau files are read from (the file system, memory, or its own); `./` in `package.path` is that source's root."""
    check("embedder_supplies_module_source")


@pytest.mark.story("neoc", "019", ac=4)
def test_with_no_source_no_luau_file_is_read():
    """With no source supplied, no Luau file is read."""
    check("no_source_reads_no_files")


@pytest.mark.story("neoc", "019", ac=5)
def test_native_code_loads_only_with_a_native_loader():
    """Native code loads only when the embedder supplies a native loader."""
    check("native_code_needs_a_loader")


@pytest.mark.story("neoc", "019", ac=6)
def test_embedder_can_supply_lua_path_values():
    """An embedder that carries its own configuration can supply the values `LUA_PATH` and `LUA_CPATH` would give."""
    check("embedder_supplies_search_paths")


@pytest.mark.story("neoc", "019", ac=7)
def test_a_worker_is_built_with_the_same_choices():
    """A worker the script starts is built with the same choices as the script."""
    check("worker_inherits_embedding_choices")
