-- A page whose link is absolute, as apps write them (story 045): WHO says which copy answered, APP is the app's bare name.
local http = require("neocloud:http")

http.on_request(function(req)
  if req.path == "/next" then
    return http.response(200, '<p data-testid="site-next">WHO next</p>', { ["content-type"] = "text/html" })
  end
  return http.response(200, '<a data-testid="site-link" href="/apps/APP/next">WHO</a>', { ["content-type"] = "text/html" })
end)
