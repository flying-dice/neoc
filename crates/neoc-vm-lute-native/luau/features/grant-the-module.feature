Feature: Grant @lute/luau only to the scripts I trust
  As someone running a script
  I want a script to load @lute/luau only when I grant it
  So that a script cannot parse, compile and run code, or probe my files for modules, unless I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do: `load` runs code, and `resolveModule` tests whether a file exists
  anywhere on disk.

  @neoc-only
  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/luau"`

  @neoc-only
  Scenario: A grant on the command line lets the script load it, with what Lute v1.0.0 offers but `typeofModule`
    Lute v1.0.0 offers these six names and `typeofModule`, which runs Luau's type checker; neoc does not build the
    checker, so `typeofModule` is absent, never a stub (decision 032, story 030's known differences). The table cannot
    be changed, as in Lute.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local names = {}
      for name in luau :: { [string]: unknown } do table.insert(names, name) end
      table.sort(names)
      print(table.concat(names, ","), table.isfrozen(luau), luau.typeofModule)
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is `compile,load,parse,parseExpr,resolveModule,span	true	nil`
