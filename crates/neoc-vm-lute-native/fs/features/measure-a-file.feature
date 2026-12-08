Feature: Ask what a path leads to
  As a script author
  I want to know whether a path exists, what it is and how big it is
  So that a script decides what to do with a file before it touches it

  Reference: Lute v1.0.0 `lute/fs/src/fs.cpp` `fs_stat`, `fs_type` and `fs_exists`, and `fileModeToType` in
  `fs_impl.cpp`: all three follow a symbolic link, so `type` never says `link` (only `listdir` does), `stat` gives the
  size as a number and the three times as `@lute/time` durations since the epoch, and `exists` is false only for what
  libuv calls no such entry. Each expected output is what the pinned macOS Lute prints for the same script.

  Scenario: A file is measured, and a link is followed to what it leads to
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local function put(path, text)
          local handle = fs.open(path, "w")
          fs.write(handle, text)
          fs.close(handle)
      end
      put("f.txt", "12345")
      local stat = fs.stat("f.txt")
      local keys = {}
      for key in stat :: { [string]: unknown } do
          table.insert(keys, key)
      end
      table.sort(keys)
      print(table.concat(keys, ","))
      print(stat.type, stat.size, typeof(stat.size), stat.permissions.readonly)
      print(typeof(stat.created), typeof(stat.accessed), typeof(stat.modified))
      print(stat.modified:toSeconds() > 1600000000, stat.modified:toSeconds() < 4000000000)
      fs.mkdir("d")
      print(fs.stat("d").type, fs.type("d"), fs.type("f.txt"))
      fs.symlink("f.txt", "sl")
      print(fs.type("sl"), fs.stat("sl").type, fs.stat("sl").size)
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      accessed,created,modified,permissions,size,type
      file	5	number	false
      duration	duration	duration
      true	true
      dir	dir	file
      file	file	5
      """

  Scenario: A path exists when it leads to something
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.mkdir("d")
      fs.close(fs.open("f.txt", "w"))
      print(fs.exists("f.txt"), fs.exists("d"), fs.exists("nope"))
      fs.symlink("nowhere", "dangling")
      print(fs.exists("dangling"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	true	false
      false
      """

  @unix
  Scenario: On Unix a path under a file is refused, not absent
    libuv calls it `ENOTDIR`, not no such entry, so `exists` raises.

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.close(fs.open("f.txt", "w"))
      print(pcall(fs.exists, "f.txt/inside"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is `false	exists: Error checking existence of f.txt/inside: not a directory`

  @windows
  Scenario: On Windows a path under a file is no such entry
    libuv's translation of the system's code (`ERROR_DIRECTORY`) is `ENOENT`, so `exists` is false.

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.close(fs.open("f.txt", "w"))
      print(pcall(fs.exists, "f.txt/inside"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is `true	false`

  @unix
  Scenario: A file nobody may write to is read-only, and each kind of entry has its name
    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      for _, path in { "fifo", "sock", "/dev/null", "ro.txt", "adir" } do
          print(path, fs.type(path), fs.stat(path).type)
      end
      print(fs.stat("ro.txt").permissions.readonly, fs.stat("adir").permissions.readonly)
      """
    And a file `run.sh` containing:
      """
      mkfifo fifo
      perl -MSocket -e 'socket(S, PF_UNIX, SOCK_STREAM, 0) or die; bind(S, sockaddr_un("sock")) or die'
      echo ro > ro.txt
      chmod 444 ro.txt
      mkdir adir
      ./bin/neoc run --allow @lute/fs main.luau
      """
    When I run /bin/sh run.sh
    Then it exits with status 0
    And stdout is:
      """
      fifo	fifo	fifo
      sock	socket	socket
      /dev/null	char	char
      ro.txt	file	file
      adir	dir	dir
      true	false
      """

  @unix
  Scenario: A file older than the epoch has times before it
    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local stat = fs.stat("old.txt")
      print(stat.modified:toSeconds() < 0, stat.modified:toNanoseconds() < 0, stat.accessed:toSeconds() < 0)
      """
    And a file `run.sh` containing:
      """
      touch -t 196901010000 old.txt
      ./bin/neoc run --allow @lute/fs main.luau
      """
    When I run /bin/sh run.sh
    Then it exits with status 0
    And stdout is `true	true	true`

  @macos
  Scenario: A disk is a block device
    macOS always has `/dev/disk0`; a Linux container may have no block device to look at, so this scenario is macOS's.

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      print(fs.type("/dev/disk0"), fs.stat("/dev/disk0").type)
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is `block	block`
