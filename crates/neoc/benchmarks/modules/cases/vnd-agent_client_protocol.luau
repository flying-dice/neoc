-- benchmark-cleanup
local acp = require("vnd:agent_client_protocol")
local process = require("std:process")
local agent = assert(process.spawn { program = "python3", args = { "-u", "-c", [[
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
]] } })

local pending = ""
local function read_line()
    while true do
        local newline = pending:find("\n", 1, true)
        if newline then
            local line = pending:sub(1, newline - 1)
            pending = pending:sub(newline + 1)
            return line
        end
        local chunk, err = agent:read()
        assert(err == nil, tostring(err))
        if not chunk then return nil end
        pending ..= chunk
    end
end
local transport = acp.Lines.from_functions {
    read = read_line,
    write = function(line) assert(agent:write(line .. "\n")) end,
}
local connection = assert(acp.Client.v1():name("bench-client"):connect(transport))
local initialized = assert(connection:send_request { protocol_version = 1 })
assert(initialized.protocol_version == 1 and initialized.agent_info.name == "bench-agent")
local session = assert(connection:build_session("/"):start_session())
assert(session.session_id == "bench-session")
local row = string.rep("job-segment-", 16) .. "ready"
local prompt = string.rep(row .. "\n", 15) .. row
local small = "Café"

local function exchange(text, updates)
    assert(session:send_prompt(text))
    local chunks = table.create(updates)
    for i = 1, updates do
        local message = assert(session:read_update())
        assert(message.type == "update" and message.update.type == "agent_message_chunk")
        chunks[i] = message.update.content.text
    end
    local done = assert(session:read_update())
    return connection ~= nil and done.type == "prompt_response" and done.stop_reason == "end_turn"
        and table.concat(chunks, "\n") == text
end

local function cleanup()
    assert(agent:close_stdin())
    local status = assert(agent:wait())
    -- Let the ACP reader consume EOF before the CLI drops the Lua VM.
    local message, closed = session:read_update()
    while message do
        message, closed = session:read_update()
    end
    connection:close()
    agent:close()
    assert(status.success and closed and closed.kind == "closed", "benchmark agent did not shut down cleanly")
end

return {
    { "prompt-with-16-updates", function() return exchange(prompt, 16) end, true },
    { "prompt-with-one-unicode-update", function() return exchange(small, 1) end, true },
}, cleanup
