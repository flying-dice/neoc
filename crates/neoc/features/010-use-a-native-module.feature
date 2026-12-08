# untyped: every scenario requires a native library, which has no Luau source or definitions to check
@unix
@story-010
@untyped
Feature: Use a native module
  As a core engineer
  I want to require a Rust library through a Luau alias or a relative path
  So that a native module is found as any module is under require-by-string

  Story: [010 Use a native module](../requirements/stories/010-use-a-native-module.md)

  Background:
    Given the native fixture module is at `native/hello_native.LIB`
  @ac-8
  Scenario: An alias to a folder reaches a library in it, granted by its name
    Given a file `.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `main.luau` containing:
      """
      local n = require("@libs/hello_native")
      print(n.greet("neoc"), n.add(2, 3), require("@libs/hello_native") == n)
      """
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 0
    And stdout contains `5	true`
  @ac-8
  Scenario: An alias to the library file reaches it with no extension named
    Given a file `.luaurc` containing:
      """
      { "aliases": { "mine": "./native/hello_native" } }
      """
    And a file `main.luau` containing:
      """
      print(require("@mine").add(1, 1))
      """
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 0
    And stdout is `2`
  @ac-8
  Scenario: Two aliases to one library are one module
    Given a file `.luaurc` containing:
      """
      { "aliases": { "libs": "./native", "mine": "./native/hello_native" } }
      """
    And a file `main.luau` containing:
      """
      print(require("@libs/hello_native") == require("@mine"))
      """
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 0
    And stdout is `true`

  @ac-9
  Scenario: A relative path reaches a library as it reaches a Luau file
    Given a file `main.luau` containing:
      """
      print(require("./native/hello_native").add(4, 4))
      """
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 0
    And stdout is `8`

  @ac-9
  Scenario: A relative path is relative to the requiring file
    Given a file `app/main.luau` containing:
      """
      print(require("../native/hello_native").add(4, 5))
      """
    When I run neoc run --no-prompt --allow hello_native app/main.luau
    Then it exits with status 0
    And stdout is `9`

  @ac-10
  Scenario: The grant is the library's name, not the alias that reached it
    Given a file `.luaurc` containing:
      """
      { "aliases": { "mine": "./native/hello_native" } }
      """
    And a file `main.luau` containing:
      """
      print(require("@mine").add(1, 1))
      """
    When I run neoc run --no-prompt --allow mine main.luau
    Then it exits with status 1
    And stderr says `permission denied for module "hello_native"`

  @ac-10
  Scenario: A script without the grant is refused, naming the library
    Given a file `main.luau` containing:
      """
      print(require("./native/hello_native").add(1, 1))
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stderr says `permission denied for module "hello_native"`
    And stdout does not contain `2`

  @ac-11
  Scenario: A library the alias does not lead to is not found, and the script stops
    Given a file `.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `main.luau` containing:
      """
      print("before")
      require("@libs/absent")
      print("after")
      """
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 1
    And stdout contains `before`
    And stdout does not contain `after`
    And stderr says `could not resolve child component "absent"`
    And stderr does not contain `(ambiguous)`

  @ac-12
  Scenario: A library built for another neoc is refused through an alias, with both ABI strings
    Given the native fixture module built for another neoc is at `stale/hello_native.LIB`
    And a file `.luaurc` containing:
      """
      { "aliases": { "old": "./stale" } }
      """
    And a file `main.luau` containing:
      """
      require("@old/hello_native")
      """
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 1
    And stderr says `was built for`
    And stderr says `Rebuild it against the neoc-module crate that matches this neoc`

  @ac-12
  Scenario: A library with no neoc_module_abi is refused through an alias
    Given the native fixture module with no ABI is at `bare/hello_native.LIB`
    And a file `main.luau` containing:
      """
      require("./bare/hello_native")
      """
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 1
    And stderr says `is not a neoc module`

  @ac-13
  Scenario: A name a Luau file and a library both answer is ambiguous
    Given a file `native/hello_native.luau` containing:
      """
      return { who = "luau" }
      """
    And a file `main.luau` containing:
      """
      require("./native/hello_native")
      """
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 1
    And stderr says `ambiguous`

  @ac-14
  Scenario: A compiled executable carries the library its alias reaches, and runs anywhere
    Given the native fixture module is at `app/native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `app/main.luau` containing:
      """
      print(require("@libs/hello_native").add(20, 22))
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `42`

  @ac-14
  Scenario: A compiled executable's alias leads where it did when built, whatever .luaurc is where it runs
    Given the native fixture module is at `app/native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `app/main.luau` containing:
      """
      print(require("@libs/hello_native").add(20, 22))
      """
    And I have run neoc compile app
    And a file `elsewhere/.luaurc` containing:
      """
      { "aliases": { "libs": "./nothing-here" } }
      """
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `42`

  @ac-14
  Scenario: A Luau file a compiled executable reads from disk keeps the app's aliases
    Given a file `app/neoc.json` containing:
      """
      { "allow": [] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "shared": "./shared" } }
      """
    And a file `app/shared/x.luau` containing:
      """
      return "x"
      """
    And a file `app/lib/util.luau` containing:
      """
      return require("@shared/x")
      """
    And a file `app/main.luau` containing:
      """
      print(require("./lib/util"))
      """
    And I have run neoc compile app
    And I am in the folder `app`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `x`

  @ac-14
  Scenario: A compiled executable reads a .luaurc as Luau does, trailing commas included
    Given the native fixture module is at `app/native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      {
        "aliases": { "libs": "./native", },
      }
      """
    And a file `app/main.luau` containing:
      """
      print(require("@libs/hello_native").add(20, 22))
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `42`

  @ac-14
  Scenario: A compiled executable reads a .luaurc with a // comment after its first key and trailing commas
    Given the native fixture module is at `app/native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      {
        "aliases": { // where the libraries are
          "libs": "./native",
        },
      }
      """
    And a file `app/main.luau` containing:
      """
      print(require("@libs/hello_native").add(20, 22))
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `42`

  @ac-14
  Scenario: An alias key Luau cannot read fails the compiled executable as it fails neoc run
    Given a file `app/neoc.json` containing:
      """
      { "allow": [] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { shared: "./shared" } }
      """
    And a file `app/shared/x.luau` containing:
      """
      return "x"
      """
    And a file `app/main.luau` containing:
      """
      print(require("@shared/x"))
      """
    When I run neoc run --no-prompt app/main.luau
    Then it exits with status 1
    And stderr says `Expected field key at line 1, got 'shared' instead`
    When I run neoc compile app
    Then it exits with status 0
    And stderr says `warning: .luaurc: the runtime cannot read this configuration (Expected field key at line 1, got 'shared' instead)`
    When I run ./app/app
    Then it exits with status 1
    And stderr says `Expected field key at line 1, got 'shared' instead`

  @ac-14
  Scenario: neoc compile carries no library through an alias key Luau cannot read
    Given the native fixture module is at `app/native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { libs: "./native" } }
      """
    And a file `app/main.luau` containing:
      """
      print(require("@libs/hello_native").add(20, 22))
      """
    When I run neoc compile app
    Then it exits with status 1
    And stderr says `warning: .luaurc: the runtime cannot read this configuration (Expected field key at line 1, got 'libs' instead)`
    And stderr says `native module `hello_native` is allowed in neoc.json but is not built`
    And the file `app/app` does not exist

  @ac-14
  Scenario: A folder of the app no script reaches does not change what neoc compile does
    Given a file `app/neoc.json` containing:
      """
      { "allow": [] }
      """
    And a file `app/main.luau` containing:
      """
      print("ran")
      """
    And a file `app/data/.luaurc` containing:
      """
      { "aliases": 
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `ran`

  @ac-14
  Scenario: A compiled executable reaches a library through an alias a .config.luau defines
    Given the native fixture module is at `app/native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.config.luau` containing:
      """
      return { luau = { aliases = { libs = "./native" } } }
      """
    And a file `app/main.luau` containing:
      """
      print(require("@libs/hello_native").add(20, 22))
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `42`

  @ac-14
  Scenario: A compiled executable reaches a library through @self in an init.luau
    Given the native fixture module is at `app/lib/native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/lib/init.luau` containing:
      """
      return require("@self/native/hello_native")
      """
    And a file `app/main.luau` containing:
      """
      print(require("./lib").add(20, 22))
      """
    And I have run neoc compile app
    And I am in the folder `app`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `42`

  @ac-14
  Scenario: One compiled executable reaches a library by its bare name and by an alias
    Given the native fixture module is at `app/native/hello_native.LIB`
    And the environment variable `LUA_CPATH` is `./native/?.so;./native/?.dylib`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `app/main.luau` containing:
      """
      local bare, aliased = require("hello_native"), require("@libs/hello_native")
      print(bare.add(1, 2), aliased.add(3, 4))
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `3	7`

  @ac-14
  Scenario: neoc compile refuses a library its alias reaches that was built for another neoc
    Given the native fixture module built for another neoc is at `app/native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `app/main.luau` containing:
      """
      require("@libs/hello_native")
      """
    When I run neoc compile app
    Then it exits with status 1
    And stderr says `was built for`
    And the file `app/app` does not exist

  @ac-14
  Scenario: neoc compile carries nothing an alias reaches outside the app's folder
    Given the native fixture module is at `native/hello_native.LIB`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "libs": "../native" } }
      """
    And a file `app/main.luau` containing:
      """
      require("@libs/hello_native")
      """
    When I run neoc compile app
    Then it exits with status 1
    And stderr says `native module `hello_native` is allowed in neoc.json but is not built`

  @ac-14
  Scenario: One compiled executable reaches one library by its bare name and another by an alias
    Given the native fixture module's build b is at `app/build/hello_native.LIB`
    And the native fixture module is at `app/native/hello_native.LIB`
    And the environment variable `LUA_CPATH` is `./build/?.so;./build/?.dylib`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `app/main.luau` containing:
      """
      local bare, aliased = require("hello_native"), require("@libs/hello_native")
      print(bare.build, aliased.build)
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `b	a`

  @ac-14
  Scenario: The bare name's library stays first in an executable when an alias also reaches it
    Given the native fixture module is at `app/a/hello_native.LIB`
    And the native fixture module's build b is at `app/z/hello_native.LIB`
    And the environment variable `LUA_CPATH` is `./z/?.so;./z/?.dylib`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "a": "./a", "z": "./z" } }
      """
    And a file `app/main.luau` containing:
      """
      local first, z = require("@a/hello_native"), require("@z/hello_native")
      print(require("hello_native").build, first.build, z.build)
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `b	a	b`

  @ac-14
  Scenario: neoc compile of an alias-only app never looks at package.cpath
    Given the native fixture module built for another neoc is at `app/build/hello_native.LIB`
    And the native fixture module is at `app/native/hello_native.LIB`
    And the environment variable `LUA_CPATH` is `./build/?.so;./build/?.dylib`
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `app/main.luau` containing:
      """
      print(require("@libs/hello_native").add(20, 22))
      """
    And I have run neoc compile app
    And I am in the folder `elsewhere`
    When I run ./app/app
    Then it exits with status 0
    And stdout is `42`

  @ac-14
  Scenario: neoc compile refuses to carry more than a package may hold
    Given a file `app/native/hello_native.LIB` of 33 MiB
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `app/main.luau` containing:
      """
      require("@libs/hello_native")
      """
    When I run neoc compile app
    Then it exits with status 1
    And stderr says `the executable's files would be over 32 MiB`
    And the file `app/app` does not exist

  @ac-14
  Scenario: neoc compile stops at the bound on the Luau files it reads to find libraries
    Given a file `app/lib/big.luau` of 33 MiB
    And a file `app/neoc.json` containing:
      """
      { "allow": [] }
      """
    And a file `app/main.luau` containing:
      """
      if false then require("./lib/big") end
      print("ran")
      """
    When I run neoc compile app
    Then it exits with status 1
    And stderr says `lib/big.luau: the Luau files neoc compile reads to find the app's libraries would be over 32 MiB`
    And the file `app/app` does not exist

  @ac-14
  Scenario: neoc compile reads no .luaurc above the app's folder, as neoc run in the app reads none
    Given the native fixture module is at `app/native/hello_native.LIB`
    And a file `.luaurc` containing:
      """
      { "aliases": { "libs": "./app/native" } }
      """
    And a file `app/neoc.json` containing:
      """
      { "allow": ["hello_native"] }
      """
    And a file `app/main.luau` containing:
      """
      print(require("@libs/hello_native").add(20, 22))
      """
    When I run neoc compile app
    Then it exits with status 1
    And stderr says `native module `hello_native` is allowed in neoc.json but is not built`
    And the file `app/app` does not exist
    Given I am in the folder `app`
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stderr says `@libs is not a valid alias`

  @ac-14
  Scenario: An executable a script built before carried files reaches a library where it runs, as before
    Given the native fixture module is at `native/hello_native.LIB`
    And a file `.luaurc` containing:
      """
      { "aliases": { "libs": "./native" } }
      """
    And a file `main.luau` containing:
      """
      print(require("@libs/hello_native").add(2, 2))
      """
    And a file `build.luau` containing:
      """
      assert(require("@neoc/compile").bundle({ entrypoint = "main.luau", output = "built" }))
      """
    And I have run neoc run --no-prompt --allow @neoc/compile,hello_native build.luau
    When I run ./built
    Then it exits with status 0
    And stdout is `4`
