local http = require("resty.http")
local client = assert(http.new())
client:set_timeout(2000)
local url = "http://" .. assert(os.getenv("NEOC_BENCH_UPSTREAM")) .. "/health"
return {
    { "get-health-body-and-status", function()
        local r = assert(client:request_uri(url))
        return r.status == 200 and r.body == '{"ready":true}'
    end, true },
}
