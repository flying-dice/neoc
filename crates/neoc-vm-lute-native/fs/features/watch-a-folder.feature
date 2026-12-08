Feature: Watch a folder for changes
  As a script author
  I want to be told when something in a folder or a file changes
  So that a script reacts to the files other programs make

  Reference: Lute v1.0.0 `lute/fs/src/fs.cpp` `fs_watch`: libuv's `uv_fs_event_start` on a path, with the callback run
  on the script's own thread as `callback(filename, { rename, change })`. A new entry in a folder is a rename, a
  change to its bytes a change, and `filename` is the entry's name alone. A watch keeps the run alive until it is closed
  (its handle's `close`, which may be called again). Each scenario waits for the event it is about, up to ten seconds,
  and fails when it does not come. Where Lute calls back once for an event, neoc may call back for it more than once
  on macOS (story 030, `.issues/notify/an-fsevents-record-becomes-one-event-per-flag.md`), so a scenario looks for the
  call it is about and closes the watch at it. The pinned macOS Lute misses a change made at once after `watch`
  returns (`.issues/lute/fs-watch-can-miss-a-change-made-right-after-it-returns.md`); neoc does not, so these scenarios
  are neoc's and are not compared with Lute.

  Scenario: A file made in a watched folder is reported by name as a rename, and the run ends when the watch is closed
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      fs.mkdir("w")
      local seen: fs.WatchEvent?
      local handle: fs.WatchHandle
      handle = fs.watch("w", function(name, event)
          if seen == nil and name == "ready.txt" then
              seen = event
              handle:close()
              handle:close()
          end
      end)
      print(typeof(handle))
      fs.close(fs.open("w/ready.txt", "w"))
      for _ = 1, 200 do
          if seen then
              break
          end
          task.wait(0.05)
      end
      assert(seen, "no event for ready.txt")
      print("ready.txt", seen.rename, seen.change)
      """
    When I run neoc run --allow @lute/fs --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      WatchHandle
      ready.txt	true	false
      """

  Scenario: A change to a file in a watched folder is reported as a change
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      fs.mkdir("w")
      local handle = fs.open("w/notes.txt", "w")
      fs.write(handle, "one")
      fs.close(handle)
      local seen: fs.WatchEvent?
      local watch: fs.WatchHandle
      watch = fs.watch("w", function(name, event)
          if seen == nil and name == "notes.txt" and event.change then
              seen = event
              watch:close()
          end
      end)
      local more = fs.open("w/notes.txt", "a")
      fs.write(more, "two")
      fs.close(more)
      for _ = 1, 200 do
          if seen then
              break
          end
          task.wait(0.05)
      end
      assert(seen, "no change to notes.txt")
      print("notes.txt", seen.change)
      """
    When I run neoc run --allow @lute/fs --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `notes.txt	true`

  Scenario: A watch on a file reports the file by its own name
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      local handle = fs.open("notes.txt", "w")
      fs.write(handle, "one")
      fs.close(handle)
      local seen: string?
      local watch: fs.WatchHandle
      watch = fs.watch("notes.txt", function(name, event)
          if seen == nil and event.change then
              seen = name
              watch:close()
          end
      end)
      local more = fs.open("notes.txt", "a")
      fs.write(more, "two")
      fs.close(more)
      for _ = 1, 200 do
          if seen then
              break
          end
          task.wait(0.05)
      end
      assert(seen, "no change to notes.txt")
      print(seen)
      """
    When I run neoc run --allow @lute/fs --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `notes.txt`

  @linux
  Scenario: On Linux a read of a file in a watched folder is no event
    inotify reports that a file was opened and read, and neither is a rename or a change, so the callback is not
    called for it. The events of one watch arrive in the order they happened, so when the callback is told of a file
    made after the read, the read has been seen and passed over.

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      fs.mkdir("w")
      local made = fs.open("w/f.txt", "w")
      fs.write(made, "data")
      fs.close(made)
      local seen: { string } = {}
      local done = false
      local watch: fs.WatchHandle
      watch = fs.watch("w", function(name, event)
          if done then
              return
          end
          table.insert(seen, name)
          if name == "ready.txt" then
              done = true
              watch:close()
          end
      end)
      local reader = fs.open("w/f.txt")
      fs.read(reader)
      fs.close(reader)
      fs.close(fs.open("w/ready.txt", "w"))
      for _ = 1, 200 do
          if done then
              break
          end
          task.wait(0.05)
      end
      assert(done, "no event for ready.txt")
      print(table.concat(seen, ","))
      """
    When I run neoc run --allow @lute/fs --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `ready.txt`

  @linux @needs-docker
  Scenario: Where the system refuses inotify_add_watch, a watch is refused in libuv's words
    libuv takes the system's refusal of the watch as its error and Lute raises its text. Both run in Lute's image under
    a seccomp filter that refuses the call.

    Given the environment variable `NEOC_ALLOW` is `@lute/fs`
    And the container's system refuses the call `inotify_add_watch`
    And a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      fs.mkdir("w")
      print(pcall(fs.watch, "w", function() end))
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And stdout is `false	operation not permitted`
