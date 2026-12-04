local bollard = require("vnd:bollard")
local env = require("std:env")
local base = assert(env.var("NEOC_BENCH_UPSTREAM"))
local docker = assert(bollard.connect { host = "tcp://" .. base, timeout = 5 })
local options = { all = true, filters = { status = { "running" } } }
return {
    { "list-64-container-responses", function()
        local rows = assert(docker:list_containers(options))
        return #rows == 64 and rows[1].Names[1] == "/worker-1" and rows[64].Id == "id-64"
            and rows[32].Labels["com.docker.compose.project"] == "bench"
    end, true },
    { "inspect-one-container-response", function()
        local row = assert(docker:inspect_container("worker-1"))
        return row.Id == "id-1" and row.Name == "/worker-1" and row.State.Running
    end, true },
}
