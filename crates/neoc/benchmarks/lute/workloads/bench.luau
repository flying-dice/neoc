-- The shared driver of the paired workloads. It runs unchanged on Lute and on neoc: it reads its options from the
-- script's arguments (`key=value`, wherever they sit in `process.args`), and in `mode=check` prints the work's output
-- (the harness compares it across runtimes before any timing) or in `mode=time` runs `warm` untimed calls, then
-- `iters` timed calls, and prints the elapsed nanoseconds. `os.clock` is Luau's monotonic clock on both runtimes.
local process = require("@lute/process")

local bench = {}

export type Options = { mode: string, iters: number, warm: number, [string]: string | number }

function bench.options(): Options
	local options: Options = { mode = "time", iters = 1, warm = 0 }
	for _, arg in process.args do
		local key, value = string.match(arg, "^(%w+)=(.*)$")
		if key and value then
			options[key] = tonumber(value) or value
		end
	end
	return options
end

-- `work` does one operation and returns its result; `output` turns a result into the text the check compares.
function bench.run(options: Options, work: () -> any, output: (any) -> string)
	if options.mode == "check" then
		print(output(work()))
		return
	end
	local result
	for _ = 1, options.warm do
		result = work()
	end
	local started = os.clock()
	for _ = 1, options.iters do
		result = work()
	end
	local elapsed = os.clock() - started
	assert(result ~= nil, "the work returned nothing")
	print(string.format("ELAPSED_NS %d ITERS %d", math.floor(elapsed * 1e9), options.iters))
end

-- The whole file at `path`, through Lute's own native file API.
function bench.read(path: string): string
	local fs = require("@lute/fs")
	local handle = fs.open(path, "r")
	local text = fs.read(handle)
	fs.close(handle)
	return text
end

return bench
