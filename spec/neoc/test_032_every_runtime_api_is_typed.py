"""Story 032: Every runtime API is typed in my editor."""
import pytest

STORY = ("neoc", "032")
TYPES = ".neoc/types"


def files(root):
    return sorted(str(p.relative_to(root)) for p in root.rglob("*") if p.is_file())


@pytest.mark.story(*STORY, ac=1)
def test_every_module_has_one_luau_file_reached_by_its_alias(sandbox):
    """Every runtime module has a type definition file, one Luau file per module, reached by the alias `require` uses: `neoc/<m>.luau` for each `@neoc/<m>`, `lute/<m>.luau` for each `@lute/<m>`, and `globals.d.luau` for the globals neoc adds to Luau's own (`_NEOC_ARGS`)."""
    res = sandbox.neoc("types")
    assert res.returncode == 0, res
    types = sandbox.work / TYPES
    for module in ["fs", "http", "json", "process", "time", "thread", "workers"]:
        text = (types / "neoc" / (module + ".luau")).read_text()
        assert text.startswith("--!strict\n") and ('require("@neoc/%s")' % module) in text
        assert text.rstrip().endswith("return " + module)
    for module in ["fs.luau", "process.luau", "net/init.luau", "time.luau"]:
        assert (types / "lute" / module).is_file(), module
    assert "declare _NEOC_ARGS: { string }?" in (types / "globals.d.luau").read_text()


@pytest.mark.story(*STORY, ac=3)
def test_neoc_types_writes_the_set_into_the_project_and_replaces_it_whole(sandbox):
    """`neoc types [DIR]` writes it into `DIR/.neoc/types/` (with a `VERSION` file), replacing that folder whole."""
    project = sandbox.work / "proj"
    stale = project / TYPES / "neoc" / "gone.luau"
    stale.parent.mkdir(parents=True)
    stale.write_text("old")
    res = sandbox.neoc("types", "proj")
    assert res.returncode == 0, res
    assert "type definition files in" in res.stdout and ".luaurc" in res.stdout, res
    assert not stale.exists()
    version = (project / TYPES / "VERSION").read_text().strip()
    assert version and version[0].isdigit(), version
    # nothing but the folder itself is written into the project
    assert files(project) == sorted(str((project / TYPES / f).relative_to(project)) for f in files(project / TYPES))
    # a second run writes the same set
    before = {f: (project / TYPES / f).read_bytes() for f in files(project / TYPES)}
    assert sandbox.neoc("types", "proj").returncode == 0
    assert {f: (project / TYPES / f).read_bytes() for f in files(project / TYPES)} == before
