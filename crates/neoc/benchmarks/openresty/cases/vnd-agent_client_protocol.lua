-- A JSON-RPC client for the ACP subset used by the checked fixture.
local pipe = require("ngx.pipe")
local json = require("cjson.safe")
local child = assert(pipe.spawn({"python3", "-u", "-c", [=[
import json
import sys

def write(message):
    print(json.dumps({"jsonrpc": "2.0", **message}), flush=True)

for line in sys.stdin:
    request = json.loads(line)
    method = request["method"]
    if method == "initialize":
        result = {"protocolVersion": 1, "agentInfo": {"name": "bench-agent", "version": "1"}}
    elif method == "session/new":
        result = {"sessionId": "bench-session"}
    elif method == "session/prompt":
        params = request["params"]
        assert params["sessionId"] == "bench-session"
        for text in params["prompt"][0]["text"].split("\n"):
            write({"method": "session/update", "params": {"sessionId": "bench-session", "update": {
                "sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}}})
        result = {"stopReason": "end_turn"}
    else:
        raise ValueError(method)
    write({"id": request["id"], "result": result})
]=]}))
local id = 0
local function send(method, params)
    id = id + 1
    local msg = assert(json.encode({jsonrpc="2.0", id=id, method=method, params=params}))
    assert(child:write(msg .. "\n"))
end
local function receive()
    local line = assert(child:stdout_read_line())
    local message = assert(json.decode(line))
    assert(message.jsonrpc == "2.0")
    return message
end
local function result()
    local reply = receive()
    assert(reply.id == id and reply.result)
    return reply.result
end
send("initialize", {protocolVersion=1, clientInfo={name="bench-client",version="1"}})
assert(result().protocolVersion == 1)
send("session/new", {cwd="/", mcpServers={}})
local session = result().sessionId
assert(session == "bench-session")
local row = string.rep("job-segment-", 16) .. "ready"
local function exchange(text, count)
    send("session/prompt", {sessionId=session, prompt={{type="text",text=text}}})
    local chunks = {}
    for i = 1,count do
        local message = receive()
        local params = message.params
        assert(message.method == "session/update" and params.sessionId == session)
        assert(params.update.sessionUpdate == "agent_message_chunk" and params.update.content.type == "text")
        chunks[i] = params.update.content.text
    end
    return result().stopReason == "end_turn" and table.concat(chunks,"\n") == text
end
local prompt = string.rep(row .. "\n", 15) .. row
return {
    { "prompt-with-16-updates", function() return exchange(prompt,16) end, true },
    { "prompt-with-one-unicode-update", function() return exchange("Café",1) end, true },
}, function()
    assert(child:shutdown("stdin"))
    assert(child:wait())
end
