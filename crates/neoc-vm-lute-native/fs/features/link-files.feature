Feature: Link one file to another
  As a script author
  I want a second name for a file, or a link that says where it is
  So that a script reaches one file by several paths

  Reference: Lute v1.0.0 `lute/fs/src/fs.cpp` `fs_link` and `fs_symlink`: `link` makes a hard link at the second path to
  the first, `symlink` a symbolic link at the second path that says the first (whether or not that leads anywhere). A
  hard link shares the file's bytes, and survives the removal of the first name; a symbolic link is followed by `read`,
  `stat` and `type` and is called `link` by `listdir`. Each expected output is what the pinned macOS Lute prints for the
  same script.

  Scenario: A hard link is the same file under a second name
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local handle = fs.open("one.txt", "w")
      fs.write(handle, "shared")
      fs.close(handle)
      fs.link("one.txt", "two.txt")
      local more = fs.open("two.txt", "a")
      fs.write(more, " bytes")
      fs.close(more)
      print(fs.read(fs.open("one.txt")))
      fs.remove("one.txt")
      print(fs.read(fs.open("two.txt")), fs.stat("two.txt").size)
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      shared bytes
      shared bytes	12
      """

  Scenario: A symbolic link is followed, may lead nowhere, and is a link in a listing
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local handle = fs.open("target.txt", "w")
      fs.write(handle, "found")
      fs.close(handle)
      fs.symlink("target.txt", "ln")
      print(fs.read(fs.open("ln")), fs.type("ln"))
      fs.symlink("nowhere", "dangling")
      print(fs.exists("dangling"), pcall(fs.stat, "dangling"))
      fs.remove("target.txt")
      print(fs.exists("ln"))
      for _, entry in fs.listdir(".") do
          print(entry.name, entry.type)
      end
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      found	file
      false	false	Error getting metadata of file dangling: no such file or directory
      false
      dangling	link
      ln	link
      main.luau	file
      """
