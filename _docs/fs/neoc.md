# Files and folders in a neoc script

A script reads and writes files and folders with `@lute/fs`, as it would on Lute. Grant it with `--allow @lute/fs` ([script permissions](../permissions/neoc.md)). Each call waits without stopping the script's other threads ([journal](../lua-vm-default-env/log/2026-12-06-threads-run-in-lutes-order.md)), and errors read as Lute's.

## Watching a folder

`fs.watch(path, callback)` calls `callback(name, event)` for each change to `path` or to an entry directly inside it. `name` is the entry's name, and `event.rename` and `event.change` say what happened. The watch keeps the run going until you call `close` on the handle it returns.

On macOS, neoc gives you the same names as Lute, but more callbacks for each change ([journal](log/2026-12-07-watch-calls-back-more-often-on-macos.md)):

- One write of a new file can call back three times on neoc: once as a rename and twice as a change. Lute usually calls back once, as a rename (49 of 50 runs in the probe; the other called back twice). Either runtime can deliver a change more than once, and neoc does so more often.
- On both runtimes, the first name can be the watched folder's own name. This happens when the folder was made just before the watch began.

On Lute, a change made right after `fs.watch` returns can be missed on macOS: libuv starts the FSEvents stream on a thread of its own, a moment later. With 8 copies at once of a version of the example below that wrote its file only once, straight after the watch, one copy on Lute never saw the file ([issue](../../.issues/lute/fs-watch-can-miss-a-change-made-right-after-it-returns.md)). neoc's FSEvents stream has started by the time `fs.watch` returns, so it avoids that race after the return ([journal](log/2026-12-07-watch-calls-back-more-often-on-macos.md)); a change made while `fs.watch` is still setting up can be missed on either runtime. Nor is this a promise of every change: under heavy load FSEvents can drop records and send only a notice that the folder must be rescanned, and neither runtime rescans it. So bound any wait for an event.

To write a watcher that works on both runtimes, act on the name, once. Ignore any name you are not waiting for. Do not count callbacks, and do not treat `rename` and `change` as exclusive. On neoc a callback can still run after `close` for changes that were already queued, so keep a flag. If the change you wait for may come at once, keep making it until the callback has seen it, and give up after a deadline:

```luau
local fs = require("@lute/fs")
local system = require("@lute/system")
local task = require("@lute/task")

-- a fresh folder of this run's own: mkdir fails on a name another run already took
local dir
for attempt = 1, 1000 do
	local candidate = `{system.tmpdir()}/watch-example-{os.time()}-{attempt}`
	if pcall(fs.mkdir, candidate) then
		dir = candidate
		break
	end
end
assert(dir, "no free scratch folder")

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
end)

-- the watch may start a moment late on Lute: write until the callback has seen the file, for about 5 s
-- (os.clock is a monotonic clock in Luau; the limit is checked between attempts, so it does not cut short a
-- file call that is itself slow)
local deadline = os.clock() + 5
while not done and os.clock() < deadline do
	local file = fs.open(dir .. "/ready.txt", "w")
	fs.write(file, "done")
	fs.close(file)
	task.wait(0.1)
end
if not done then
	-- some file systems (network mounts) accept a watch and never report a change
	done = true
	handle:close()
	print("no event came within 5 s")
end
-- no write ran if the run was held up past the deadline before the first one
if fs.exists(dir .. "/ready.txt") then
	fs.remove(dir .. "/ready.txt")
end
fs.rmdir(dir)
```

```sh
neoc run --allow @lute/fs,@lute/system,@lute/task watch.luau
# saw ready.txt
```

It prints `saw ready.txt` once on neoc and on Lute, also with sixteen copies run at once, each in a folder of its own that only its main thread writes and removes. Where no event ever comes, it prints `no event came within 5 s` and still removes its folder. Matching Lute's callback count would mean reading FSEvents directly, because notify, which neoc uses, splits each FSEvents record into one event per flag ([issue](../../.issues/notify/an-fsevents-record-becomes-one-event-per-flag.md)).

[Journal: on macOS, `fs.watch` calls back more often than Lute's](log/2026-12-07-watch-calls-back-more-often-on-macos.md) · [Run my Lute project unchanged](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)
