local http = require("@neoc/http")
local env = require("@neoc/env")
local base = assert(env.var("NEOC_BENCH_UPSTREAM"))
local url = "http://" .. base .. "/result"
local get = { timeout = 2 }
local head = { method = "HEAD", timeout = 2 }
return {
    { "fetch-and-select-fields-from-512-row-json", function()
        local response = assert(http.fetch(url, get))
        local fields = assert(response:json_fields({ "status", "result", "missing" }))
        return response.status == 200 and fields:get("status") == 202 and fields:get("result") == "accepted"
            and not fields:has("missing") and not fields:has("records")
    end, true },
    { "fetch-decode-and-project-512-row-json", function()
        local response = assert(http.fetch(url, get))
        local parsed = assert(response:json())
        local fields = { status = parsed:get("status"), result = parsed:get("result"), missing = parsed:get("missing") }
        return response.status == 200 and fields.status == 202 and fields.result == "accepted"
            and fields.missing == nil and fields.records == nil
    end, true },
    { "fetch-response-headers", function()
        local response = assert(http.fetch(url, head))
        return response.status == 200 and response:header("content-type") == "application/json"
    end, true },
}
