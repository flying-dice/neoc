Feature: Write and read a file through a handle
  As a script author
  I want to open a file, write to it, read it back and close it
  So that a script keeps its data in files

  Reference: Lute v1.0.0 `lute/fs/src/fs.cpp` `fs_open`, `fs_read`, `fs_write`, `fs_close` and `setFlags` in
  `fs_impl.cpp`. A handle is a userdata. `open` takes the mode `"r"` (the default), `"w"`, `"x"`, `"a"` and each with
  a `+`, and Lute gives them the flags `setFlags` derives, so `"x"` makes a read-only handle on a new file and `"a"`
  does not create the file. `read` gives the rest of the file, `write` all of what it is given. Each expected output
  is what the pinned macOS Lute prints for the same script.

  Scenario: A file is written in pieces and read back whole
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local handle = fs.open("notes.txt", "w")
      print(typeof(handle))
      fs.write(handle, "hello ")
      fs.write(handle, "world")
      fs.close(handle)
      local reader = fs.open("notes.txt")
      print(fs.read(reader))
      print(#fs.read(reader))
      fs.close(reader)
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      userdata
      hello world
      0
      """
    And the file `notes.txt` contains `hello world`

  Scenario: Appending adds to the end, and a handle opened to read and write reads from where it wrote
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local function put(mode, text)
          local handle = fs.open("notes.txt", mode)
          fs.write(handle, text)
          fs.close(handle)
      end
      put("w", "hello world")
      put("a", "!")
      local handle = fs.open("notes.txt", "r+")
      fs.write(handle, "J")
      print(fs.read(handle))
      fs.close(handle)
      print(fs.read(fs.open("notes.txt")))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      ello world!
      Jello world!
      """

  Scenario: Opening to write and read empties the file
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local first = fs.open("notes.txt", "w")
      fs.write(first, "something old")
      fs.close(first)
      local handle = fs.open("notes.txt", "w+")
      print(#fs.read(handle))
      fs.write(handle, "again")
      fs.close(handle)
      print(fs.read(fs.open("notes.txt")))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      0
      again
      """

  Scenario: Exclusive creation refuses a file that is there, and its handle only writes with a plus
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local handle = fs.open("new.txt", "x")
      local ok, text = pcall(fs.read, handle)
      print(ok, #text)
      print(pcall(fs.write, handle, "no"))
      fs.close(handle)
      print(pcall(fs.open, "new.txt", "x"))
      print(pcall(fs.open, "new.txt", "x+"))
      local both = fs.open("both.txt", "x+")
      fs.write(both, "abc")
      fs.close(both)
      print(fs.read(fs.open("both.txt")))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	0
      false	Error writing file: bad file descriptor
      false	Error opening file new.txt: file already exists
      false	Error opening file new.txt: file already exists
      abc
      """

  Scenario: Appending does not create the file
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      print(pcall(fs.open, "none.txt", "a"))
      print(pcall(fs.open, "none.txt", "a+"))
      print(pcall(fs.open, "none.txt", "r+"))
      print(fs.exists("none.txt"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error opening file none.txt: no such file or directory
      false	Error opening file none.txt: no such file or directory
      false	Error opening file none.txt: no such file or directory
      false
      """

  Scenario: A handle refuses what its mode does not allow, and a closed one refuses everything
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local writing = fs.open("notes.txt", "w")
      print(pcall(fs.read, writing))
      fs.close(writing)
      print(pcall(fs.close, writing))
      print(pcall(fs.read, writing))
      print(pcall(fs.write, writing, "x"))
      local reading = fs.open("notes.txt", "r")
      print(pcall(fs.write, reading, "x"))
      fs.close(reading)
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error reading file: bad file descriptor
      false	File handle is already closed
      false	File handle is closed
      false	File handle is closed
      false	Error writing file: bad file descriptor
      """

  # untyped: it hands a call a value of the wrong type on purpose, to see how the runtime takes it
  @untyped
  Scenario: A number is written as its text, and a number is a path
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local handle = fs.open(12, "w")
      fs.write(handle, 12)
      fs.close(handle)
      print(fs.read(fs.open("12")))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is `12`

  Scenario: A path ends at its first NUL byte, and what is written does not
    Lute reads a path into a C string, so `a\0b` is the file `a`, and says `none` of `none\0x`; `write` keeps all of
    its bytes.

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local handle = fs.open("a\0b", "w")
      fs.write(handle, "x\0y")
      fs.close(handle)
      print(fs.exists("a"), #fs.read(fs.open("a")))
      print(pcall(fs.open :: (string) -> unknown, "none\0x"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	3
      false	Error opening file none: no such file or directory
      """

  # untyped: it hands a call a value of the wrong type on purpose, to see how the runtime takes it
  @untyped
  Scenario: A mode is read one letter at a time
    Lute reads each letter of the mode in turn and sets its flags as it goes: a repeated letter changes nothing, an `r`
    adds nothing, and an `x` anywhere makes the creation exclusive. (A `+` before the `w` leaves the handle both ways
    round, which each system answers in its own way: the scenarios below.)

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.close(fs.open("m.txt", "ww"))
      fs.close(fs.open("m.txt", "rw"))
      print(pcall(fs.open, "m.txt", "w+x"))
      print(fs.exists("m.txt"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error opening file m.txt: file already exists
      true
      """

  # untyped: it hands a call a value of the wrong type on purpose, to see how the runtime takes it
  @macos
  @untyped
  Scenario: On macOS a plus before the w is refused and creates nothing
    The flags come out as both read-write and write-only, which macOS's `open` refuses.

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      print(pcall(fs.open, "m.txt", "+w"))
      print(fs.exists("m.txt"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error opening file m.txt: invalid argument
      false
      """

  # untyped: it hands a call a value of the wrong type on purpose, to see how the runtime takes it
  @linux
  @untyped
  Scenario: On Linux a plus before the w is accepted and creates the file
    Linux takes both access bits together as a mode of its own (check the access, transfer nothing).

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      print((pcall(fs.open, "m.txt", "+w")))
      print(fs.exists("m.txt"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      true
      true
      """

  # untyped: it hands a call a value of the wrong type on purpose, to see how the runtime takes it
  @windows
  @untyped
  Scenario: On Windows a plus before the w asks for read and write access and creates the file
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      print((pcall(fs.open, "m.txt", "+w")))
      print(fs.exists("m.txt"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      true
      true
      """
