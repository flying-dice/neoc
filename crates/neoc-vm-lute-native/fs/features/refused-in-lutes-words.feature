Feature: A call that cannot be done is refused in Lute's words
  As a script author
  I want each failure to say what Lute says
  So that a script that catches an error and reads its text works the same way

  Reference: Lute v1.0.0 `lute/fs/src/fs.cpp` and `fs_impl.cpp`. Every error is a plain string. What the system refuses
  is the message alone, naming the call, the path and libuv's text for the error (`Error opening file none.txt: no
  such file or directory`); a bad argument is `luaL_error`'s, or Lute's own wording of it (`Error: no file supplied`,
  `rmdir: too many arguments supplied`, `Error: expected file handle`). A message that ends in a line break keeps it.
  Each scenario gives each entry point one example of each class of error (a file where a folder is wanted is answered in each system's own way: `exists` in `measure-a-file`, `rmdir` and `listdir` in the last scenarios here): the variants of a class (each argument,
  each error code) are unit tests. Each expected output is what the pinned macOS Lute prints for the same script.

  Scenario: Opening and using a handle
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local function try(f, ...)
          local ok, err = pcall(f, ...)
          print(ok, (tostring(err):gsub("\n", "\\n")))
      end
      try(fs.open)
      try(fs.open, {})
      try(fs.open, "x", {})
      try(fs.open, "x", "rz")
      try(fs.open, "none.txt")
      try(fs.read)
      try(fs.read, {})
      try(fs.write, {}, "x")
      local handle = fs.open("notes.txt", "w")
      try(fs.write, handle)
      try(fs.write, handle, {})
      fs.close(handle)
      try(fs.close)
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error: no file supplied\n
      false	invalid argument #1 to 'open' (string expected, got table)
      false	invalid argument #2 to 'open' (string expected, got table)
      false	Error decoding mode: rz\n
      false	Error opening file none.txt: no such file or directory
      false	Error: expected file handle
      false	Error: expected file handle
      false	Error: expected file handle
      false	missing argument #2 to 'write' (string expected)
      false	invalid argument #2 to 'write' (string expected, got table)
      false	Error: expected file handle
      """

  Scenario: Paths and folders
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local function try(f, ...)
          local ok, err = pcall(f, ...)
          print(ok, (tostring(err):gsub("\n", "\\n")))
      end
      fs.close(fs.open("f.txt", "w"))
      try(fs.remove)
      try(fs.remove, "a", "b")
      try(fs.remove, "nope")
      try(fs.mkdir)
      try(fs.mkdir, "f.txt")
      try(fs.rmdir)
      try(fs.rmdir, "a", "b")
      try(fs.rmdir, "nope")
      try(fs.stat)
      try(fs.stat, "nope")
      try(fs.type)
      try(fs.type, "nope")
      try(fs.exists)
      try(fs.exists, "a", "b")
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error: no file supplied\n
      false	Error: too many arguments supplied\n
      false	Error removing file nope: no such file or directory
      false	Error: expected 1 argument\n
      false	Error creating directory f.txt: file already exists
      false	rmdir: no path supplied\n
      false	rmdir: too many arguments supplied\n
      false	Error removing directory nope: no such file or directory
      false	missing argument #1 to 'stat' (string expected)
      false	Error getting metadata of file nope: no such file or directory
      false	missing argument #1 to 'type' (string expected)
      false	Error getting type of file nope: no such file or directory
      false	missing argument #1 to 'exists' (string expected)
      false	exists: too many arguments supplied\n
      """

  Scenario: Links, copies, listings and watches
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local function try(f, ...)
          local ok, err = pcall(f, ...)
          print(ok, (tostring(err):gsub("\n", "\\n")))
      end
      fs.close(fs.open("f.txt", "w"))
      try(fs.link, "f.txt")
      try(fs.link, "a", "b", "c")
      try(fs.link, "nope", "l2")
      try(fs.symlink, "f.txt")
      try(fs.symlink, "f.txt", "nodir/ln")
      try(fs.copy, "f.txt", {})
      try(fs.copy, "nope", "x")
      try(fs.listdir)
      try(fs.listdir, "a", "b")
      try(fs.listdir, "nope")
      try(fs.watch)
      try(fs.watch, "f.txt")
      try(fs.watch, "f.txt", 1)
      try(fs.watch, "nope", function() end)
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	missing argument #2 to 'link' (string expected)
      false	link: too many arguments supplied\n
      false	link: Error creating link from nope to l2: no such file or directory
      false	missing argument #2 to 'symlink' (string expected)
      false	symlink: Error creating symlink from f.txt to nodir/ln: no such file or directory
      false	invalid argument #2 to 'copy' (string expected, got table)
      false	copy: Error copying file from nope to x: no such file or directory
      false	missing argument #1 to 'listdir' (string expected)
      false	listdir: too many arguments supplied\n
      false	listdir: Error listing directory nope (no such file or directory)
      false	missing argument #1 to 'watch' (string expected)
      false	missing argument #2 to 'watch' (function expected)
      false	invalid argument #2 to 'watch' (function expected, got number)
      false	no such file or directory
      """

  @unix
  Scenario: On Unix a file is not a folder to rmdir or listdir
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.close(fs.open("f.txt", "w"))
      print(pcall(fs.rmdir, "f.txt"))
      print(pcall(fs.listdir, "f.txt"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error removing directory f.txt: not a directory
      false	listdir: Error listing directory f.txt (not a directory)
      """

  @windows
  Scenario: On Windows a file is no such folder to rmdir or listdir
    The system's `ERROR_DIRECTORY` (and `ERROR_PATH_NOT_FOUND`, for the listing of `f.txt\*`) is libuv's no such
    entry (`src/windows.rs`).

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.close(fs.open("f.txt", "w"))
      print(pcall(fs.rmdir, "f.txt"))
      print(pcall(fs.listdir, "f.txt"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error removing directory f.txt: no such file or directory
      false	listdir: Error listing directory f.txt (no such file or directory)
      """

  Scenario: An error nobody catches ends the run with Lute's message
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.open("none.txt")
      print("not reached")
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 1
    And stdout does not contain `not reached`
    And stderr says `Error opening file none.txt: no such file or directory`
