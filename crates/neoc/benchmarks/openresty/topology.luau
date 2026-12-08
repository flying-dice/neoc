--!nonstrict
-- The compose topology paired.luau records beside a run (with-services.sh sets NEOC_BENCH_TOPOLOGY from this):
--
--   scripts/lute.sh run crates/neoc/benchmarks/openresty/topology.luau BENCH_DIR "CONTAINER_ID..."
--
-- Prints {"files": {name: sha256}, "services": {name: {image, image_id, cpuset, nano_cpus, memory_bytes}}} as one JSON
-- line with sorted keys. CONTAINER_ID is the one-id-per-line output of `docker compose ps -q`.

local pylib = require("../lib/pylib")

local function main(argv: { string }): number
	local root = argv[1]
	local ids = pylib.splitlines(argv[2] or "")
	local command = { "docker", "inspect" }
	for _, id in ids do
		table.insert(command, id)
	end
	local containers = pylib.loads(pylib.output(command))
	local services = {}
	for _, container in containers do
		local config = container.Config
		local name = config.Labels["com.docker.compose.service"]
		local resources = container.HostConfig
		services[name] = {
			image = config.Image,
			image_id = container.Image,
			cpuset = resources.CpusetCpus,
			nano_cpus = resources.NanoCpus,
			memory_bytes = resources.Memory,
		}
	end
	local checksums = {}
	for _, f in { "compose.yaml", "upstream.py" } do
		checksums[f] = pylib.sha256(pylib.read(root .. "/" .. f))
	end
	print(pylib.dumps({ files = checksums, services = services }, { sortKeys = true }))
	return 0
end

if pylib.isMain("topology.luau") then
	pylib.exit(main)
end

return { main = main }
