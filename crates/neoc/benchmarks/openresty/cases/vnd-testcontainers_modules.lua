local http = require("resty.http")
local json = require("cjson.safe")
local socket = "unix:/var/run/neoc-engine/docker.sock"
local cmd = {"sh","-c","trap 'exit 0' TERM; echo neoc-ready; while :; do sleep 1 & wait $!; done"}
local payload = assert(json.encode({Image="alpine:3.20",Cmd=cmd}))
local function request(method, path, body)
    local client = assert(http.new())
    client:set_timeout(10000)
    assert(client:connect(socket))
    local r = assert(client:request({method=method,path=path,body=body,
        headers={Host="localhost",["Content-Type"]="application/json"}}))
    local text = assert(r:read_body())
    client:close()
    assert(r.status >= 200 and r.status < 300, text)
    return text
end
local function launch()
    local create = assert(json.decode(request("POST","/v1.47/containers/create",payload)))
    local path = "/v1.47/containers/" .. assert(create.Id)
    local ok, err = pcall(function()
        request("POST",path .. "/start","")
        local deadline = ngx.now() + 10
        while not request("GET",path .. "/logs?stdout=1&tail=1"):find("neoc-ready",1,true) do
            assert(ngx.now() < deadline, "readiness timed out")
            ngx.sleep(0.01)
        end
        request("POST",path .. "/stop?t=10","")
    end)
    request("DELETE",path .. "?force=1&v=1")
    assert(ok,err)
    return true
end
return {{ "start-wait-stop-remove",launch,true }}
