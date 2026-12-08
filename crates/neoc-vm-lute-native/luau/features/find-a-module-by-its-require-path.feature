Feature: Find a module by its require path
  As a script author writing a bundler, a linter or a language tool
  I want to resolve a require path the way `require` does, from the file that asks for it
  So that I can find the file a path names without loading it

  Reference: Lute v1.0.0 `luau.resolveModule` (`definitions/luau.luau`, `lute/luau/src/luau.cpp`), which uses Luau's
  require navigator on the file system: `./` and `../` paths, `init` modules, `@self`, and aliases from `.luaurc` and
  `.config.luau`. Each expected output is what the pinned Lute v1.0.0 prints for the same script (`scripts/lute.sh
  run`, macOS), and the last scenario is compared with Lute's image on Linux. The requirer is named by a chunk name,
  `@` and the file's absolute path, as the working folder (`@lute/process`'s `cwd`, with `/` for `\`) gives it; the scripts show a
  result under that folder as `<work>`. The function loads nothing and can test whether a file exists anywhere on
  disk, not only under the folder `require` is confined to.

  Background: a project with a requirer, `main.luau`
    Given a file `main.luau` containing:
      """
      return 1
      """
    And a file `dep.luau` containing:
      """
      return 2
      """
    And a file `sub/init.luau` containing:
      """
      return 3
      """
    And a file `sub/inner.luau` containing:
      """
      return 4
      """
    And a file `libs/thing.luau` containing:
      """
      return 5
      """
    And a file `.luaurc` containing:
      """
      { "aliases": { "libs": "./libs" } }
      """

  Scenario: A relative path names the file beside the requirer, or the init module of a folder
    Given a file `run.luau` containing:
      """
      local luau = require("@lute/luau")
      local base = (require("@lute/process").cwd():gsub("\\", "/"))
      for _, path in { "./dep", "./sub", "./sub/inner", "@self" } do
        local result = luau.resolveModule(path, "@" .. base .. "/main.luau")
        print(path, "<work>" .. result:sub(#base + 1), result:sub(1, #base) == base)
      end
      """
    When I run neoc run --allow @lute/luau,@lute/process run.luau
    Then it exits with status 0
    And stdout is:
      """
      ./dep	<work>/dep.luau	true
      ./sub	<work>/sub/init.luau	true
      ./sub/inner	<work>/sub/inner.luau	true
      @self	<work>/main.luau	true
      """

  Scenario: An alias from .luaurc, or from .config.luau, names a folder to look in
    Given a file `other/main.luau` containing:
      """
      return 6
      """
    And a file `other/pkg/mod.luau` containing:
      """
      return 7
      """
    And a file `other/.config.luau` containing:
      """
      return { luau = { aliases = { pkg = "./pkg" } } }
      """
    And a file `run.luau` containing:
      """
      local luau = require("@lute/luau")
      local base = (require("@lute/process").cwd():gsub("\\", "/"))
      for _, case in { { "@libs/thing", "/main.luau" }, { "@pkg/mod", "/other/main.luau" } } do
        local result = luau.resolveModule(case[1], "@" .. base .. case[2])
        print(case[1], "<work>" .. result:sub(#base + 1))
      end
      """
    When I run neoc run --allow @lute/luau,@lute/process run.luau
    Then it exits with status 0
    And stdout is:
      """
      @libs/thing	<work>/libs/thing.luau
      @pkg/mod	<work>/other/pkg/mod.luau
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: resolveModule is refused in Lute's words
    One example of each way it fails: a path that names nothing, an alias nobody defined, a path with no valid
    start, a requirer that is not a chunk name of a file, and a missing argument.

    Given a file `run.luau` containing:
      """
      local luau = require("@lute/luau")
      local base = (require("@lute/process").cwd():gsub("\\", "/"))
      local main = "@" .. base .. "/main.luau"
      print(pcall(luau.resolveModule, "./missing", main))
      print(pcall(luau.resolveModule, "@nobody/thing", main))
      print(pcall(luau.resolveModule, "dep", main))
      print(pcall(luau.resolveModule, "./dep", base .. "/main.luau"))
      print(pcall(luau.resolveModule, "./dep"))
      """
    When I run neoc run --allow @lute/luau,@lute/process run.luau
    Then it exits with status 0
    And stdout is:
      """
      false	could not resolve child component "missing"
      false	@nobody is not a valid alias
      false	require path must start with a valid prefix: ./, ../, or @
      false	requirer chunkname must start with '@'
      false	missing argument #2 to 'resolveModule' (string expected)
      """

  @neoc-only
  Scenario: A configuration file that never ends is stopped after two seconds
    Luau's own `require` gives a `.config.luau` two seconds to finish; Lute v1.0.0 sets no limit and never returns. The call is timed with `os.clock`, a monotonic clock in Luau, so the scenario tells 2 s from 1 s or 4 s.
    neoc stops it, so a tool that resolves a path cannot be hung by a folder's configuration (story 030's known
    differences).

    Given a file `loop/.config.luau` containing:
      """
      while true do end
      return {}
      """
    And a file `loop/main.luau` containing:
      """
      return 8
      """
    And a file `run.luau` containing:
      """
      local luau = require("@lute/luau")
      local base = (require("@lute/process").cwd():gsub("\\", "/"))
      local started = os.clock()
      local ok, message = pcall(luau.resolveModule, "@anything/thing", "@" .. base .. "/loop/main.luau")
      local took = os.clock() - started
      print(ok, message, took >= 1.7, took < 3.5)
      """
    When I run neoc run --allow @lute/luau,@lute/process run.luau
    Then it exits with status 0
    And stdout is `false	configuration execution timed out	true	true`

  # untyped: it runs Lute's own checks of refusals, deliberately wrong calls included
  @linux @needs-docker
  @untyped
  Scenario: On Linux the resolutions and the refusals are the same as under Lute in its image
    Given the environment variable `NEOC_ALLOW` is `@lute/luau,@lute/process`
    And a file `run.luau` containing:
      """
      local luau = require("@lute/luau")
      local base = (require("@lute/process").cwd():gsub("\\", "/"))
      local main = "@" .. base .. "/main.luau"
      for _, path in { "./dep", "./sub", "./sub/inner", "@self", "@libs/thing", "./missing", "@nobody/thing", "dep" } do
        local ok, result = pcall(luau.resolveModule, path, main)
        print(path, ok, ok and result:sub(#base + 1) or result)
      end
      print(pcall(luau.resolveModule, "./dep", base .. "/main.luau"))
      print(pcall(luau.resolveModule, "./dep"))
      """
    When I compare the script `run.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr
