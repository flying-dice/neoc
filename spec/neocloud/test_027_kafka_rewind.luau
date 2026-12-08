--!nocheck
-- Story 027: recover a stored offset after the broker log changes.

local helpers = require("./helpers")
local target = require("../harness/target")
local proc = require("../harness/proc")
local json = require("@std/json")

local STORY = { "neocloud", "027" }
local TOPIC = "neocloud.messages"
local IMAGE = proc.getenv("NEOCLOUD_SPEC_KAFKA_IMAGE")
local CONSUMER = helpers.routed(
	"return tostring(kv.get(req.path))",
	[==[
local kv = require("neocloud:kv")
require("neocloud:queue").on_message("jobs", function(message)
    kv.put("/" .. message:body():get("task"), "delivered")
end)]==]
)

--- The `disposable_broker` fixture: a Redpanda container, removed when the test ends. Returns address, rpk.
local function disposableBroker(t: any): (string, (...any) -> string)
	if not target.isDocker() or IMAGE == nil or IMAGE == "" then
		t:skip("The Kafka offset test needs the Docker target and disposable broker image from with-api-adapters.sh")
	end
	local port = helpers.free_port()
	local address = `host.docker.internal:{port}`
	local started = proc.run({
		"docker", "run", "-d", "--rm", "--publish", `{port}:9092`, "--add-host", "host.docker.internal:host-gateway",
		IMAGE, "redpanda", "start", "--overprovisioned", "--smp=1", "--memory=512M", "--reserve-memory=0M",
		"--node-id=0", "--check=false", "--kafka-addr=0.0.0.0:9092", `--advertise-kafka-addr={address}`,
	}, { timeout = 600 })
	assert(started.code == 0, "docker run failed:\n" .. started.stderr)
	local broker = string.gsub(started.stdout, "%s+$", "")
	t:cleanup(function()
		proc.run({ "docker", "rm", "-f", broker })
	end)

	-- `rpk(args..., payload)`: the arguments are strings; a trailing { payload = text } table feeds standard input
	local function rpk(...: any): string
		local args = { ... }
		local payload = nil
		if type(args[#args]) == "table" then
			payload = args[#args].payload
			table.remove(args)
		end
		local argv = { "docker", "exec", "-i", broker, "rpk" }
		for _, a in args do
			table.insert(argv, a)
		end
		local r = proc.run(argv, { stdin = payload, timeout = 25 })
		assert(r.code == 0, `rpk {table.concat(args, " ")} failed ({r.code}):\n{r.stderr}`)
		return r.stdout
	end

	assert(helpers.until_(function()
		return string.find(rpk("cluster", "health"), "Healthy:%s+true") ~= nil
	end, 25, 0.25))
	return address, rpk
end

return function(spec)
	for _, change in { "recreated-topic", "trimmed-log" } do
		spec.test(`a broker log older or newer than the stored offsets is rewound [{change}]`, { story = STORY, ac = 2 }, function(t)
			-- Move the broker log outside a committed offset and verify that NeoCloud resumes and acknowledges delivery.
			local address, rpk = disposableBroker(t)
			local node = t.fresh_node("spec-kafka-rewind", { args = { "--kafka-brokers", address, "--kafka-partitions", "1" } })
			local app = node:unique("rewind")
			spec.eq(
				node:deploy(app, { ["main.luau"] = CONSUMER }, {
					apis = { "neocloud:http", "neocloud:kv", "neocloud:queue" },
					queues = { jobs = helpers.obj({}) },
				}).status,
				201
			)

			local function offset()
				return node.stack:psql(`SELECT next_offset FROM kafka_offsets WHERE topic = '{TOPIC}' AND partition = 0`)
			end

			for number = 0, 2 do
				local task = `seed-{number}`
				local result = node:post(`/api/apps/{app}/queues/jobs/messages`, { body = { task = task } })
				spec.ok(result.status == 202, result)
				spec.ok(helpers.until_(function()
					return node:app(app, "/" .. task).text == "delivered"
				end, 15))
			end
			spec.ok(helpers.until_(function()
				return offset() == "3"
			end, 10))
			node:stop()
			local record = json.deserialize(rpk("topic", "consume", TOPIC, "--offset", "2", "--num", "1", "--format", "%v"))

			local function publish(task: string): number
				local document = table.clone(record)
				document.body = { task = task }
				return tonumber(
					spec.trim(rpk("topic", "produce", TOPIC, "--partition", "0", "--output-format", "%o\n", { payload = json.serialize(document) .. "\n" }))
				) :: number
			end

			local final
			if change == "recreated-topic" then
				rpk("topic", "delete", TOPIC)
				spec.ok(helpers.until_(function()
					return not spec.contains(rpk("topic", "list"), TOPIC)
				end, 10, 0.25))
				rpk("topic", "create", TOPIC, "--partitions", "1")
				final = publish("recovered")
				spec.eq(final, 0)
			else
				spec.eq(publish("trimmed"), 3)
				final = publish("recovered")
				spec.eq(final, 4)
				rpk("topic", "trim-prefix", TOPIC, "--partitions", "0", "--offset", tostring(final), "--no-confirm")
			end

			node:start()
			spec.ok(helpers.until_(function()
				return node:app(app, "/recovered").text == "delivered"
			end, 20))
			spec.ok(helpers.until_(function()
				return offset() == tostring(final + 1)
			end, 10))
			spec.eq(node:app(app, "/trimmed").text, "nil")
			spec.has(node:log(), "committed offset is outside the log: resuming at its start")
		end)
	end
end
