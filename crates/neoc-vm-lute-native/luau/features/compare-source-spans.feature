Feature: Make and compare source spans
  As a script author working with the syntax tree
  I want to make a span from line and column numbers and to order spans
  So that I can sort what I found by where it is, and point at a place of my own

  Reference: Lute v1.0.0 `luau.span` (`definitions/luau.luau`, `lute/luau/src/luau.cpp`). Each expected output is what
  the pinned Lute v1.0.0 prints for the same script (`scripts/lute.sh run`, macOS).

  # untyped: it writes a read-only field, to see that refused
  @untyped
  Scenario: span.create gives a read-only span with the four numbers
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local span = luau.span.create({ beginLine = 2, beginColumn = 5, endLine = 3, endColumn = 1 })
      print(typeof(span), span.beginLine, span.beginColumn, span.endLine, span.endColumn, table.isfrozen(span))
      print(pcall(function() (span :: any).beginLine = 9 end))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout contains `table	2	5	3	1	true`
    And stdout contains `attempt to modify a readonly table`

  Scenario: Spans are ordered by where they begin, then by where they end
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local function span(a, b, c, d) return luau.span.create({ beginLine = a, beginColumn = b, endLine = c, endColumn = d }) end
      local first, later, nextLine, wide = span(1, 5, 1, 6), span(1, 9, 1, 10), span(2, 1, 2, 2), span(1, 1, 1, 9)
      print(first < later, later < first, first < nextLine, nextLine < first, wide < first, first < wide, first < first)
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is `true	false	true	false	true	false	false`

  Scenario: The spans of a tree's tokens compare as spans
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local stat = luau.parse("local x = 1").root.statements[1] :: luau.AstStatLocal
      print(stat.localKeyword.location < (stat.values[1].node :: luau.AstExprConstantNumber).token.location)
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is `true`

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: span.create is refused in Lute's words
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      print(pcall(luau.span.create))
      print(pcall(luau.span.create, {}, {}))
      print(pcall(luau.span.create, 1))
      print(pcall(luau.span.create, { beginLine = 1 }))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	span.create: expected 1 argument, but got 0
      false	span.create: expected 1 argument, but got 2
      false	invalid argument #1 to 'create' (span expected, got number)
      false	invalid argument #1 to 'create' (span expected, got table)
      """
