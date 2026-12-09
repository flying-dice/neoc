-- Prints every public member of each `@lute/*` module, one `<module>.<member>...:<type>` line each (tables to three
-- levels), sorted. scripts/lute-paired.luau runs it on Lute v1.0.0 and on neoc and compares the two lists. It runs
-- unchanged on both: `neoc run --allow <the @lute modules> scripts/lute-surface.probe.luau`.

-- One entry per file of Lute's `definitions` folder (`net/client.luau` is `@lute/net/client`).
local MODULES = {
	"crypto",
	"fs",
	"io",
	"luau",
	"net",
	"net/client",
	"net/server",
	"process",
	"system",
	"task",
	"time",
	"vm",
}

local lines: { string } = {}

local function walk(prefix: string, members: { [any]: any }, depth: number)
	local names: { string } = {}
	for name in members do
		if typeof(name) == "string" then
			table.insert(names, name)
		end
	end
	table.sort(names)
	for _, name in names do
		local value = members[name]
		table.insert(lines, `{prefix}.{name}:{typeof(value)}`)
		-- `process.env` is the environment, not API: its names are the machine's own and are never listed
		if typeof(value) == "table" and depth < 3 and `{prefix}.{name}` ~= "process.env" then
			walk(`{prefix}.{name}`, value, depth + 1)
		end
	end
end

for _, name in MODULES do
	local ok, library = pcall(require, `@lute/{name}`)
	if ok then
		walk(name, library, 1)
	else
		table.insert(lines, `{name}:unavailable`)
	end
end
for _, line in lines do
	print(line)
end
