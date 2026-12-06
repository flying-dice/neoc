@story-030
Feature: Run my Lute project on neoc unchanged
  As a Lute user
  I want to run my project's scripts with neoc without changing their source
  So that I can switch runtimes and keep my code

  Story: [030 Run my Lute project on neoc unchanged](../requirements/stories/030-run-my-lute-project-unchanged.md)

  The goal is that all 26 of Lute's own test files, at the pinned release (v1.0.0), pass on neoc. This feature holds
  the criteria as checks. Lute itself is the independent oracle: its test files come from its own checkout, and where
  a script is compared with `lute run`, Lute runs it from its own Docker image, pinned by tag and digest
  (`ghcr.io/luau-lang/lute:1.0.0`), so the expected output is never produced by neoc.

  Criterion 1 (one command runs the 26 files) is the scoreboard, `bun scripts/lute-tests.ts`; the scenarios below
  check what it promises, over its own fixtures. Criterion 2 (all 26 pass) is the outline over Lute's test files: a
  file is added as a row when it turns green, so the rows are the files that pass today (16 of 26) and the story's
  status is the count. Criterion 3 (the same output and exit status as `lute run`) is the outlines over example
  scripts, each run under neoc and under Lute.

  Where the two runtimes differ, the example is not rewritten to hide it. The differences found so far are
  compatibility bugs, kept out of the rows until they are fixed:
  - a script run by a bare name (`neoc run main.luau`) is named `main.luau` in an error message, where `lute run
    main.luau` names it `./main.luau`; run as `./main.luau` the two agree;
  - `@batteries` is an alias only inside Lute's own source: `lute run` on a script that requires
    `@batteries/base64` fails with "@batteries is not a valid alias" (Lute's `@std` libraries use it internally),
    where neoc resolves it, so the example scripts use no `@batteries` (Lute's own test files cover it);
  - an uncaught error is framed differently on stderr (neoc: `runtime error: ...` and `stack traceback:`; Lute:
    the message, then `stacktrace:`), so the error scenario compares the message line, not the whole of stderr.

  # AC 1: one command runs the test files and says which pass, with the count

  @ac-1
  Scenario: The scoreboard says which files pass and which fail, with the count
    When I check the Lute scoreboard on its own fixtures with `std/`
    Then it exits with status 1
    And stdout contains `PASS  std/pass.test.luau`
    And stdout contains `FAIL  std/fail.test.luau  fixture.fails on purpose`
    And stdout contains `Passing: 1 / 2`

  @ac-1
  Scenario: The scoreboard exits 0 when every selected file passes
    When I check the Lute scoreboard on its own fixtures with `std/pass`
    Then it exits with status 0
    And stdout contains `Passing: 1 / 1`

  @ac-1
  Scenario: The scoreboard exits non-zero when fewer files pass than the floor
    When I check the Lute scoreboard on its own fixtures with `--at-least 2 std/`
    Then it exits with status 1
    And stdout contains `Passing: 1 / 2`
    And stdout contains `Regression: 1 pass, fewer than the floor of 2`

  @ac-1
  Scenario: The scoreboard exits 0 at its floor and says when to raise it
    When I check the Lute scoreboard on its own fixtures with `--at-least 0 std/`
    Then it exits with status 0
    And stdout contains `raise scripts/lute-tests.floor to 1`

  # AC 2: Lute's own test files pass

  @ac-2
  Scenario Outline: Lute's own test file passes on neoc
    When I check Lute's test file `<file>` on neoc
    Then it exits with status 0
    And Lute's reporter shows every case passed

    Examples: the files that pass today; add a row when a file turns green
      | file                         |
      | batteries/base64.test        |
      | batteries/cli.test           |
      | batteries/collections/deque.test |
      | batteries/difftext.test      |
      | batteries/glob.test          |
      | batteries/toml.test          |
      | lute/crypto.test             |
      | std/io.test                  |
      | std/json.test                |
      | std/path/path.posix.test     |
      | std/path/path.win32.test     |
      | std/process.test             |
      | std/stringext.test           |
      | std/tableext.test            |
      | std/test.test                |
      | std/time.test                |

  # AC 3: the same output and exit status as `lute run`

  @ac-3 @needs-docker
  Scenario Outline: A script of only @std modules prints the same and exits the same under neoc as under Lute
    Given the example script `<script>` from the Lute compatibility examples
    When I compare the script `<script>` under neoc and under Lute with arguments ``
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

    Examples:
      | script         |
      | json.luau      |
      | stringext.luau |
      | tableext.luau  |

  @ac-3 @needs-docker
  Scenario Outline: A script that uses an @lute module prints the same and exits the same under neoc as under Lute
    Given the environment variable `NEOC_ALLOW` is `<modules>`
    And the example script `<script>` from the Lute compatibility examples
    When I compare the script `<script>` under neoc and under Lute with arguments `<arguments>`
    Then both exit with status <status>
    And both print the same, non-empty stdout
    And both print the same stderr

    Examples:
      | script       | modules                       | arguments    | status |
      | fs.luau      | @lute/fs                      |              | 0      |
      | time.luau    | @lute/time                    |              | 0      |
      | crypto.luau  | @lute/crypto                  |              | 0      |
      | args.luau    | @lute/process                 | one "two 2"  | 0      |
      | process.luau | @lute/process                 |              | 3      |
      | path.luau    | @lute/process,@lute/system    |              | 0      |

  @ac-3 @needs-docker
  Scenario: An uncaught error gives the same stdout, the same message and the same exit status under neoc as under Lute
    Given the example script `uncaught-error.luau` from the Lute compatibility examples
    When I compare the script `./uncaught-error.luau` under neoc and under Lute with arguments ``
    Then both exit with status 1
    And both print the same, non-empty stdout
    And both report `./uncaught-error.luau:2: boom` on stderr
