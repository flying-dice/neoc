# untyped: the scenarios resolve packages installed by the CLI, which the static projection cannot run
@story-040 @untyped
Feature: Install a package by name
  As a neoc developer
  I want to install a Luau or native package with one command, by its name
  So that my project can require it without my editing aliases or fetching files by hand

  Story: [040 Install a package by name](../requirements/stories/040-install-a-package-by-name.md)

  @ac-1
  Scenario: Install a Luau package and use its dependencies without editing aliases
    Given a file `.luaurc` containing:
      """
      { "aliases": { "local-code": "./local-code" } }
      """
    And a file `local-code/value.luau` containing:
      """
      return "local alias kept"
      """
    And a file `main.luau` containing:
      """
      local find = require("@FlipbookBatteries/src/find")
      local base64 = require("./Packages/Lute@v1.0.0/batteries/base64")
      print(type(find), buffer.tostring(base64.encode(buffer.fromstring("loom"))))
      print(require("@local-code/value"))
      """
    When I run neoc install FlipbookBatteries
    Then it exits with status 0
    When I run neoc run --no-prompt --allow @lute/fs,@lute/process,@lute/system main.luau
    Then it exits with status 0
    And stdout contains `bG9vbQ==`
    And stdout contains `local alias kept`
    Then the file `loom.config.luau` mentions `flipbook-labs/flipbook-batteries`
    When I run neoc build
    Then it exits with status 0
    When I run neoc install nonexistent-short-name
    Then it exits with status 1
    And stderr says `nonexistent-short-name`
    When I run neoc run --no-prompt --allow @lute/fs,@lute/process,@lute/system main.luau
    Then it exits with status 0
    And stdout contains `local alias kept`

  @ac-2 @unix
  Scenario: Install a native package by the same command and load it with a grant
    Given a file `main.luau` containing:
      """
      assert(require("@hyper") ~= nil)
      print("hyper loaded")
      """
    When I run neoc install hyper
    Then it exits with status 0
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stderr says `permission denied`
    When I run neoc run --no-prompt --allow hyper main.luau
    Then it exits with status 0
    And stdout is `hyper loaded`
    When I run neoc build
    Then it exits with status 0

  @ac-1 @ac-2 @ac-035-7 @unix
  Scenario: Install a Luau greeting package that declares a separate native dependency
    Given the Luau greeting release depends on a native greetings library
    And a file `main.luau` containing:
      """
      print(require("@greeting")("world"))
      """
    When I run neoc install example/greeting@v1
    Then it exits with status 0
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stderr says `permission denied`
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 0
    And stdout is `hello, world`

  @ac-2 @windows
  Scenario: A Windows project refuses native releases
    When I run neoc install hyper
    Then it exits with status 1
    And stderr says `native modules are not supported on Windows`

  @ac-6
  Scenario: Install from a release mirror that rejects any GitHub credential
    Given the environment variable `GH_TOKEN` is `fixture-only`
    And the environment variable `GITHUB_TOKEN` is `fixture-fallback`
    And the paint release depends on pigment under the alias batteries
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` mentions `example/paint`

  @ac-1 @ac-3
  Scenario: Reuse a Loom dependency whose GitHub URL uses the Git clone spelling
    Given the paint release depends on pigment under the alias batteries
    And a file `loom.config.luau` containing:
      """
      return {package={name="app", version="0.1.0", dependencies={paint={sourceKind="github", source="https://github.com/Example/Paint.git/",rev="v1.2.3"}}}}
      """
    And a file `main.luau` containing:
      """
      print(require("@paint"))
      """
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` mentions `https://github.com/Example/Paint.git/`
    Given I record the file `loom.config.luau`
    And I record the file `.luaurc`
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` matches its recorded bytes
    And the file `.luaurc` matches its recorded bytes
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `ultramarine`

  @ac-3 @windows
  Scenario: Undo a partial install when the last configuration file is read-only
    Given the paint release depends on pigment under the alias batteries
    And a file `loom.config.luau` containing:
      """
      return {package={name="app",version="0.1.0"}}
      """
    And a file `.luaurc` containing:
      """
      {"aliases":{"ours":"./value"}}
      """
    And a file `value.luau` containing:
      """
      return "still available"
      """
    And a file `main.luau` containing:
      """
      print(require("@ours"))
      """
    And I record the file `loom.config.luau`
    And I record the file `.luaurc`
    And the alias file is read-only
    When I run neoc install example/paint
    Then it exits with status 1
    And stderr says `.luaurc`
    And the file `loom.config.luau` matches its recorded bytes
    And the file `.luaurc` matches its recorded bytes
    And the file `Packages` does not exist
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `still available`
    Given the alias file is writable
    When I run neoc install example/paint
    Then it exits with status 0

  @ac-3
  Scenario: A retry refuses to overwrite a local change to a shared dependency
    Given the paint release depends on pigment under the alias batteries
    And a file `main.luau` containing:
      """
      print(require("@paint"))
      """
    When I run neoc install example/paint
    Then it exits with status 0
    Given I record the file `loom.config.luau`
    And I record the file `.luaurc`
    And a file `Packages/pigment@one/init.luau` containing:
      """
      return "local paint"
      """
    When I run neoc install example/paint
    Then it exits with status 1
    And stderr says `Packages/pigment@one already exists with different contents`
    And the file `loom.config.luau` matches its recorded bytes
    And the file `.luaurc` matches its recorded bytes
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `local paint`

  @ac-3
  Scenario Outline: A failed lookup leaves the existing app usable
    Given the package host has incomplete releases
    And a file `main.luau` containing:
      """
      print("working")
      """
    When I run neoc install <package>
    Then it exits with status 1
    And stderr says `<diagnostic>`
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist
    And the file `.luaurc` does not exist
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `working`

    Examples:
      | package           | diagnostic               |
      | team/tool         | 404                      |
      | team/tool@v1      | release names v2         |
      | team/tool@v3      | release tags/v3          |
      | team/tool@main    | expected a source zip    |
      | team/tool@binary  | publish a native release |

  @ac-1 @ac-3
  Scenario Outline: Seal and install with an existing JSON alias file starting with a comment
    Given the paint release depends on pigment under the alias batteries
    And a file `main.luau` containing:
      """
      print(require("@local-code") .. " " .. require("@paint"))
      """
    And a file `local-code.luau` containing:
      """
      return "original"
      """
    When I run neoc install example/paint
    Then it exits with status 0
    Given a file `.luaurc` containing:
      """
      <comment>
      { "aliases": { "local-code": "./local-code" } }
      """
    And I record the file `.luaurc`
    When I run neoc build
    Then it exits with status 0
    And the file `.luaurc` matches its recorded bytes
    When I run neoc install example/paint
    Then it exits with status 0
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `original ultramarine`

    Examples:
      | comment               |
      | // Project aliases    |
      | /* Project aliases */ |

  @ac-3 @ac-5
  Scenario: Keep computed aliases and run the installed dependency offline, including from its sealed archive
    Given the paint release depends on pigment under the alias batteries
    And a file `.config.luau` containing:
      """
      local name = "helper"
      return { luau = { aliases = { [name] = "./helper" } } }
      """
    And a file `helper.luau` containing:
      """
      return "old alias"
      """
    And a file `main.luau` containing:
      """
      print(require("@helper"))
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `old alias`
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `.luaurc` does not exist
    Given I record the file `loom.config.luau`
    And a file `Packages/pigment@one/.gitignore` containing:
      """
      tmp/
      """
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` matches its recorded bytes
    Given a file `main.luau` containing:
      """
      print(require("@helper") .. " " .. require("@paint"))
      """
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `old alias ultramarine`
    When I run neoc build
    Then it exits with status 0
    When I execute the sealed app from dist
    Then it exits with status 0
    And stdout is `old alias ultramarine`

  @ac-3
  Scenario: Refuse a release with the wrong checksum and keep my project working
    Given the colour native release has a wrong checksum
    And a file `.luaurc` containing:
      """
      {"aliases":{"ours":"./value"}}
      """
    And a file `neoc.json` containing:
      """
      {"allow":[]}
      """
    And I record the file `.luaurc`
    And I record the file `neoc.json`
    And a file `value.luau` containing:
      """
      return "unchanged"
      """
    And a file `main.luau` containing:
      """
      print(require("@ours"))
      """
    When I run neoc install example/colour@1.2.3 --target linux_x64
    Then it exits with status 1
    And stderr says `checksum does not match`
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist
    And the file `.luaurc` matches its recorded bytes
    And the file `neoc.json` matches its recorded bytes
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `unchanged`

  @ac-4
  Scenario: Install into a fresh app and keep the editor definitions at the scaffold's pinned paths
    When I run neoc init consumer --kind app
    Then it exits with status 0
    Given I am in the folder `consumer`
    And the tool release and the scaffold's pinned editor definitions are available
    And I record the file `consumer/.vscode/settings.json`
    When I run neoc install example/tool@v1
    Then it exits with status 0
    And the editor definitions are installed at the scaffold's aliases without unrelated repository files
    And the file `consumer/.vscode/settings.json` matches its recorded bytes
    Given a file `consumer/main.luau` containing:
      """
      print(require("@tool"))
      """
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `painted`
    When I run neoc build
    Then it exits with status 0

  @ac-5
  Scenario: Refuse a checksummed native library exporting another package's entry
    Given the colour native release is checksummed but exports luaopen_wrong
    When I run neoc install example/colour@v1.2.3 --target linux_x64
    Then it exits with status 1
    And stderr says `luaopen_colour`
    And the file `Packages` does not exist

  @ac-2 @ac-3
  Scenario Outline: Refuse an unusable native release before changing a consumer's project
    Given a native release with <defect>
    And a file `.luaurc` containing:
      """
      {"aliases":{"local":"./mine"}}
      """
    And I record the file `.luaurc`
    When I run neoc install example/colour@v1.2.3 --target <target>
    Then it exits with status 1
    And stderr says `<diagnostic>`
    And the file `.luaurc` matches its recorded bytes
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist

    Examples:
      | defect                   | target      | diagnostic                       |
      | only a health report     | linux_arm64 | expected one native archive      |
      | only a checksum          | macos_arm64 | expected one native archive      |
      | a Linux archive          | windows_x64 | not supported on Windows         |
      | no published checksum    | linux_x64   | missing neoc-colour              |
      | an invalid library name  | linux_x64   | not a native module identifier   |
      | an oversized checksum    | linux_x64   | download exceeds 4096 bytes      |
      | another archive's digest | linux_x64   | expected one sha256 naming       |
      | a truncated archive      | linux_x64   | tar.gz                           |
      | an uncompressed archive  | linux_x64   | expected a gzip archive          |
      | an unreadable manifest   | linux_x64   | manifest.json                    |
      | a stale release manifest | linux_x64   | contents disagree                |
      | an absent library        | linux_x64   | missing neoc-colour.so           |
      | a text library           | linux_x64   | binary is not a native library   |

  @ac-1 @ac-3
  Scenario Outline: Report the specific source package failure before creating project files
    Given the package host has incomplete releases
    When I run neoc install team/tool@<pin>
    Then it exits with status 1
    And stderr says `<diagnostic>`
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist

    Examples:
      | pin           | diagnostic                      |
      | corrupt       | team/tool@corrupt               |
      | syntax        | loom.config.luau                |
      | shape         | loom.config.luau                |
      | local         | unsupported source kind         |
      | other-host    | needs a public GitHub source    |
      | invalid-alias | invalid repository, package name |

  @ac-3
  Scenario Outline: Refuse incompatible project files and retain the consumer's changes
    Given the paint release depends on pigment under the alias batteries
    And the project contains <obstacle>
    And I record the file `<preserved>`
    When I run neoc install example/paint
    Then it exits with status 1
    And stderr says `<diagnostic>`
    And the file `<preserved>` matches its recorded bytes
    And the file `Packages/paint@v1.2.3` does not exist

    Examples:
      | obstacle                       | preserved                         | diagnostic                     |
      | an invalid UTF-8 alias file    | .luaurc                           | .luaurc                        |
      | an oversized alias file        | .luaurc                           | at most 256 KiB                |
      | a directory at the lock path   | .neoc-install.lock/mine           | expected a regular             |
      | a file at the Packages path    | Packages                          | project-local directory        |
      | a file at the dependency path  | Packages/pigment@one              | different contents             |
      | an extra installed source file | Packages/pigment@one/extra.luau   | different contents             |
      | a renamed installed entry      | Packages/pigment@one/renamed.luau | different contents             |
      | an alias pointing elsewhere    | .luaurc                           | already points elsewhere       |
      | a different installed dependency name | loom.config.luau                | already names another dependency |
      | a different declared source    | loom.config.luau                  | already names another dependency |

  @ac-1 @ac-3
  Scenario Outline: Reject conflicting or oversized dependency graphs as a whole
    Given a drawing package with <problem>
    And a file `loom.config.luau` containing:
      """
      return {package={name="consumer"}}
      """
    And I record the file `loom.config.luau`
    When I run neoc install example/drawing@v1
    Then it exits with status 1
    And stderr says `<message>`
    And the file `loom.config.luau` matches its recorded bytes
    And the file `.luaurc` does not exist
    And the file `Packages` does not exist

    Examples:
      | problem                                | message                         |
      | two sources sharing one install folder | multiple sources would install |
      | a dependency shadowing its root alias  | refers to two different packages |
      | too many files across its releases     | dependency graph exceeds       |

  @ac-1
  Scenario: Keep a built-in alias and add build settings to an existing Loom project
    Given a source release named std
    And a file `loom.config.luau` containing:
      """
      return {package={name="consumer",version="0.2.0"}}
      """
    And a file `main.luau` containing:
      """
      print(require("./Packages/std@v1"))
      """
    When I run neoc install example/std@v1
    Then it exits with status 0
    And stdout contains `as ./Packages/std@v1`
    And the file `loom.config.luau` mentions `0.2.0`
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `installed`
    When I run neoc build
    Then it exits with status 0

  @ac-3
  Scenario: Name the failed download when a release host drops its connection mid-transfer
    Given a pinned source archive transfer is interrupted
    When I run neoc install example/tool@v1
    Then it exits with status 1
    And stderr says `/example/tool/archive/v1.zip`
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist

  @ac-2
  Scenario: Keep the full name of a native module that starts with lib
    Given a release for the native module libcolour
    When I run neoc install example/libcolour@v1.2.3 --target linux_x64
    Then it exits with status 0
    And stdout contains `as @libcolour`
    And the file `.luaurc` mentions `native/linux_x64/liblibcolour`
    And the file `neoc.json` does not exist

  @ac-3 @unix
  Scenario: A filesystem write limit leaves room for a normal retry
    Given the ink release contains a large colour sample
    When I install ink under the shell's file size limit
    Then it exits with status 1
    And stderr says `samples/colours.txt`
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist
    When I run neoc install example/ink@v1
    Then it exits with status 0
    And the file `Packages/ink@v1/init.luau` mentions `ink`

  @ac-3
  Scenario: A package path must have a single spelling on disk
    Given the package host has incomplete releases
    When I run neoc install team/tool@extra-separator
    Then it exits with status 1
    And stderr says `invalid package path`
    And the file `Packages` does not exist
    When I run neoc install team/tool@
    Then it exits with status 1
    And stderr says `invalid repository, package name or revision`

  @ac-3
  Scenario: Reinstall with a large JSON alias file that fits the project's configuration limit
    Given the paint release depends on pigment under the alias batteries
    And a JSON alias file nearly fills 220 KiB
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `.luaurc` mentions `./existing-code`
    When I run neoc install example/paint
    Then it exits with status 0

  @ac-3
  Scenario: Preserve the project when its JSON aliases cannot fit with another dependency
    Given the paint release depends on pigment under the alias batteries
    And a JSON alias file nearly fills 256 KiB
    And I record the file `.luaurc`
    When I run neoc install example/paint
    Then it exits with status 1
    And stderr says `adding package aliases would exceed 256 KiB`
    And the file `.luaurc` matches its recorded bytes
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist

  @ac-3
  Scenario: Reinstall with an updated Loom manifest close to its size limit
    Given the paint release depends on pigment under the alias batteries
    And a Loom manifest is 255 KiB
    When I run neoc install example/paint
    Then it exits with status 0
    Given I record the file `loom.config.luau`
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` matches its recorded bytes

  @ac-3
  Scenario: Preserve a valid Loom manifest when a dependency update would make it too large
    Given the paint release depends on pigment under the alias batteries
    And a Loom manifest is 256 KiB
    And I record the file `loom.config.luau`
    When I run neoc install example/paint
    Then it exits with status 1
    And stderr says `256 KiB`
    And the file `loom.config.luau` matches its recorded bytes
    And the file `Packages` does not exist
    And the file `.luaurc` does not exist

  @ac-3 @unix
  Scenario Outline: Recover from project filesystem permissions without losing the owner's files
    Given a Unix project with a local source file
    And the paint release depends on pigment under the alias batteries
    When the project owner installs paint with <restriction>
    Then it exits with status 1
    And stderr says `<path>`
    And the file `main.luau` matches its recorded bytes
    And the file `loom.config.luau` does not exist
    And the file `Packages/paint@v1.2.3` does not exist
    When the project owner retries with write access
    Then it exits with status 0
    And stdout contains `as @paint`
    And the file `main.luau` matches its recorded bytes

    Examples:
      | restriction                 | path                        |
      | a read-only project         | creating install staging    |
      | a read-only installer lock  | .neoc-install.lock          |
      | an unsearchable Packages    | Packages/paint@v1.2.3       |
      | a read-only Packages        | Packages/paint@v1.2.3       |
      | an unreadable installed dependency | Packages/pigment@one |

  @ac-3 @unix
  Scenario Outline: Keep the project usable if access changes while a release is downloading
    Given a Unix project with a local source file
    When the owner installs paint and the filesystem starts <change> during the download
    Then it exits with status 1
    And stderr says `<path>`
    And the file `main.luau` matches its recorded bytes
    And the file `loom.config.luau` does not exist
    And the file `.luaurc` does not exist
    And the file `Packages/pigment@one` does not exist
    And the file `Packages/paint@v1.2.3` does not exist
    When the project owner retries with write access
    Then it exits with status 0
    And the file `main.luau` matches its recorded bytes

    Examples:
      | change                             | path             |
      | denying access to project settings  | loom.config.luau |
      | refusing a new Packages directory   | Packages         |
      | refusing the new manifest           | loom.config.luau |

  @ac-3 @unix
  Scenario: Identify the current directory when an old terminal outlives its project
    When I invoke neoc install from a retired working directory
    Then it exits with status 1
    And stderr says `locating the current project directory`

  @ac-2
  Scenario: Tell the caller which cross-install target is unknown
    When I run neoc install example/paint --target unknown
    Then it exits with status 1
    And stderr says `unknown target 'unknown'`
    And the file `Packages` does not exist

  @ac-3 @unix
  Scenario Outline: Preserve large settings when an operating-system quota prevents a complete update
    Given the paint release depends on pigment under the alias batteries
    And <input>
    And I record the file `.luaurc`
    When I install paint with a per-file limit of 192 KiB
    Then it exits with status 1
    And stderr says `<operation>`
    And the file `.luaurc` matches its recorded bytes
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist
    When I run neoc install example/paint
    Then it exits with status 0

    Examples:
      | input                                           | operation                  |
      | a JSON alias file nearly fills 220 KiB          | writing the updated .luaurc|
      | a JSON alias file contains 220 KiB of whitespace | backing up .luaurc        |
