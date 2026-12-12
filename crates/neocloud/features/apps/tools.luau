-- A provider whose export says which copy answered: COPY is replaced per deploy (story 045).
local http = require("neocloud:http")

http.on_request(function()
  return "COPY"
end)

return {
  hello = function(name)
    return "COPY says hello to " .. name
  end,
}
