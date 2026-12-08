@story-032 @needs-luau-lsp @needs-lute
Feature: Every runtime API is typed in my editor
  As a script author or a coding agent
  I want every runtime API typed
  So that my editor and my agent never have to guess a function's shape

  Story: [032 Every runtime API is typed in my editor](../requirements/stories/032-every-runtime-api-is-typed.md)

  The type definitions ship outside the runtime, as the `neoc-types` package a project installs with `lute pkg install`
  (decision 040). Here the pinned Lute's `lute pkg install` installs it in a project `neoc init` wrote, from a stand-in
  for GitHub that serves this checkout's types as the archive of the revision the project pins, and nothing else (a
  development build pins its commit; the release workflow installs a release's `types-v` tag from GitHub itself). luau-lsp checks the way an editor opened on the project does: the `.luaurc` the project holds, and the platform,
  solver and definitions files its `.vscode/settings.json` names.

  # untyped: it holds a script with deliberate type errors, which luau-lsp must find: the scenario checks that itself
  @ac-1 @ac-3
  @untyped
  Scenario Outline: A project neoc init writes is typed with nothing more to set up
    Given I have run neoc init proj --kind <kind>
    And the types package is installed in `proj` with the pinned Lute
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
  Scenario: neoc init pins the types package to its own version and says how to install it
    When I run neoc init proj --kind app
    Then it exits with status 0
    And stdout contains `run `lute pkg install` in proj`
    And the file `proj/loom.config.luau` mentions `name = "neoc-types"`
    And the file `proj/loom.config.luau` mentions `source = "https://github.com/flying-dice/neoc"`
    And the file `proj/.luaurc` mentions `"./Packages/neoc-types@`

  # untyped: its script holds a deliberate type error, which luau-lsp must find: the scenario checks that itself
  @ac-3
  @untyped
  Scenario: A task body and a fallible call check as the runtime has them
    Given I have run neoc init proj --kind app
    And the types package is installed in `proj` with the pinned Lute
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
    When luau-lsp checks every script in `proj` with the project's editor settings
    Then luau-lsp finds type errors at these lines, and no others:
      | main.luau:8 |
