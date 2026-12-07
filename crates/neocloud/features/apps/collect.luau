local http = require("neocloud:http")

-- What an app's `collectgarbage` answers: a count, and a refusal for each way of asking for a collection.
http.on_request(function()
  local count = collectgarbage("count")
  local okDefault, byDefault = pcall(collectgarbage)
  local okCollect, collect = pcall(collectgarbage, "collect")
  return `count: {typeof(count)} {count > 0 and count == math.floor(count)}\n`
    .. `collectgarbage(): {okDefault} {byDefault}\n`
    .. `collectgarbage("collect"): {okCollect} {collect}`
end)
