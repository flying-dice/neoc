@story-032 @needs-luau-lsp
Feature: Every runtime API is typed in my editor
  As a script author or a coding agent
  I want every runtime API typed
  So that my editor and my agent never have to guess a function's shape

  Story: [032 Every runtime API is typed in my editor](../requirements/stories/032-every-runtime-api-is-typed.md)

  luau-lsp checks the way an editor opened on the project does: the `.luaurc` the project holds, and the platform,
  solver and definitions files its `.vscode/settings.json` names.

  @ac-1 @ac-3
  Scenario Outline: A project neoc init writes is typed with nothing more to set up
    Given I have run neoc init proj --kind <kind>
    And a file `proj/typed.luau` containing:
      """
      --!strict
      local fs = require("@neoc/fs")
      local url = require("@neoc/url")
      local lfs = require("@lute/fs")
      local _exists: boolean = lfs.exists("x")
      local _meta: fs.Metadata? = nil
      local _args: { string } = _NEOC_ARGS or {}
      local u = assert(url.parse("https://example.com"))
      local _scheme: string = u.scheme
      """
    And a file `proj/wrong.luau` containing:
      """
      --!strict
      local url = require("@neoc/url")
      local u = assert(url.parse("https://example.com"))
      u.scheme = "http"
      local _n: number = require("@lute/fs").exists("x")
      """
    When luau-lsp checks every script in `proj` with the project's editor settings
    Then luau-lsp finds type errors at these lines, and no others:
      | wrong.luau:4 |
      | wrong.luau:5 |

    Examples:
      | kind     |
      | app      |
      | luau-lib |

  @ac-3
  Scenario: neoc types writes the set this neoc carries, replacing the folder whole
    Given a file `proj/.neoc/types/stale.luau` containing:
      """
      -- written by an older neoc
      """
    When I run neoc types proj
    Then it exits with status 0
    And stdout contains `type definition files in`
    And the file `proj/.neoc/types/stale.luau` does not exist
    And the file `proj/.neoc/types/neoc/fs.luau` exists
    And the file `proj/.neoc/types/lute/fs.luau` exists
    And the file `proj/.neoc/types/globals.d.luau` exists
    And the file `proj/.neoc/types/VERSION` exists

  @ac-3
  Scenario: What neoc types writes checks a script with a project's settings
    Given a file `proj/.luaurc` containing:
      """
      {"languageMode": "strict", "aliases": {"neoc": "./.neoc/types/neoc", "lute": "./.neoc/types/lute"}}
      """
    And a file `proj/.vscode/settings.json` containing:
      """
      {
        "luau-lsp.platform.type": "standard",
        "luau-lsp.fflags.enableNewSolver": true,
        "luau-lsp.types.definitionFiles": {"neoc": ".neoc/types/globals.d.luau"}
      }
      """
    And a file `proj/main.luau` containing:
      """
      --!strict
      local task = require("@neoc/task")
      local base64 = require("@neoc/base64")
      local _ = task.spawn(function() end)
      local _ = task.spawn(function()
        return 1, 2
      end)
      local decoded: string = base64.decode("aGk=")
      """
    And I have run neoc types proj
    When luau-lsp checks every script in `proj` with the project's editor settings
    Then luau-lsp finds type errors at these lines, and no others:
      | main.luau:8 |
