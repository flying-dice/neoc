# 2026-12-07 · A script run by an absolute path climbs to the file system's root

A script run by an absolute path, and an alias whose value is absolute, now resolve below the file system's root. `..` and the search for `.luaurc` and `.config.luau` climb up to `/`, read the configuration there, and stop. Before this change, the step that would have reached `/` went to the folder neoc runs in instead. So `require("@root/tools/../helper")`, with `root` set to `/`, searched the working folder, and a configuration search from `/home/me/project/main.luau` read the working folder's `.luaurc` rather than `/.luaurc`. On Windows the same holds for a drive's root (`C:\`) and a network share (`\\server\share`), and `C:\..` stays at `C:\` instead of becoming the working folder.

This holds for `neoc run` with files on disk, and for an embedder whose in-memory files have absolute names (`/project/main.luau`, `/.luaurc`). A script run by a relative path still stays below the folder neoc runs in. A package, and so a compiled executable, reads only its own files.

In practice, a project run by its absolute path finds the aliases its parent folders define, as it does under Lute. Lute's search climbs from the script's absolute path until there is no parent left: `resetToPath` makes a relative script path absolute from the working directory (`lute/require/src/filevfs.cpp:66-85`), and Luau's `navigateToAndPopulateConfig` steps to the parent until it is told there is none (`Require/src/RequireNavigator.cpp:250-260`, Luau 0.716). A `.luaurc` in a folder above the project now applies when the script is run by an absolute path. Lute itself stops one folder short of `/` on Linux and macOS, so it never reads `/.luaurc` there ([issue](../../../.issues/lute/require-cannot-reach-the-root-on-linux-and-macos.md)).

```sh
mkdir -p /tmp/climb/project /tmp/climb/lib
echo '{"aliases": {"util": "./lib/util"}}' > /tmp/climb/.luaurc
echo 'return "util"' > /tmp/climb/lib/util.luau
echo 'print(require("@util"), require("../lib/util"))' > /tmp/climb/project/main.luau
neoc run --no-prompt /tmp/climb/project/main.luau
# util	util
```

This supersedes the sentence "a path cannot climb above the folder the script runs in" in [paths and Lute's library](2026-12-06-require-by-path-and-lutes-library.md), and the claim in [what @lute/net, @lute/vm and @lute/luau trust](../../permissions/log/2026-12-06-net-vm-and-luau-grants.md) that `require` cannot reach outside the script's folder. Both hold only for a script run by a relative path.

[Tests: `a_path_climbs_to_its_root_and_no_further`, `a_configuration_search_from_an_absolute_path_ends_at_its_root`](../../../crates/neoc-vm-core/src/luau_require.rs) · [Story 030](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)
