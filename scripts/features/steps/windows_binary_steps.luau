-- Steps for scripts/features/windows-binary.feature. The script is a black box, run as the release runs it; the
-- binaries are written here: a minimal PE32+ file whose import table names the given DLLs, or a shell program standing
-- in for neoc.exe. "it passes", "it fails" and "it reports" are shared (lockfiles_steps.luau) and read `context.run`.

local fs = require("@std/fs")
local process = require("@lute/process")
local tooling = require("../../tooling")

local function script(): string
	return tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/windows-binary.luau`)
end

--- A PE32+ file with one section at RVA 0x1000 (file offset 0x200) that holds the import descriptors and the names.
local function pe(dlls: { string }): string
	local descriptors = (#dlls + 1) * 20
	local names, rvas = {}, {}
	local at = descriptors
	for _, dll in dlls do
		table.insert(rvas, 0x1000 + at)
		table.insert(names, dll .. "\0")
		at += #dll + 1
	end
	local idata = {}
	for _, rva in rvas do
		table.insert(idata, string.pack("<I4I4I4I4I4", 0, 0, 0, rva, 0))
	end
	table.insert(idata, string.rep("\0", 20))
	local section = table.concat(idata) .. table.concat(names)
	section ..= string.rep("\0", 0x1000 - #section)
	local dos = "MZ" .. string.rep("\0", 0x3C - 2) .. string.pack("<I4", 0x40)
	local coff = "PE\0\0" .. string.pack("<I2I2I4I4I4I2I2", 0x8664, 1, 0, 0, 0, 240, 0x22)
	local optional = string.pack("<I2", 0x20B) .. string.rep("\0", 106) .. string.pack("<I4", 16)
	local directories = string.pack("<I4I4", 0, 0) .. string.pack("<I4I4", 0x1000, descriptors) .. string.rep("\0", 14 * 8)
	local header = string.pack("<c8I4I4I4I4", ".idata", 0x1000, 0x1000, 0x1000, 0x200) .. string.rep("\0", 16)
	local head = dos .. coff .. optional .. directories .. header
	return head .. string.rep("\0", 0x200 - #head) .. section
end

local function program(context, body: string)
	context.binary = `{context.repo}/neoc.exe`
	tooling.writeFile(context.binary, "#!/bin/sh\n" .. body)
	assert(tooling.run({ "chmod", "+x", context.binary }).ok)
end

return function(step)
	step('a Windows binary that imports "{dlls}"', function(context, dlls)
		local list = {}
		for _, d in tooling.split(dlls, ",") do
			table.insert(list, tooling.trim(d))
		end
		context.binary = `{context.repo}/neoc.exe`
		fs.writeStringToFile(context.binary, pe(list))
	end)

	step("a file that isn't a Windows binary", function(context)
		context.binary = `{context.repo}/neoc.exe`
		fs.writeStringToFile(context.binary, "#!/bin/sh\necho hello\n")
	end)

	step(
		'a program that prints "{version}" for --version and "{result}" for the Luau snippet',
		function(context, version, result)
			program(
				context,
				`if [ "$1" = --version ]; then echo "{version}"; exit 0; fi\n`
					.. `[ "$1 $2 $3" = "run --no-prompt -e" ] || exit 2\necho "{result}"\n`
			)
		end
	)

	step("a program that exits 127 without output", function(context)
		program(context, "exit 127\n")
	end)

	step("I check its imports", function(context)
		context.run = tooling.run({ process.execPath(), "run", script(), "imports", context.binary })
	end)

	step("I run the smoke test on it", function(context)
		context.run = tooling.run({ process.execPath(), "run", script(), "smoke", context.binary })
	end)
end
