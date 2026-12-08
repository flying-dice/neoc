--!nocheck
-- Build and run the Rust embedding acceptance fixture.
--
--   check(t, case)               run one test of the prebuilt fixture (NEOC_EMBEDDING_BIN), skipping without it
--   build(destination, root)     compile the fixture with cargo and copy the executable to `destination`
--                                (`scripts/lute.sh run spec/harness/embedding-build.luau OUTPUT`)

local json = require("@std/json")
local proc = require("./proc")

local M = {}

function M.check(t: any, case: string)
	local binary = proc.getenv("NEOC_EMBEDDING_BIN")
	if binary == nil or binary == "" then
		t:skip("set NEOC_EMBEDDING_BIN to the prebuilt Rust embedding fixture")
	end
	local path = proc.abs(binary)
	assert(proc.isFile(path), `NEOC_EMBEDDING_BIN={binary} does not exist`)
	local result = proc.run({ path, "--exact", case }, { timeout = 20 })
	local text = result.stdout .. result.stderr
	if not (result.code == 0 and string.find(result.stdout, "1 passed; 0 failed; 0 ignored", 1, true)) then
		error("assertion failed\n" .. text, 2)
	end
end

--- `root` is the repository's root (default: this checkout's).
function M.build(destination: string, root: string?)
	local dir = root or proc.repo
	local result = proc.run({
		"cargo", "test", "--locked", "-p", "neoc-vm", "--profile", "release-neocloud",
		"--test", "embedding", "--no-run", "--message-format=json-render-diagnostics",
	}, { cwd = dir, timeout = 3600 })
	if result.code ~= 0 then
		error(`cargo test failed ({result.code}):\n{result.stderr}`)
	end
	local executables = {}
	for line in string.gmatch(result.stdout, "[^\n]+") do
		local item = json.deserialize(line)
		if item.reason == "compiler-artifact" and item.target.name == "embedding" and item.executable then
			table.insert(executables, item.executable)
		end
	end
	if #executables ~= 1 then
		error(`expected one compiled embedding fixture, found {#executables}`)
	end
	proc.copy(executables[1], destination)
end

return M
