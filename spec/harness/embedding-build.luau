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
-- Lute can exit 0 after an uncaught error: say it and exit 1
local ok, err = pcall(embedding.build, proc.abs(output), root)
if not ok then
	print("embedding build failed:\n" .. tostring(err))
	process.exit(1)
end
