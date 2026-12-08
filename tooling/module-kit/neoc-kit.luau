--!nonstrict
-- neoc module kit: test, bench and profile a neoc native module against Lute (or OpenResty) references. Run by the
-- `neoc-kit` launcher on the pinned Lute (`neoc-kit --help` lists the commands); the logic is in kit.luau.

local process = require("@lute/process")
local K = require("./kit")

-- Lute hands the script its own path first
local argv = {}
for index = 2, #process.args do
	table.insert(argv, process.args[index])
end

local ok, result = pcall(K.main, argv)
if ok then
	process.exit(result)
end
if type(result) == "table" and (result.kind == "SystemExit" or result.kind == "Drift") then
	if result.message ~= nil then
		K.err_write(tostring(result.message) .. "\n")
	end
	process.exit(result.code or 1)
end
if type(result) == "table" then
	K.err_write(`neoc-kit: {result.kind}: {result.message}\n`)
else
	K.err_write(`neoc-kit: internal error: {tostring(result)}\n`)
end
process.exit(1)
