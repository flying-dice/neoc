-- Stamp a release version into the workspace Cargo.toml.
--
--   scripts/lute.sh run scripts/stamp-version.luau v1.2.3[-pre]
--
-- Accepts tags of the form v<major>.<minor>.<patch> with an optional -<pre> suffix, rewrites [workspace.package]
-- version in place, and prints the bare version (v1.2.3 -> 1.2.3). Used by the release workflow on its CI checkout only;
-- nothing is committed back. Exit codes: 0 stamped, 1 not a release tag or the stamp did not take.

local process = require("@lute/process")
local tooling = require("./tooling")

local function dirname(path: string): string
	return string.match(path, "^(.*)/[^/]*$") or ""
end

-- A numeric identifier: 0, or a digit run that does not start with 0.
local function numeric(text: string): boolean
	return string.match(text, "^[0-9]+$") ~= nil and (text == "0" or string.sub(text, 1, 1) ~= "0")
end

--- The bare version of a release tag (`vMAJOR.MINOR.PATCH[-pre]`), or nil.
local function parse(tag: string): string?
	local core, pre = string.match(tag, "^v([^-]*)(.*)$")
	if core == nil then
		return nil
	end
	local parts = tooling.split(core, ".")
	if #parts ~= 3 then
		return nil
	end
	for _, part in parts do
		if not numeric(part) then
			return nil
		end
	end
	if pre ~= "" and string.match(pre, "^%-[0-9A-Za-z.%-]+$") == nil then
		return nil
	end
	return core .. pre
end

local function main(): number
	local tag = process.args[2] or ""
	local version = parse(tag)
	if version == nil then
		tooling.eprint(`error: '{tag}' is not a release tag (expected vMAJOR.MINOR.PATCH[-pre])`)
		return 1
	end

	local script = process.args[1]
	local root = if dirname(script) == "" then ".." else `{dirname(script)}/..`
	local manifest = `{tooling.realpath(root)}/Cargo.toml`
	local text = tooling.read(manifest)
	if text == nil then
		tooling.eprint(`error: could not stamp version into {manifest}`)
		return 1
	end

	-- the first `version = "..."` line only ([workspace.package])
	local lines = string.split(text, "\n")
	for i, line in lines do
		if string.match(line, '^version = ".*"$') then
			lines[i] = `version = "{version}"`
			break
		end
	end
	tooling.writeFile(manifest, table.concat(lines, "\n"))

	local count = 0
	for _, line in string.split(tooling.read(manifest) or "", "\n") do
		if line == `version = "{version}"` then
			count += 1
		end
	end
	if count ~= 1 then
		tooling.eprint(`error: could not stamp version into {manifest}`)
		return 1
	end

	print(version)
	return 0
end

tooling.guard(main)
