-- Steps for scripts/features/windows-binary.feature. The script is a black box, run as the release runs it; the
-- binaries are written here: a minimal PE32+ file whose import table names the given DLLs, or a shell program standing
-- in for neoc.exe. "it passes", "it fails" and "it reports" are shared (lockfiles_steps.luau) and read `context.run`.

local fs = require("@std/fs")
local process = require("@lute/process")
local tooling = require("../../tooling")

local function script(): string
	return tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/windows-binary.luau`)
end

type Shape = { delay: { string }?, unterminated: boolean?, nameOutside: boolean?, declared: number? }

--- A PE32+ file with one section at RVA 0x1000 (file offset 0x200): the DLL names, then the import descriptors, then
--- the delay-load descriptors. `unterminated` ends the section's bytes on disk right after the last import descriptor,
--- with no zero entry; `nameOutside` points the first name at an RVA no section holds; `declared` replaces the import
--- directory's size.
local function pe(dlls: { string }, shape: Shape?): string
	local opts = shape or {}
	local delay = opts.delay or {}
	local names, rvaOf = {}, {}
	local at = 0
	for _, dll in table.move(delay, 1, #delay, #dlls + 1, table.clone(dlls)) do
		rvaOf[dll] = 0x1000 + at
		table.insert(names, dll .. "\0")
		at += #dll + 1
	end
	local imports = {}
	for i, dll in dlls do
		local rva = if opts.nameOutside and i == 1 then 0x9000 else rvaOf[dll]
		table.insert(imports, string.pack("<I4I4I4I4I4", 0, 0, 0, rva, 0))
	end
	local importsAt = at
	local section = table.concat(names) .. table.concat(imports)
	local rawSize = 0x1000
	if opts.unterminated then
		rawSize = #section
	else
		section ..= string.rep("\0", 20)
	end
	local delayAt = #section
	for _, dll in delay do
		section ..= string.pack("<I4I4I4I4I4I4I4I4", 1, rvaOf[dll], 0, 0, 0, 0, 0, 0)
	end
	if #delay > 0 then
		section ..= string.rep("\0", 32)
	end
	section ..= string.rep("\0", 0x1000 - #section)
	local directory = {}
	for i = 0, 15 do
		if i == 1 and #dlls > 0 then
			table.insert(directory, string.pack("<I4I4", 0x1000 + importsAt, opts.declared or (#dlls + 1) * 20))
		elseif i == 13 and #delay > 0 then
			table.insert(directory, string.pack("<I4I4", 0x1000 + delayAt, (#delay + 1) * 32))
		else
			table.insert(directory, string.pack("<I4I4", 0, 0))
		end
	end
	local dos = "MZ" .. string.rep("\0", 0x3C - 2) .. string.pack("<I4", 0x40)
	local coff = "PE\0\0" .. string.pack("<I2I2I4I4I4I2I2", 0x8664, 1, 0, 0, 0, 240, 0x22)
	local optional = string.pack("<I2", 0x20B) .. string.rep("\0", 106) .. string.pack("<I4", 16)
	local header = string.pack("<c8I4I4I4I4", ".idata", 0x1000, 0x1000, rawSize, 0x200) .. string.rep("\0", 16)
	local head = dos .. coff .. optional .. table.concat(directory) .. header
	return head .. string.rep("\0", 0x200 - #head) .. section
end

local function list(text: string): { string }
	local out = {}
	for _, d in tooling.split(text, ",") do
		table.insert(out, tooling.trim(d))
	end
	return out
end

local function binary(context, data: string)
	context.binary = `{context.repo}/neoc.exe`
	fs.writeStringToFile(context.binary, data)
end

local function program(context, body: string)
	context.binary = `{context.repo}/neoc.exe`
	tooling.writeFile(context.binary, "#!/bin/sh\n" .. body)
	assert(tooling.run({ "chmod", "+x", context.binary }).ok)
end

return function(step)
	step('a Windows binary that imports "{dlls}" and delay-loads "{delayed}"', function(context, dlls, delayed)
		binary(context, pe(list(dlls), { delay = list(delayed) }))
	end)

	step('a Windows binary whose import table of "{dlls}" has no end', function(context, dlls)
		binary(context, pe(list(dlls), { unterminated = true }))
	end)

	step('a Windows binary that imports "{dlls}" with the first name outside the file', function(context, dlls)
		binary(context, pe(list(dlls), { nameOutside = true }))
	end)

	step('a Windows binary whose import directory for "{dlls}" declares {bytes} bytes', function(context, dlls, bytes)
		binary(context, pe(list(dlls), { declared = assert(tonumber(bytes)) }))
	end)

	step("a Windows binary that imports nothing", function(context)
		binary(context, pe({}))
	end)

	-- after the steps above, whose texts this one would also match
	step('a Windows binary that imports "{dlls}"', function(context, dlls)
		binary(context, pe(list(dlls)))
	end)

	step("a file that isn't a Windows binary", function(context)
		context.binary = `{context.repo}/neoc.exe`
		fs.writeStringToFile(context.binary, "#!/bin/sh\necho hello\n")
	end)

	step(
		'a program that prints "{version}" for --version, "{result}" for the snippet and "{packageResult}" for the folder package',
		function(context, version, result, packageResult)
			program(
				context,
				`if [ "$1" = --version ]; then echo "{version}"; exit 0; fi\n`
					.. `[ "$1 $2" = "run --no-prompt" ] || exit 2\n`
					.. `if [ "$3" = "-e" ]; then echo "{result}"; else test -f "$3/main.luau" && test -f "$3/double.luau" && echo "{packageResult}"; fi\n`
			)
		end
	)

	step("a program that exits 127 without output", function(context)
		program(context, "exit 127\n")
	end)

	step("I check its imports", function(context)
		context.run = tooling.run(tooling.selfRun(script(), "imports", context.binary))
	end)

	step("I run the smoke test on it", function(context)
		context.run = tooling.run(tooling.selfRun(script(), "smoke", context.binary))
	end)
end
