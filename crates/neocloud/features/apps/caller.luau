-- Calls PROVIDER's `hello` export by the bare name it writes; a failure is answered as a 502 with its reason (story 045).
local http = require("neocloud:http")

http.on_request(function()
  local ok, answer = pcall(function()
    return require("ipc://PROVIDER/hello")("caller")
  end)
  if ok then
    return answer
  end
  return http.response(502, { error = tostring(answer) })
end)
