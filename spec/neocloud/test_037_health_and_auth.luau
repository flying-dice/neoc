--!nocheck
-- Story 037: Check that a node is healthy. The rest of the story (health, platform, token guard) is specified in
-- crates/neocloud/features/037-*.feature; what stays here needs a database killed, a node's log read or the Compose stack.
-- (The Karate run also runs against the candidate image, so the embedded-node facts are checked there too.)

local helpers = require("./helpers")
local target = require("../harness/target")
local proc = require("../harness/proc")

local STORY = { "neocloud", "037" }

--- Remove ANSI colour escapes (`re.sub(r"\x1b\[[0-9;]*m", "", text)`).
local function stripAnsi(text: string): string
	return (string.gsub(text, "\27%[[0-9;]*m", ""))
end

return function(spec)
	spec.test("healthz answers 503 when postgres does not", { story = STORY, ac = 1 }, function(t)
		-- ...and 503 `postgres: ...` when it does not.
		local n = helpers.Node.new(t.neocloud_bin(), t:tmp(), "spec-sick")
		t:cleanup(function()
			n:stop()
		end)
		n:start()
		if target.isDocker() then
			n:break_database() -- the stack's Postgres service stops
		else
			proc.run({ "kill", "-9", tostring(n:postmaster_pid()) })
		end
		local r = helpers.until_(function()
			local x = n:get("/api/healthz", { token = false })
			return if x.status == 503 then x else nil
		end, 40, 0.5)
		spec.ok(r ~= nil, n:get("/api/healthz", { token = false }))
		spec.startsWith(r.error, "postgres:", r)
	end)

	spec.test("the platform reports whether secrets are encrypted for the target", { story = STORY, ac = 2 }, function(t)
		-- `GET /api/platform` reports `secrets_encrypted`: true for a single embedded node (it makes its own key), false on the
		-- image target, whose unkeyed container node has none (the Karate feature's image run uses the image's embedded
		-- Postgres, not a Compose stack's shared one).
		local node = t.node()
		spec.eq(node:get("/api/platform").data.security.secrets_encrypted, not target.isDocker())
	end)

	spec.test("a node beyond loopback without a key or token warns at start and still starts", { story = STORY, ac = 3 }, function(t)
		-- A node that listens beyond the loopback address logs a warning at start when it has no API token (the control API and
		-- MCP are open); a cluster node with no cluster key (secrets stored as plain text) warns, loudly, whatever it listens on.
		local n = helpers.Node.new(t.neocloud_bin(), t:tmp(), "spec-wide", { listen_host = "0.0.0.0" })
		t:cleanup(function()
			n:stop()
		end)
		n:start()
		local log = string.lower(stripAnsi(n:log()))
		local tail = string.sub(log, -800)
		if target.isDocker() then -- a stack's nodes share a Postgres: a cluster, which must be given a key
			spec.ok(string.find(log, "warn.*no cluster key.*unencrypted") ~= nil, tail)
		else
			spec.ok(not spec.contains(log, "no cluster key"), "a single node makes its own key: " .. tail)
		end
		spec.ok(string.find(log, "warn.*no api token.*unauthenticated") ~= nil, tail)
		spec.eq(n:get("/api/healthz", { token = false }).status, 200, "it still starts")
	end)

	spec.test("a loopback node does not warn", { story = STORY, ac = 3 }, function(t)
		-- ...only a node beyond loopback warns.
		if target.isDocker() then
			t:skip("docker target: a container's node always listens beyond loopback (0.0.0.0, to be reachable), so it warns, rightly")
		end
		local node = t.node()
		local log = string.lower(node:log())
		spec.ok(not spec.contains(log, "cluster key") and not spec.contains(log, "api token"), string.sub(node:log(), -800))
	end)
end
