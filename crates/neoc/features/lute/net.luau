local net = require("@lute/net")

local server = net.server.serve({
	hostname = "127.0.0.1",
	port = 0,
	handler = function(request)
		return {
			status = 201,
			headers = { ["x-echo"] = request.method .. " " .. request.path },
			body = "got " .. request.body .. " q=" .. tostring(request.query.q),
		}
	end,
})
print(server.hostname, server.port > 0)

local response = net.client.request(`http://{server.hostname}:{server.port}/things?q=1`, {
	method = "POST",
	body = "hello",
})
print(response.status, response.ok, response.body, response.headers["x-echo"])

local plain = net.server.serve({
	hostname = "127.0.0.1",
	port = 0,
	handler = function()
		return "plain text"
	end,
})
local second = net.client.request(`http://127.0.0.1:{plain.port}/`)
print(second.status, second.ok, second.body)
plain.close()
server.close()
