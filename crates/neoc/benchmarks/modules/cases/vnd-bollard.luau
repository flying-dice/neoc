local bollard = require("vnd:bollard")
local hyper = require("vnd:hyper")
local net = require("std:net")
local objects = table.create(64)
for i = 1, 64 do
    objects[i] = string.format([[
        {"Id":"id-%d","Names":["/worker-%d"],"Image":"alpine:3.20","State":"running",
         "Status":"Up 2 hours","Labels":{"com.docker.compose.project":"bench"}}
    ]], i, i)
end
local body = "[" .. table.concat(objects, ",") .. "]"
local function json(payload, status)
    return { body = payload, status = status or 200, headers = { ["content-type"] = "application/json" } }
end
local server = assert(hyper.serve(assert(net.TcpListener.bind("127.0.0.1:0")), function(request)
    local path = request.path:gsub("^/v[%d.]+/", "/"):match("^[^?]+")
    if request.method == "GET" and path == "/version" then
        return json('{"Version":"25.0.3","ApiVersion":"1.44","Os":"linux"}')
    elseif request.method == "GET" and path == "/containers/json" then
        return json(body)
    elseif request.method == "GET" and path == "/containers/worker-1/json" then
        return json('{"Id":"id-1","Name":"/worker-1","State":{"Status":"running","Running":true}}')
    end
    return json('{"message":"No such container"}', 404)
end))
local docker = assert(bollard.connect { host = "tcp://" .. assert(server:addr()), timeout = 5 })
local missing, no_error = docker:inspect_container("absent")
assert(missing == nil and no_error == nil)
local opts = { all = true, filters = { status = { "running" } } }

return {
    { "list-64-container-responses", function()
        local rows = assert(docker:list_containers(opts))
        return server ~= nil and #rows == 64 and rows[1].Names[1] == "/worker-1" and rows[64].Id == "id-64"
            and rows[32].Labels["com.docker.compose.project"] == "bench"
    end, true },
    { "inspect-one-container-response", function()
        local row = assert(docker:inspect_container("worker-1"))
        return server ~= nil and row.Id == "id-1" and row.Name == "/worker-1" and row.State.Running
    end, true },
}
