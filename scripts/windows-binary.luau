-- Story 036: neoc's Windows release binary starts on a stock Windows machine. The release runs both checks:
--
--   scripts/lute.sh run scripts/windows-binary.luau imports <neoc.exe>   in build:windows-x86_64, on the built binary
--   scripts/lute.sh run scripts/windows-binary.luau smoke <neoc.exe>     in smoke:windows-x86_64, on the candidate
--
-- `imports` reads the PE import table and refuses a DLL Windows doesn't ship, naming it (neoc 0.3.0 imported MinGW's
-- libstdc++-6.dll and did not start). `smoke` starts the binary and runs Luau with it. Exit 0 on success, 1 with the
-- reason otherwise. Its spec is scripts/features/windows-binary.feature.

local fs = require("@std/fs")
local process = require("@lute/process")
local tooling = require("./tooling")

local windowsBinary = {}

-- DLLs every supported Windows ships (lower case). api-ms-win-* API sets are Windows' too.
local SYSTEM: { [string]: boolean } = {}
for _, name in
	{
		"advapi32", "bcrypt", "bcryptprimitives", "crypt32", "dbghelp", "iphlpapi", "kernel32", "msvcrt", "ncrypt",
		"ntdll", "ole32", "oleaut32", "pdh", "powrprof", "psapi", "secur32", "shell32", "user32", "userenv", "ws2_32",
	}
do
	SYSTEM[name .. ".dll"] = true
end

local function isSystem(dll: string): boolean
	local lower = string.lower(dll)
	return SYSTEM[lower] == true or string.match(lower, "^api%-ms%-win%-[%w%-]+%.dll$") ~= nil
end

--- The DLL names a PE file imports, in file order; errors with "not a Windows binary" when it can't be read as one.
function windowsBinary.imports(data: string): { string }
	local function u16(at: number): number
		return (string.unpack("<I2", data, at + 1))
	end
	local function u32(at: number): number
		return (string.unpack("<I4", data, at + 1))
	end
	if #data < 64 or string.sub(data, 1, 2) ~= "MZ" then
		error("not a Windows binary (no MZ header)", 0)
	end
	local pe = u32(0x3C)
	if pe + 24 > #data or string.sub(data, pe + 1, pe + 4) ~= "PE\0\0" then
		error("not a Windows binary (no PE signature)", 0)
	end
	local sections = u16(pe + 6)
	local optionalSize = u16(pe + 20)
	local optional = pe + 24
	local magic = u16(optional)
	local directories = if magic == 0x20B then optional + 112 elseif magic == 0x10B then optional + 96 else nil
	if directories == nil then
		error(`not a Windows binary (optional header magic 0x{string.format("%X", magic)})`, 0)
	end
	local importRva = u32(directories + 8)
	if importRva == 0 then
		return {}
	end
	local table0 = optional + optionalSize
	local function offset(rva: number): number
		for i = 0, sections - 1 do
			local s = table0 + i * 40
			local virtualSize, address, rawSize, raw = u32(s + 8), u32(s + 12), u32(s + 16), u32(s + 20)
			if rva >= address and rva < address + math.max(virtualSize, rawSize) then
				return rva - address + raw
			end
		end
		error(`not a Windows binary (RVA 0x{string.format("%X", rva)} is in no section)`, 0)
	end
	local names = {}
	local at = offset(importRva)
	while at + 20 <= #data do
		local nameRva = u32(at + 12)
		if nameRva == 0 then
			break
		end
		local start = offset(nameRva) + 1
		local stop = string.find(data, "\0", start, true) or (#data + 1)
		table.insert(names, string.sub(data, start, stop - 1))
		at += 20
	end
	return names
end

local function checkImports(path: string): number
	local ok, data = pcall(fs.readFileToString, path)
	if not ok then
		tooling.eprint(`cannot read {path}: {data}`)
		return 1
	end
	local read, names = pcall(windowsBinary.imports, data)
	if not read then
		tooling.eprint(`{path}: {names}`)
		return 1
	end
	local foreign, seen = {}, {}
	for _, name in names do
		local lower = string.lower(name)
		if not seen[lower] then
			seen[lower] = true
			print(lower)
			if not isSystem(name) then
				table.insert(foreign, name)
			end
		end
	end
	for _, name in foreign do
		tooling.eprint(`neoc.exe imports {name}, which Windows doesn't ship: link it statically`)
	end
	return if #foreign == 0 then 0 else 1
end

local SNIPPET = 'local json = require("@std/json"); print(json.serialize(json.deserialize("[1, null]")))'

local function describe(result: tooling.Result): string
	local said = tooling.trim(result.stdout .. result.stderr)
	return `exit {result.exitcode}, {if said == "" then "no output" else said}`
end

local function smoke(path: string): number
	local version = tooling.run({ path, "--version" })
	if not version.ok or not string.match(version.stdout, "^neoc %d") then
		tooling.eprint(`{path} did not start: {describe(version)}`)
		return 1
	end
	print(tooling.trim((string.match(version.stdout, "^[^\n]*") :: string)))
	local run = tooling.run({ path, "run", "--no-prompt", "-e", SNIPPET })
	local got = tooling.trim(run.stdout)
	if not run.ok or got ~= "[1, null]" then
		tooling.eprint(`{path} did not run Luau: expected [1, null], got {describe(run)}`)
		return 1
	end
	print(got)
	return 0
end

if tooling.isMain("windows-binary.luau") then
	tooling.guard(function()
		local command, path = process.args[2], process.args[3]
		if command == "imports" and path then
			return checkImports(path)
		elseif command == "smoke" and path then
			return smoke(path)
		end
		tooling.eprint("usage: windows-binary.luau imports <neoc.exe> | smoke <neoc.exe>")
		return 2
	end)
end

return windowsBinary
