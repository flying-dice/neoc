@story-008
Feature: Require my own Luau files
  As a product engineer
  I want to split a program into files and require them by name
  So that I can structure code the way I do in any Lua project

  Story: [008 Require my own Luau files](../requirements/stories/008-require-my-own-luau-files.md)

  # untyped: it requires by name through `package.path`, which luau-lsp does not follow
  @ac-1
  @untyped
  Scenario Outline: require("greet") tries .luau, .lua, /init.luau and /init.lua in that order
    Given these files each return their own path: <present>
    And a file `main.luau` containing:
      """
      print(require("greet"))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `<loaded>`

    Examples:
      | present                                                   | loaded           |
      | greet.luau, greet.lua, greet/init.luau, greet/init.lua    | greet.luau       |
      | greet.lua, greet/init.luau, greet/init.lua                | greet.lua        |
      | greet/init.luau, greet/init.lua                           | greet/init.luau  |
      | greet/init.lua                                            | greet/init.lua   |

  # untyped: it requires by name through `package.path`, which luau-lsp does not follow
  @ac-2
  @untyped
  Scenario: A file does not find its neighbour by bare name, only from the working directory
    Given a file `sub/main.luau` containing:
      """
      print("bare", (pcall(require, "neighbour")))
      print(require("sub.neighbour"))
      """
    And a file `sub/neighbour.luau` containing:
      """
      return "found"
      """
    When I run neoc run sub/main.luau
    Then it exits with status 0
    And stdout is:
      """
      bare	false
      found
      """

  @ac-2
  Scenario: Run from the folder itself, the bare name is found
    Given a file `sub/neighbour.luau` containing:
      """
      return "found"
      """
    And a file `sub/inside.luau` containing:
      """
      print(require("neighbour"))
      """
    And I am in the folder `sub`
    When I run neoc run inside.luau
    Then it exits with status 0
    And stdout is `found`

  # untyped: it requires by name through `package.path`, which luau-lsp does not follow
  @ac-3
  @untyped
  Scenario: A dot in the name is a folder separator
    Given a file `a/b.luau` containing:
      """
      return "a/b.luau"
      """
    And a file `a/c/d.luau` containing:
      """
      return "a/c/d.luau"
      """
    And a file `main.luau` containing:
      """
      print(require("a.b"))
      print(require("a.c.d"))
      """
    When I run neoc run main.luau
    Then stdout is:
      """
      a/b.luau
      a/c/d.luau
      """

  @ac-4
  Scenario: A file runs once and every later require returns the same value
    Given a file `once.luau` containing:
      """
      print("running once")
      return { n = 1 }
      """
    And a file `main.luau` containing:
      """
      local a = require("once")
      local b = require("once")
      print(a == b, package.loaded.once == a)
      """
    When I run neoc run main.luau
    Then stdout is:
      """
      running once
      true	true
      """

  # untyped: its module deliberately returns nothing, and it is required by name through `package.path`, which luau-lsp does not follow
  @ac-5
  @untyped
  Scenario: A module that returns nothing is stored as true
    Given a file `quiet.luau` containing:
      """
      local x = 1
      """
    And a file `main.luau` containing:
      """
      print(require("quiet"), package.loaded.quiet)
      """
    When I run neoc run main.luau
    Then stdout is:
      """
      true	true
      """

  @ac-6
  Scenario: A require cycle is an error
    Given a file `one.luau` containing:
      """
      require("two")
      """
    And a file `two.luau` containing:
      """
      require("one")
      """
    And a file `main.luau` containing:
      """
      require("one")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `loop or previous error loading module`

  @ac-7
  Scenario Outline: A name with a slash or backslash is a path, never looked up as a file
    Given a file `x.luau` containing:
      """
      return "x"
      """
    And a file `a/b.luau` containing:
      """
      return "a/b"
      """
    And a file `main.luau` containing:
      """
      print(select(2, pcall(require, [[<name>]])))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout contains `'<name>' is a path, not a module name: use dots for folders`

    # A name that starts with ./, ../ or @ is a path for Luau's require-by-string instead (story 031).
    Examples:
      | name |
      | a/b  |
      | a\\b |

  # a file name may not hold a colon on Windows
  @ac-7 @unix
  Scenario: A name with a colon is not looked up as a file either
    Given a file `foo:bar.luau` containing:
      """
      return "colon file"
      """
    And a file `main.luau` containing:
      """
      print(pcall(require, "foo:bar"))
      """
    When I run neoc run main.luau
    Then stdout does not contain `colon file`

  @ac-8
  Scenario: A local file loads with no prompt and no entry in allow
    Given a file `local_mod.luau` containing:
      """
      return "local"
      """
    And a file `main.luau` containing:
      """
      print(require("local_mod"))
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `local`

  @ac-8
  Scenario: What a local file requires itself is still checked
    Given a file `local_mod.luau` containing:
      """
      local fs = require("@neoc/fs")
      return "local"
      """
    And a file `main.luau` containing:
      """
      print(require("local_mod"))
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `permission denied for module "@neoc/fs"`

  @ac-8
  Scenario: What a local file requires loads once it is allowed
    Given a file `local_mod.luau` containing:
      """
      local fs = require("@neoc/fs")
      return "local"
      """
    And a file `main.luau` containing:
      """
      print(require("local_mod"))
      """
    When I run neoc run --allow @neoc/fs main.luau
    Then it exits with status 0
    And stdout is `local`

  # the default package.cpath names the Unix library extensions
  @ac-9 @unix
  Scenario: A missing module lists each place tried, in loader order
    Given a file `main.luau` containing:
      """
      print(select(2, pcall(require, "nothing_here")))
      """
    When I run neoc run main.luau
    Then stdout contains these in order:
      """
      no field package.preload['nothing_here']
      no file './nothing_here.luau'
      no file './nothing_here.lua'
      no file './nothing_here/init.luau'
      no file './nothing_here/init.lua'
      no file './nothing_here.so'
      no file './nothing_here.dylib'
      """

  @ac-9
  Scenario: A missing module lists the places of a custom package.path and package.cpath
    Given a file `main.luau` containing:
      """
      package.path = "./one/?.luau;./two/?.luau"
      package.cpath = "./c/?.so"
      print(select(2, pcall(require, "zzz")))
      """
    When I run neoc run main.luau
    Then stdout contains these in order:
      """
      no file './one/zzz.luau'
      no file './two/zzz.luau'
      no file './c/zzz.so'
      """

  # untyped: its module deliberately does not parse: what is tested is how the failure is reported
  @ac-10
  @untyped
  Scenario: A module with a syntax fault names the module and its file
    Given a file `broken_syntax.luau` containing:
      """
      local x = = 1
      """
    And a file `main.luau` containing:
      """
      print(select(2, pcall(require, "broken_syntax")))
      """
    When I run neoc run main.luau
    Then stdout contains `broken_syntax`
    And stdout contains `./broken_syntax.luau`

  # untyped: its module deliberately does not parse: what is tested is how the failure is reported
  @ac-10
  @untyped
  Scenario: A module that failed with a syntax fault is not remembered as loaded, and loads once it is fixed
    Given a file `broken_syntax.luau` containing:
      """
      local x = = 1
      """
    And a file `main.luau` containing:
      """
      local fs = require("@neoc/fs")
      print("first:" .. tostring(pcall(require, "broken_syntax")))
      print("loaded:" .. tostring(package.loaded.broken_syntax))
      print("again:" .. tostring(pcall(require, "broken_syntax")))
      fs.write("broken_syntax.luau", "return 'fixed'")
      print("fixed:" .. require("broken_syntax"))
      """
    When I run neoc run --allow @neoc/fs main.luau
    Then stdout is:
      """
      first:false
      loaded:nil
      again:false
      fixed:fixed
      """

  @ac-10
  Scenario: A module with a run-time fault names the module and the fault
    Given a file `broken_run.luau` containing:
      """
      error("boom")
      """
    And a file `main.luau` containing:
      """
      print(select(2, pcall(require, "broken_run")))
      """
    When I run neoc run main.luau
    Then stdout contains `broken_run`
    And stdout contains `boom`

  # decision 034: a typed error is a table; Lute turns any non-string module error into a generic string
  @ac-10
  Scenario: A module that raises a typed error table hands that table to the caller's pcall
    Given a file `config.luau` containing:
      """
      local fs = require("@neoc/fs")
      return assert(fs.read("missing.json"))
      """
    And a file `main.luau` containing:
      """
      local ok, err = pcall(require, "./config")
      print(ok, type(err), type(err) == "table" and err.kind)
      """
    When I run neoc run --allow @neoc/fs main.luau
    Then it exits with status 0
    And stdout is `false	table	not_found`

  # untyped: its module deliberately fails, and it requires it again by name through `package.path`, which luau-lsp does not follow
  @ac-10
  @untyped
  Scenario: A module that failed is not remembered as loaded, so asking again runs it again
    Given a file `broken_run.luau` containing:
      """
      print("running")
      error("boom")
      """
    And a file `main.luau` containing:
      """
      pcall(require, "broken_run")
      print("loaded:" .. tostring(package.loaded.broken_run))
      print("again:" .. tostring(pcall(require, "broken_run")))
      """
    When I run neoc run main.luau
    Then stdout is:
      """
      running
      loaded:nil
      running
      again:false
      """
