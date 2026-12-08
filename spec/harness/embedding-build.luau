--!nocheck
-- Build the Rust embedding acceptance fixture and copy it to OUTPUT:
--
--   scripts/lute.sh run spec/harness/embedding-build.luau OUTPUT

local path = require("@std/path")
local process = require("@lute/process")
local embedding = require("./embedding")
local proc = require("./proc")

local output = process.args[2]
if output == nil or process.args[3] ~= nil then
	print("usage: scripts/lute.sh run spec/harness/embedding-build.luau OUTPUT")
	process.exit(2)
end
local root = path.format(path.resolve(path.dirname(process.args[1]), "..", ".."))
embedding.build(proc.abs(output), root)
