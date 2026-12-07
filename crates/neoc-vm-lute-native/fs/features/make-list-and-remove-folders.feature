Feature: Make, list and remove files and folders
  As a script author
  I want to make a folder, see what it holds and take things away
  So that a script keeps its working folders in order

  Reference: Lute v1.0.0 `lute/fs/src/fs.cpp` `fs_mkdir`, `fs_listdir`, `fs_rmdir` and `fs_remove`. `mkdir` makes one
  folder, `listdir` gives each entry's name and type sorted as `scandir`'s `alphasort` sorts them (bytes, in the C
  locale) and reports a link as `link`, `rmdir` removes an empty folder and `remove` unlinks a file or a link, never
  what a link leads to. Each expected output is what the pinned macOS Lute prints for the same script.

  Scenario: A folder is listed by name in byte order, with each entry's type
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.mkdir("d")
      for _, name in { "alpha", "Zeta", "beta", "10", "9" } do
          fs.close(fs.open("d/" .. name, "w"))
      end
      fs.mkdir("d/sub")
      fs.symlink("alpha", "d/ln")
      for _, entry in fs.listdir("d") do
          print(entry.name, entry.type)
      end
      fs.mkdir("empty")
      print(#fs.listdir("empty"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      10	file
      9	file
      Zeta	file
      alpha	file
      beta	file
      ln	link
      sub	dir
      0
      """

  Scenario: An empty folder is removed, and a folder that holds something is not
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.mkdir("d")
      fs.close(fs.open("d/f.txt", "w"))
      print(pcall(fs.rmdir, "d"))
      fs.remove("d/f.txt")
      fs.rmdir("d")
      print(fs.exists("d"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error removing directory d: directory not empty
      false
      """

  Scenario: A file is removed, and a link to it is removed without what it leads to
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.close(fs.open("f.txt", "w"))
      fs.symlink("f.txt", "ln")
      fs.remove("ln")
      print(fs.exists("ln"), fs.exists("f.txt"))
      fs.remove("f.txt")
      print(fs.exists("f.txt"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	true
      false
      """

  @unix
  Scenario: On Unix a link to a folder is not a folder for rmdir, and remove takes the link alone
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.mkdir("d")
      fs.symlink("d", "dl")
      print(pcall(fs.rmdir, "dl"))
      print(fs.exists("dl"), fs.exists("d"))
      fs.remove("dl")
      print(fs.exists("dl"), fs.exists("d"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	Error removing directory dl: not a directory
      true	true
      false	true
      """

  @windows
  Scenario: On Windows a link to a folder is a folder link, which rmdir removes without the folder
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.mkdir("d")
      fs.symlink("d", "dl")
      fs.rmdir("dl")
      print(fs.exists("dl"), fs.exists("d"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is `false	true`
