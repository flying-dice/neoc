local http = require("resty.http")
local json = require("cjson.safe")
local url = "http://" .. assert(os.getenv("NEOC_BENCH_UPSTREAM")) .. "/result"
local client = assert(http.new())
client:set_timeout(2000)
local head = { method = "HEAD" }
local function project()
    local response = assert(client:request_uri(url))
    local parsed = assert(json.decode(response.body))
    local fields = { status = parsed.status, result = parsed.result, missing = parsed.missing }
    return response.status == 200 and fields.status == 202 and fields.result == "accepted"
        and fields.missing == nil and fields.records == nil
end
return {
    { "fetch-and-select-fields-from-512-row-json", function() return project() end, true },
    { "fetch-decode-and-project-512-row-json", function() return project() end, true },
    { "fetch-response-headers", function()
        local response = assert(client:request_uri(url, head))
        return response.status == 200 and response.headers["content-type"] == "application/json"
    end, true },
}
