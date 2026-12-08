-- Fails unless rust-toolchain.toml pins an exact `1.x.y` and every other site
-- that names a Rust version agrees with it: the Dockerfile builder images (root and module kit),
-- and any `.github` workflow. A toolchain bump
-- is an explicit PR that edits all sites and fixes lint fallout.
--
--   scripts/lute.sh run scripts/check-toolchain-pin.luau

local process = require("@lute/process")
local tooling = require("./tooling")

--- Every `rust:<tag>` image reference in a text, as the tags (a `rust:` at a line start or after a space, tab, quote).
local function imageTags(text: string): { string }
	local tags = {}
	for _, line in tooling.lines(text) do
		local from = 1
		while true do
			local at, finish, tag = string.find(line, "rust:([%w._-]+)", from)
			if at == nil then
				break
			end
			local before = if at == 1 then "" else string.sub(line, at - 1, at - 1)
			if before == "" or string.match(before, "[%s\"']") then
				table.insert(tags, tag)
			end
			from = finish + 1
		end
	end
	return tags
end

local function main(): number
	local root = tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/..`)

	-- the channel: the values of every `channel = "..."` line of rust-toolchain.toml, one per line
	local channels = {}
	for _, line in tooling.lines(tooling.read(`{root}/rust-toolchain.toml`) or "") do
		local value = string.match(line, "^channel%s*=%s*\"([^\"]*)\"") or string.match(line, "^channel%s*=%s*'([^']*)'")
		if value then
			table.insert(channels, value)
		end
	end
	local channel = table.concat(channels, "\n")
	if not string.match(channel, "^1%.%d+%.%d+$") then
		tooling.eprint(`rust-toolchain.toml: channel must be an exact 1.x.y, got '{channel}'`)
		return 1
	end

	local status = 0
	local files = { "Dockerfile", "tooling/module-kit/Dockerfile" }
	local workflows = {}
	for _, rel in tooling.walk(`{root}/.github`) do
		if tooling.endsWith(rel, ".yml") or tooling.endsWith(rel, ".yaml") then
			table.insert(workflows, `.github/{rel}`)
		end
	end
	table.sort(workflows)
	for _, f in workflows do
		table.insert(files, f)
	end

	for _, f in files do
		local text = tooling.read(`{root}/{f}`) or ""
		-- Every `rust:<tag>` image reference must be `<channel>` or `<channel>-<variant>`.
		for _, tag in imageTags(text) do
			if tag ~= channel and not tooling.startsWith(tag, `{channel}-`) then
				tooling.eprint(`{f}: image 'rust:{tag}' does not match pinned {channel}`)
				status = 1
			end
		end
		-- Every `toolchain:` value and `dtolnay/rust-toolchain@<ref>` must be the channel.
		local values = {}
		for _, line in tooling.lines(text) do
			for v in string.gmatch(line, "toolchain:%s*[\"']?([%w._-]+)") do
				table.insert(values, v)
			end
		end
		for _, line in tooling.lines(text) do
			for v in string.gmatch(line, "dtolnay/rust%-toolchain@([%w._-]+)") do
				table.insert(values, v)
			end
		end
		for _, v in values do
			if v ~= channel then
				tooling.eprint(`{f}: toolchain '{v}' does not match pinned {channel}`)
				status = 1
			end
		end
		local floating = false
		for n, line in tooling.lines(text) do
			if string.find(line, "+stable", 1, true) or string.find(line, "+beta", 1, true) or string.find(line, "+nightly", 1, true) then
				tooling.eprint(`{n}:{line}`)
				floating = true
			end
		end
		if floating then
			tooling.eprint(`{f}: floating '+channel' override`)
			status = 1
		end
	end

	local dockerfile = tooling.read(`{root}/Dockerfile`) or ""
	local builder = false
	for _, line in tooling.lines(dockerfile) do
		local from = 1
		while true do
			local at, finish = string.find(line, "rust:[%w._-]+", from)
			if at == nil then
				break
			end
			local before = if at == 1 then "" else string.sub(line, at - 1, at - 1)
			if before == "" or string.match(before, "%s") then
				builder = true
			end
			from = finish + 1
		end
	end
	if not builder then
		tooling.eprint("Dockerfile: no 'rust:<tag>' builder image found")
		status = 1
	end

	if status == 0 then
		print(`toolchain pinned at {channel}`)
	end
	return status
end

tooling.guard(main)
