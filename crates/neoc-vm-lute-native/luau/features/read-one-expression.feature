Feature: Read one expression as a syntax tree
  As a script author
  I want to parse a single Luau expression into a syntax node
  So that I can inspect a configuration value or a snippet without wrapping it in a statement

  Reference: Lute v1.0.0 `luau.parseExpr` (`definitions/luau.luau`, `lute/luau/src/luau.cpp`). Each expected output is
  what the pinned Lute v1.0.0 prints for the same script (`scripts/lute.sh run`, macOS).

  Scenario: parseExpr gives the node for the expression, with its operands
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local sum = luau.parseExpr("a + b * 2") :: luau.AstExprBinary
      print(sum.tag, sum.operator.text, sum.lhsOperand.tag, sum.rhsOperand.tag, (sum.rhsOperand :: luau.AstExprBinary).operator.text)
      local call = luau.parseExpr("f(1, 'two')") :: luau.AstExprCall
      print(call.tag, #call.arguments, call.arguments[2].node.tag, (call.arguments[2].node :: luau.AstExprConstantString).quoteStyle)
      local group = luau.parseExpr("(a)") :: luau.AstExprGroup
      print(group.tag, group.expression.tag)
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      binary	+	global	binary	*
      call	2	string	single
      group	global
      """

  Scenario: Each kind of expression has its own tag
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local tags = {}
      for _, source in { "nil", "true", "1", "'s'", "{}", "function() end", "-x", "x.y", "x[1]", "...", "-- c\n x" } do
        table.insert(tags, luau.parseExpr(source).tag)
      end
      print(table.concat(tags, " "))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is `nil boolean number string table function unary indexname index vararg global`

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: The node is read-only
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local node = luau.parseExpr("a + b")
      print(table.isfrozen(node), pcall(function() node.tag = "changed" end))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout contains `true	false`
    And stdout contains `attempt to modify a readonly table`

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: parseExpr is refused in Lute's words
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      print(pcall(luau.parseExpr, "local x = 1"))
      print(pcall(luau.parseExpr))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	parsing failed:
      (0, 0) - (0, 5): Expected identifier when parsing expression, got 'local'
      (0, 6) - (0, 7): Expected end of file

      false	missing argument #1 to 'parseExpr' (string expected)
      """
