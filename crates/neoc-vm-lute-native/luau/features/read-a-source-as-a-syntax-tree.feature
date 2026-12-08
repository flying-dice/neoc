Feature: Read a source as a syntax tree
  As a script author writing a formatter, linter or code generator
  I want to parse Luau source into a syntax tree that keeps every token, comment and space
  So that I can inspect or print the program back exactly as it was written

  Reference: Lute v1.0.0 `luau.parse` (`definitions/luau.luau`, `lute/luau/src/luau.cpp`). Each expected output is
  what the pinned Lute v1.0.0 prints for the same script (`scripts/lute.sh run`, macOS), and the last scenario is
  compared with Lute's image on Linux. Where Lute has a bug neoc does not copy, the scenario says so, and the bug is
  logged in `.issues/lute/`.

  Scenario: parse gives the root block, its statements and the end-of-file token
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local result = luau.parse("-- hi\nlocal x = 1\nprint(x)")
      local stat = result.root.statements[1] :: luau.AstStatLocal
      print(result.root.tag, #result.root.statements, result.eof.tag, result.lines)
      print(stat.tag, stat.localKeyword.text, stat.values[1].node.tag, (stat.values[1].node :: luau.AstExprConstantNumber).value)
      print(result.root.statements[2].tag, (result.root.statements[2] :: luau.AstStatExpr).expression.tag)
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      block	2	eof	3
      local	local	number	1
      expression	call
      """

  Scenario: Every token carries the comments and spaces around it, and where it is
    Locations are one-based: line, then column.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local result = luau.parse("-- hi\nlocal x = 1 -- one\n\nreturn x")
      local keyword = (result.root.statements[1] :: luau.AstStatLocal).localKeyword
      local location = keyword.location
      print(keyword.leadingTrivia[1].tag, keyword.leadingTrivia[1].text, keyword.leadingTrivia[2].tag)
      print(location.beginLine, location.beginColumn, location.endLine, location.endColumn)
      local one = ((result.root.statements[1] :: luau.AstStatLocal).values[1].node :: luau.AstExprConstantNumber).token
      print(#one.trailingTrivia, one.trailingTrivia[1].tag, one.trailingTrivia[2].tag, one.trailingTrivia[2].text)
      print(result.lines, table.concat(result.lineOffsets, ","))
      print((luau.parse("--[[ block ]] local t = 1").root.statements[1] :: luau.AstStatLocal).localKeyword.leadingTrivia[1].tag)
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      comment	-- hi	whitespace
      2	1	2	6
      3	whitespace	comment	-- one
      4	1,7,26,27
      blockcomment
      """

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: The tree is read-only
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local result = luau.parse("local x = 1")
      print(table.isfrozen(result), table.isfrozen(result.root), table.isfrozen(result.root.statements))
      print(pcall(function() result.root.tag = "changed" end))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout contains `true	true	true`
    And stdout contains `attempt to modify a readonly table`

  Scenario: An empty source parses to an empty block
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local result = luau.parse("")
      print(#result.root.statements, result.lines, result.eof.tag)
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is `0	0	eof`

  @lute-bug
  # untyped: it reads the block-string type node neoc adds, which Lute's definitions (shipped unchanged) do not describe
  @untyped
  Scenario: A block string used as a type parses, which crashes Lute
    Lute v1.0.0 pushes nothing for a `[[...]]` string type, so its tree is wrong and, repeated, the process ends with
    a segmentation fault (`.issues/lute/a-block-string-type-corrupts-the-tree-and-crashes.md`). neoc reads it as a
    string type written in block style, wherever it is.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local alias = luau.parse("type T = [==[x]==]").root.statements[1]
      local key = luau.parse("type U = { [ [[k]] ]: number }").root.statements[1].type.entries[1].key
      print(alias.tag, alias.type.tag, alias.type.quoteStyle, alias.type.blockDepth, alias.type.token.text)
      print(key.quoteStyle, key.blockDepth, key.token.text)
      local many = {}
      for i = 1, 300 do table.insert(many, "type T" .. i .. " = [[x]] | { [ [[y]] ]: number }") end
      print(pcall(luau.parse, table.concat(many, "\n")))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout contains `typealias	string	block	2	x`
    And stdout contains `block	0	k`
    And stdout contains `true	table:`

  # untyped: it reads the block-string type node neoc adds, which Lute's definitions (shipped unchanged) do not describe
  @lute-bug
  @untyped
  Scenario: A multi-line block string type ends on the line where it ends
    The same Lute bug as above (`.issues/lute/a-block-string-type-corrupts-the-tree-and-crashes.md`): Lute's tree
    for such a type is wrong, so there are no positions of Lute's to compare; neoc's end on the line where the string
    ends.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local entry = luau.parse("type U = { [ [[a\nbc]] ]: number }").root.statements[1].type.entries[1]
      local function span(s) return `{s.beginLine}:{s.beginColumn}-{s.endLine}:{s.endColumn}` end
      print(span(entry.key.location), span(entry.key.token.location), span(entry.colon.location))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is `1:14-2:3	1:14-2:3	2:7-2:8`

  @neoc-only
  Scenario: A const declaration keeps its keyword, so printing the tree back leaves it as written
    Lute v1.0.0 parses `const x = 1` but names `local` as its keyword, so printing it back writes `local`
    (`.issues/lute/the-syntax-tree-keeps-local-for-a-const-declaration.md`). neoc keeps `const`.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local stat = luau.parse("const x = 1").root.statements[1] :: luau.AstStatLocal
      local func = luau.parse("const function f() end").root.statements[1] :: luau.AstStatLocalFunction
      local plain = luau.parse("local y = 2").root.statements[1] :: luau.AstStatLocal
      print(stat.tag, stat.localKeyword.text, func.tag, func.localKeyword.text, plain.localKeyword.text)
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is `local	const	localfunction	const	local`

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: parse is refused in Lute's words
    A source that does not parse is refused with every error, each as (line, column) - (line, column), zero-based;
    no source is the missing argument Lute names.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      print(pcall(luau.parse, "a\nb = = c\n"))
      print(pcall(luau.parse))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	parsing failed:
      (0, 0) - (0, 1): Incomplete statement: expected assignment or a function call
      (1, 4) - (1, 5): Expected identifier when parsing expression, got '='

      false	missing argument #1 to 'parse' (string expected)
      """

  # untyped: it runs Lute's own checks of refusals, deliberately wrong calls included
  @linux @needs-docker
  @untyped
  Scenario: On Linux the tree and the refusals are the same as under Lute in its image
    Given the environment variable `NEOC_ALLOW` is `@lute/luau`
    And a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local result = luau.parse("-- hi\nlocal x = 1 -- one\nreturn x")
      local stat = result.root.statements[1]
      print(result.root.tag, #result.root.statements, result.lines, table.concat(result.lineOffsets, ","))
      print(stat.localKeyword.leadingTrivia[1].text, stat.values[1].node.token.trailingTrivia[2].text)
      print(pcall(luau.parse, "local"))
      print(pcall(luau.parse))
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr
