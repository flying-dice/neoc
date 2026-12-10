-- Story 036: neoc's Windows release binary starts on a stock Windows machine. The release runs both checks:
--
--   scripts/lute.sh run scripts/windows-binary.luau imports <neoc.exe>   in build:windows-x86_64, on the built binary
--   ./scripts/lute.ps1 run scripts/windows-binary.luau smoke <neoc.exe>  in smoke:windows-x86_64, on the candidate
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

--- The DLL names a PE file imports, normal and delay-loaded, in file order. Anything it can't read in full is an error,
--- never a shorter list: every read must lie in the file and in its section's bytes on disk, each table must end with
--- its zero entry, and each name with a NUL. Errors start with "not a Windows binary" or "cannot read its imports".
function windowsBinary.imports(data: string): { string }
	local function need(ok: boolean, why: string)
		if not ok then
			error(why, 0)
		end
	end
	local function u16(at: number): number
		need(at >= 0 and at + 2 <= #data, "not a Windows binary (truncated header)")
		return (string.unpack("<I2", data, at + 1))
	end
	local function u32(at: number): number
		need(at >= 0 and at + 4 <= #data, "not a Windows binary (truncated header)")
		return (string.unpack("<I4", data, at + 1))
	end
	need(#data >= 64 and string.sub(data, 1, 2) == "MZ", "not a Windows binary (no MZ header)")
	local pe = u32(0x3C)
	need(pe + 24 <= #data and string.sub(data, pe + 1, pe + 4) == "PE\0\0", "not a Windows binary (no PE signature)")
	local sections = u16(pe + 6)
	local optionalSize = u16(pe + 20)
	local optional = pe + 24
	local magic = u16(optional)
	local count = if magic == 0x20B then optional + 108 elseif magic == 0x10B then optional + 92 else nil
	need(count ~= nil, `not a Windows binary (optional header magic 0x{string.format("%X", magic)})`)
	local directories = (count :: number) + 4
	local entries = u32(count :: number)
	need(directories + entries * 8 <= optional + optionalSize, "not a Windows binary (data directories past the optional header)")
	local table0 = optional + optionalSize
	need(table0 + sections * 40 <= #data, "not a Windows binary (section table past the end of the file)")

	-- The section that holds `rva` on disk: the file offset of `rva` and the end of that section's bytes in the file.
	local function locate(rva: number): (number, number)
		for i = 0, sections - 1 do
			local s = table0 + i * 40
			local address, rawSize, raw = u32(s + 12), u32(s + 16), u32(s + 20)
			if rva >= address and rva < address + rawSize then
				local stop = raw + rawSize
				need(stop <= #data, "cannot read its imports (a section runs past the end of the file)")
				return rva - address + raw, stop
			end
		end
		error(`cannot read its imports (RVA 0x{string.format("%X", rva)} is not in any section's bytes on disk)`, 0)
	end
	local function name(rva: number): string
		local start, stop = locate(rva)
		local nul = string.find(data, "\0", start + 1, true)
		need(nul ~= nil and nul <= stop, "cannot read its imports (a DLL name has no end)")
		local text = string.sub(data, start + 1, (nul :: number) - 1)
		need(text ~= "", "cannot read its imports (an empty DLL name)")
		return text
	end
	-- Walks the table a data directory names (`rva`, `declared` bytes) of `size`-byte entries until its all-zero entry,
	-- calling `each` with every other entry. The zero entry must lie within both the declared span and the section's
	-- bytes on disk.
	local function walk(rva: number, declared: number, size: number, what: string, each: (number) -> ())
		need(declared >= size, `cannot read its imports (the {what} directory declares {declared} bytes, less than one entry)`)
		local at, stop = locate(rva)
		stop = math.min(stop, at + declared)
		while true do
			need(at + size <= stop, `cannot read its imports (the {what} table has no end within its declared size)`)
			if string.sub(data, at + 1, at + size) == string.rep("\0", size) then
				return
			end
			each(at)
			at += size
		end
	end
	-- A data directory: nil when it is absent (address and size both zero), an error when only one of them is.
	local function directory(index: number, what: string): (number?, number)
		if entries <= index then
			return nil, 0
		end
		local rva, declared = u32(directories + index * 8), u32(directories + index * 8 + 4)
		if rva == 0 and declared == 0 then
			return nil, 0
		end
		need(rva ~= 0 and declared ~= 0, `cannot read its imports (the {what} directory has an address or a size but not both)`)
		return rva, declared
	end

	local names = {}
	local importRva, importSize = directory(1, "import")
	if importRva then
		walk(importRva, importSize, 20, "import", function(at)
			table.insert(names, name(u32(at + 12)))
		end)
	end
	local delayRva, delaySize = directory(13, "delay-load import")
	if delayRva then
		walk(delayRva, delaySize, 32, "delay-load import", function(at)
			-- bit 0 of the attributes says the entry holds RVAs; the old form holds addresses, which this doesn't read
			need(bit32.band(u32(at), 1) == 1, "cannot read its imports (an old-style delay-load entry)")
			table.insert(names, name(u32(at + 4)))
		end)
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
	if #names == 0 then
		tooling.eprint(`{path}: cannot read its imports (none found; neoc.exe imports at least kernel32.dll)`)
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
	local folder = tooling.mktemp("neoc-windows-package")
	tooling.writeFile(folder .. "/main.luau", 'print(require("./double")(21))\n')
	tooling.writeFile(folder .. "/double.luau", "return function(n) return n * 2 end\n")
	local packageRun = tooling.run({ path, "run", "--no-prompt", folder })
	tooling.rmrf(folder)
	if not packageRun.ok or tooling.trim(packageRun.stdout) ~= "42" then
		tooling.eprint(`{path} did not run the folder package: expected 42, got {describe(packageRun)}`)
		return 1
	end
	print(tooling.trim(packageRun.stdout))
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
