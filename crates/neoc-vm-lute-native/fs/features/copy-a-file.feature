Feature: Copy a file
  As a script author
  I want to copy a file to a new place
  So that a script keeps a second copy of what it has

  Reference: Lute v1.0.0 `lute/fs/src/fs.cpp` `fs_copy`, which is libuv's `uv_fs_copyfile` with no flags: the destination
  is made or replaced with the source's bytes and its mode, and copying a file onto itself (the same path, or a second
  hard link to it) succeeds and leaves it as it is. Each expected output is what the pinned macOS Lute prints for the
  same script.

  Scenario: A copy makes a file, replaces a longer one, and a file copied onto itself is left alone
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local function put(path, text)
          local handle = fs.open(path, "w")
          fs.write(handle, text)
          fs.close(handle)
      end
      put("src.txt", "payload")
      fs.copy("src.txt", "dst.txt")
      print(fs.read(fs.open("dst.txt")))
      put("dst.txt", "longer old content here")
      fs.copy("src.txt", "dst.txt")
      print(fs.read(fs.open("dst.txt")))
      fs.copy("src.txt", "src.txt")
      print(fs.read(fs.open("src.txt")))
      fs.link("src.txt", "twin.txt")
      fs.copy("src.txt", "twin.txt")
      print(fs.read(fs.open("twin.txt")))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      payload
      payload
      payload
      payload
      """

  @unix
  Scenario: A copy keeps the file's mode
    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.copy("ro.txt", "ro2.txt")
      print(fs.stat("ro2.txt").permissions.readonly, fs.read(fs.open("ro2.txt")))
      """
    And a file `run.sh` containing:
      """
      printf ro > ro.txt
      chmod 444 ro.txt
      ./bin/neoc run --allow @lute/fs main.luau
      """
    When I run /bin/sh run.sh
    Then it exits with status 0
    And stdout is:
      """
      true	ro
      """

  Scenario: A copy that fails leaves no destination behind
    The source is a folder, which libuv opens and then cannot read; what the failure is called is the system's (Lute on
    macOS says `operation not supported on socket`, neoc and Linux `illegal operation on a directory`), so the
    script keeps the part of the message before it. The destination libuv made for the copy is removed.

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.mkdir("d")
      local ok, err = pcall(fs.copy, "d", "x")
      print(ok, (tostring(err):gsub(": [^:]*$", "")))
      print(fs.exists("x"))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	copy: Error copying file from d to x
      false
      """

  @linux @needs-docker
  Scenario: Where the system refuses ftruncate, a copy onto a file that holds something fails and leaves no destination
    libuv truncates the destination before it writes, and takes a refusal other than a permission, or a refusal on a
    file that holds something, for a failed copy, which removes the destination. Both run in Lute's image under a
    seccomp filter that refuses the call.

    Given the environment variable `NEOC_ALLOW` is `@lute/fs`
    And the container's system refuses the call `ftruncate`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local function put(path, text)
          local handle = fs.open(path, "w")
          fs.write(handle, text)
          fs.close(handle)
      end
      put("src.txt", "payload")
      put("dst.txt", "old")
      print(pcall(fs.copy, "src.txt", "dst.txt"))
      print(fs.exists("dst.txt"))
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is:
      """
      false	copy: Error copying file from src.txt to dst.txt: operation not permitted
      false
      """
