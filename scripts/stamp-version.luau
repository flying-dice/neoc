-- Stamp a release version into the workspace Cargo.toml.
-- Usage: scripts/lute.sh run scripts/stamp-version.luau v1.2.3[-pre]
--
-- Accepts tags of the form v<major>.<minor>.<patch> with an optional
-- -<pre> suffix, rewrites [workspace.package] version in place, and prints
-- the bare version (v1.2.3 -> 1.2.3). Used by the release workflow on its
-- CI checkout only; nothing is committed back.

local process = require("@lute/process")
local tooling = require("./tooling")

--- The version in a release tag (`v1.2.3`, `v1.2.3-rc.1`), or nil when it is not one.
local function parse(tag: string): string?
	local major, minor, patch, rest = string.match(tag, "^v(%d+)%.(%d+)%.(%d+)(.*)$")
	if major == nil then
		return nil
	end
	for _, part in { major, minor, patch } do
		if #part > 1 and string.sub(part, 1, 1) == "0" then
			return nil
		end
	end
	if rest ~= "" and not string.match(rest, "^%-[%w%.%-]+$") then
		return nil
	end
	return string.sub(tag, 2)
end

local function main(): number
	local tag = process.args[2] or ""
	local version = parse(tag)
	if version == nil then
		tooling.eprint(`error: '{tag}' is not a release tag (expected vMAJOR.MINOR.PATCH[-pre])`)
		return 1
	end

	local script = process.args[1]
	local root = tooling.realpath(`{string.match(script, "^(.*)/[^/]*$") or "."}/..`)
	local manifest = `{root}/Cargo.toml`
	-- the first `version = "..."` line only ([workspace.package])
	local text = tooling.read(manifest)
	if text == nil then
		tooling.eprint(`error: could not stamp version into {manifest}`)
		return 1
	end
	local stamped = false
	local lines = tooling.split(text, "\n")
	for i, line in lines do
		if not stamped and string.match(line, '^version = ".*"$') then
			lines[i] = `version = "{version}"`
			stamped = true
		end
	end
	tooling.writeFile(manifest, table.concat(lines, "\n"))

	local count = 0
	for _, line in tooling.split(table.concat(lines, "\n"), "\n") do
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
