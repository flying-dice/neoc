local thread = require("@neoc/thread")
local source = "local args = ...; return { doubled = args.count * 2 }"
local arguments = { count = 21 }
local missing, err = thread.spawn_file("/dev/null/__neoc_benchmark_worker_missing__")
assert(missing == nil and err.kind == "unreadable")
local cores = assert(thread.available_parallelism())
assert(cores >= 1)

return {
    { "spawn-await-worker", function()
        local worker = assert(thread.spawn(source, arguments))
        return assert(worker:await()).doubled
    end, 42 },
    { "available-parallelism", function()
        return thread.available_parallelism()
    end, cores },
}
