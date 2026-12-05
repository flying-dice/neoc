local http = require("resty.http")
local json = require("cjson.safe")
local rapidjson = require("rapidjson")
local url = "http://" .. assert(os.getenv("NEOC_BENCH_UPSTREAM")) .. "/result"
local client = assert(http.new())
client:set_timeout(2000)
local head = { method = "HEAD" }
local function parse(body)
    assert(not body:find("\0", 1, true), "JSON contains a raw NUL byte")
    local document = rapidjson.Document()
    assert(document:parse(body))
    return document
end
local probe = rapidjson.Document()
assert(not probe:parse('{"status":202,"unused":[1,]}'))
assert(not probe:parse('{"status":202,"unused":"' .. string.char(255) .. '"}'))
local function project()
    local response = assert(client:request_uri(url))
    local parsed = assert(json.decode(response.body))
    local fields = { status = parsed.status, result = parsed.result, missing = parsed.missing }
    return response.status == 200 and fields.status == 202 and fields.result == "accepted"
        and fields.missing == nil and fields.records == nil
end
return {
    { "fetch-and-select-fields-from-512-row-json", function()
        local response = assert(client:request_uri(url))
        local document = parse(response.body)
        local status = document:get("/status")
        local result = document:get("/result")
        return response.status == 200 and status == 202 and result == "accepted"
            and document:get("/missing") == nil
    end, true },
    { "fetch-decode-and-project-512-row-json", function() return project() end, true },
    { "fetch-response-headers", function()
        local response = assert(client:request_uri(url, head))
        return response.status == 200 and response.headers["content-type"] == "application/json"
    end, true },
}
