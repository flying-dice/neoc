local http = require("resty.http")
local json = require("cjson.safe")
local base = "http://" .. assert(os.getenv("NEOC_BENCH_UPSTREAM")) .. "/v1.44"
local client = assert(http.new())
client:set_timeout(5000)
local options = { query = { all = "true", filters = '{"status":["running"]}' } }
return {
    { "list-64-container-responses", function()
        local response = assert(client:request_uri(base .. "/containers/json", options))
        assert(response.status == 200, response.body)
        local rows = assert(json.decode(response.body))
        return #rows == 64 and rows[1].Names[1] == "/worker-1" and rows[64].Id == "id-64"
            and rows[32].Labels["com.docker.compose.project"] == "bench"
    end, true },
    { "inspect-one-container-response", function()
        local response = assert(client:request_uri(base .. "/containers/worker-1/json"))
        assert(response.status == 200, response.body)
        local row = assert(json.decode(response.body))
        return row.Id == "id-1" and row.Name == "/worker-1" and row.State.Running
    end, true },
}
