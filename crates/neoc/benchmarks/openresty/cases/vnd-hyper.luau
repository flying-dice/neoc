local hyper = require("vnd:hyper")
local env = require("std:env")
local url = "http://" .. assert(env.var("NEOC_BENCH_UPSTREAM")) .. "/health"
return {
    { "get-health-body-and-status", function()
        local r = assert(hyper.get(url, { timeout = 2 }))
        return r.status == 200 and r.body == '{"ready":true}'
    end, true },
}
