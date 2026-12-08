Feature: Find the module's functions and leave them as they are
  As a script author
  I want the module's table to hold what Lute's does and to stay as it is
  So that a script that works with Lute finds the same things

  Reference: Lute v1.0.0 `@lute/fs` (`definitions/fs.luau`, `lute/fs/src/fs.cpp`, which wins where they differ: a file
  handle is a light userdata, and the pinned Lute has no `readIntoBuffer`). Each expected output is what Lute v1.0.0
  prints for the same script, checked with the pinned macOS Lute (`scripts/lute.sh run main.luau`).

  # untyped: it writes to the frozen module table, to see that refused
  @untyped
  Scenario: The table holds the fifteen functions, and cannot be changed
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local names = {}
      for name in fs :: { [string]: unknown } do
          table.insert(names, name)
      end
      table.sort(names)
      print(#names, table.concat(names, ","))
      print(pcall(function() (fs :: any).extra = 1 end))
      print(pcall(function() (fs :: any).open = nil end))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      15	close,copy,exists,link,listdir,mkdir,open,read,remove,rmdir,stat,symlink,type,watch,write
      false	./main.luau:8: attempt to modify a readonly table
      false	./main.luau:9: attempt to modify a readonly table
      """
