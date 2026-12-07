# Files and folders in a neoc script

A script reads and writes files and folders with `@lute/fs`, as it would on Lute. Grant it with `--allow @lute/fs` ([script permissions](../permissions/neoc.md)). Each call waits without stopping the script's other threads ([journal](../lua-vm-default-env/log/2026-12-06-threads-run-in-lutes-order.md)), and errors read as Lute's.

## Watching a folder

`fs.watch(path, callback)` calls `callback(name, event)` for each change to `path` or to an entry directly inside it. `name` is the entry's name, and `event.rename` and `event.change` say what happened. The watch keeps the run going until you call `close` on the handle it returns.

On macOS, neoc gives you the same names as Lute, but more callbacks for each change ([journal](log/2026-12-07-watch-calls-back-more-often-on-macos.md)):

- One write of a new file can call back three times on neoc: once as a rename and twice as a change. Lute calls back once, as a rename. A burst of changes can arrive twice over.
- On both runtimes, the first name can be the watched folder's own name. This happens when the folder was made just before the watch began.

To write a watcher that works on both runtimes, act on the name, once. Ignore any name you are not waiting for. Do not count callbacks, and do not treat `rename` and `change` as exclusive. On neoc a callback can still run after `close` for changes that were already queued, so keep a flag:

```luau
local fs = require("@lute/fs")
local system = require("@lute/system")

local dir = system.tmpdir() .. "/watch-example"
if not fs.exists(dir) then
	fs.mkdir(dir)
end

local done = false
local handle
handle = fs.watch(dir, function(name, event)
	-- act on the name, once: ignore the folder's own name and any repeat
	if done or name ~= "ready.txt" then
		return
	end
	done = true
	handle:close()
	print("saw " .. name)
	fs.remove(dir .. "/ready.txt")
	fs.rmdir(dir)
end)

local file = fs.open(dir .. "/ready.txt", "w")
fs.write(file, "done")
fs.close(file)
```

```sh
neoc run --allow @lute/fs,@lute/system watch.luau
# saw ready.txt
```

It prints `saw ready.txt` once on neoc and on Lute. Matching Lute's callback count would mean reading FSEvents directly, because notify, which neoc uses, splits each FSEvents record into one event per flag ([issue](../../.issues/notify/an-fsevents-record-becomes-one-event-per-flag.md)).

[Journal: on macOS, `fs.watch` calls back more often than Lute's](log/2026-12-07-watch-calls-back-more-often-on-macos.md) · [Run my Lute project unchanged](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)
