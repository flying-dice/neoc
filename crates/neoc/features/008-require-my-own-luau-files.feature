@story-008
Feature: Require my own Luau files
  As a product engineer
  I want to split a program into files and require them by name
  So that I can structure code the way I do in any Lua project

  Story: [008 Require my own Luau files](../requirements/stories/008-require-my-own-luau-files.md)

  @ac-1
  Scenario Outline: require("greet") tries .luau, .lua, /init.luau and /init.lua in that order
    Given these files each return their own path: <present>
    And a file `main.luau` containing:
      """
      print(require("greet"))
      """
    When I run neoc run main.luau
    Then it exits with status 0
    And stdout is `<loaded>`
    # As a user I expect it to finish within 4,001 ms: ceil(5 x 800.0 ms), the accepted median of test_require_tries_luau_lua_init_luau_init_lua_in_that_order
    And it finishes within 4001 ms

    Examples:
      | present                                                   | loaded           |
      | greet.luau, greet.lua, greet/init.luau, greet/init.lua    | greet.luau       |
      | greet.lua, greet/init.luau, greet/init.lua                | greet.lua        |
      | greet/init.luau, greet/init.lua                           | greet/init.luau  |
      | greet/init.lua                                            | greet/init.lua   |

  @ac-2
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
    # As a user I expect it to finish within 1,893 ms: ceil(5 x 378.5 ms), the accepted median of test_the_root_is_the_working_directory_not_the_scripts_folder
    And it finishes within 1893 ms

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
    # As a user I expect it to finish within 1,893 ms: ceil(5 x 378.5 ms), the accepted median of test_the_root_is_the_working_directory_not_the_scripts_folder
    And it finishes within 1893 ms

  @ac-3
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
    # As a user I expect it to finish within 989 ms: ceil(5 x 197.7 ms), the accepted median of test_a_dotted_name_is_a_folder_path
    And it finishes within 989 ms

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
    # As a user I expect it to finish within 917 ms: ceil(5 x 183.3 ms), the accepted median of test_a_file_runs_once_and_later_requires_return_the_same_value
    And it finishes within 917 ms

  @ac-5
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
    # As a user I expect it to finish within 998 ms: ceil(5 x 199.5 ms), the accepted median of test_a_module_that_returns_nothing_is_stored_as_true
    And it finishes within 998 ms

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
    # As a user I expect it to finish within 1,033 ms: ceil(5 x 206.4 ms), the accepted median of test_a_require_cycle_is_an_error
    And it finishes within 1033 ms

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
    # As a user I expect it to finish within 1,023 ms: ceil(5 x 204.4 ms), the accepted median of test_a_name_with_a_slash_backslash_or_colon_is_never_looked_up_as_a_file
    And it finishes within 1023 ms

    Examples:
      | name |
      | ../x |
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
    # As a user I expect it to finish within 1,023 ms: ceil(5 x 204.4 ms), the accepted median of test_a_name_with_a_slash_backslash_or_colon_is_never_looked_up_as_a_file
    And it finishes within 1023 ms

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
    When I run neoc run main.luau --no-prompt
    Then it exits with status 0
    And stdout is `local`
    # As a user I expect it to finish within 994 ms: ceil(5 x 198.8 ms), the accepted median of test_a_local_luau_file_loads_with_no_prompt_and_no_allow
    And it finishes within 994 ms

  @ac-8
  Scenario: What a local file requires itself is still checked
    Given a file `local_mod.luau` containing:
      """
      local fs = require("std:fs")
      return "local"
      """
    And a file `main.luau` containing:
      """
      print(require("local_mod"))
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `permission denied for module "std:fs"`
    # As a user I expect it to finish within 1,971 ms: ceil(5 x 394.1 ms), the accepted median of test_what_a_local_file_requires_is_still_checked
    And it finishes within 1971 ms

  @ac-8
  Scenario: What a local file requires loads once it is allowed
    Given a file `local_mod.luau` containing:
      """
      local fs = require("std:fs")
      return "local"
      """
    And a file `main.luau` containing:
      """
      print(require("local_mod"))
      """
    When I run neoc run main.luau --allow std:fs
    Then it exits with status 0
    And stdout is `local`
    # As a user I expect it to finish within 1,971 ms: ceil(5 x 394.1 ms), the accepted median of test_what_a_local_file_requires_is_still_checked
    And it finishes within 1971 ms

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
    # As a user I expect it to finish within 2,080 ms: ceil(5 x 415.9 ms), the accepted median of test_a_missing_module_lists_each_place_tried
    And it finishes within 2080 ms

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
    # As a user I expect it to finish within 2,080 ms: ceil(5 x 415.9 ms), the accepted median of test_a_missing_module_lists_each_place_tried
    And it finishes within 2080 ms

  @ac-10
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
    # As a user I expect it to finish within 991 ms: ceil(5 x 198.1 ms), the accepted median of test_a_faulty_module_names_the_module_and_its_file_and_is_not_remembered
    And it finishes within 991 ms

  @ac-10
  Scenario: A module that failed with a syntax fault is not remembered as loaded, and loads once it is fixed
    Given a file `broken_syntax.luau` containing:
      """
      local x = = 1
      """
    And a file `main.luau` containing:
      """
      local fs = require("std:fs")
      print("first:" .. tostring(pcall(require, "broken_syntax")))
      print("loaded:" .. tostring(package.loaded.broken_syntax))
      print("again:" .. tostring(pcall(require, "broken_syntax")))
      fs.write("broken_syntax.luau", "return 'fixed'")
      print("fixed:" .. require("broken_syntax"))
      """
    When I run neoc run main.luau --allow std:fs
    Then stdout is:
      """
      first:false
      loaded:nil
      again:false
      fixed:fixed
      """
    # As a user I expect it to finish within 991 ms: ceil(5 x 198.1 ms), the accepted median of test_a_faulty_module_names_the_module_and_its_file_and_is_not_remembered
    And it finishes within 991 ms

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
    # As a user I expect it to finish within 991 ms: ceil(5 x 198.1 ms), the accepted median of test_a_faulty_module_names_the_module_and_its_file_and_is_not_remembered
    And it finishes within 991 ms

  @ac-10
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
    # As a user I expect it to finish within 991 ms: ceil(5 x 198.1 ms), the accepted median of test_a_faulty_module_names_the_module_and_its_file_and_is_not_remembered
    And it finishes within 991 ms
