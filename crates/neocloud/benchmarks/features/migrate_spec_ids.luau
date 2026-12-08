--!nonstrict
-- Rename the spec tests' pytest node ids to the Luau spec runner's ids, mechanically, through spec/pytest-ids.json
-- (the map NEOC-747 wrote: 675 old ids to new ones, one to one).
--
--   scripts/lute.sh run crates/neocloud/benchmarks/features/migrate_spec_ids.luau text FILE...
--       rename every quoted id in each file (features.json)
--   scripts/lute.sh run crates/neocloud/benchmarks/features/migrate_spec_ids.luau references [DIR]
--       for each lane snapshot DIR/<lane>.json that names pytest ids: rename them in place and re-seal the lane's
--       receipt DIR/<lane>.source.json (its `snapshot_sha256`), recording the migration in the receipt's `id_migration`
--   scripts/lute.sh run crates/neocloud/benchmarks/features/migrate_spec_ids.luau verify [DIR]
--       prove every migrated snapshot: undo the map on the current bytes and the receipt's `from_snapshot_sha256` must come
--       back, and the receipt's `snapshot_sha256` must be the current bytes' digest
--
-- Only the quoted ids are replaced, byte for byte; everything else in a file is untouched. The raw trials
-- (`<lane>.raw.json.gz`) are the GitHub artifact as accepted and are not changed: their digest stays `raw_sha256`.

local pylib = require("../../../neoc/benchmarks/lib/pylib")

local HERE = pylib.dirname(pylib.resolve((debug.info(1, "s"))))
local REPO = pylib.parent(HERE, 4)
local MAP_PATH = REPO .. "/spec/pytest-ids.json"

local migrate = {}

local function load_map()
	local forward = pylib.readJson(MAP_PATH)
	local reverse = {}
	for old, new in forward do
		if reverse[new] ~= nil then
			error(`two pytest ids map to {new}`, 0)
		end
		reverse[new] = old
	end
	return forward, reverse
end

--- Replace each quoted `"<id>"` whose id is a key of `map` with `"<map[id]>"` (JSON-escaped); returns text and count.
function migrate.rename(text: string, map: { [string]: string }, is_id: (string) -> boolean)
	local count = 0
	local out = {}
	local position, length = 1, #text
	while position <= length do
		local open = string.find(text, '"', position, true)
		if not open then
			break
		end
		-- the literal's raw body: up to the next quote that no backslash escapes
		local close = open + 1
		while close <= length do
			local c = string.sub(text, close, close)
			if c == "\\" then
				close += 2
			elseif c == '"' then
				break
			else
				close += 1
			end
		end
		local body = string.sub(text, open + 1, close - 1)
		table.insert(out, string.sub(text, position, open - 1))
		local replacement = nil
		if string.find(body, "::", 1, true) then
			local id = if string.find(body, "\\", 1, true) then pylib.loads('"' .. body .. '"') else body
			if is_id(id) and map[id] ~= nil then
				count += 1
				replacement = pylib.dumps(map[id])
			end
		end
		table.insert(out, replacement or string.sub(text, open, close))
		position = close + 1
	end
	table.insert(out, string.sub(text, position))
	return table.concat(out), count
end

local function old_id(id: string): boolean
	return string.find(id, ".py::", 1, true) ~= nil
end

local function new_id(id: string): boolean
	return string.find(id, "::", 1, true) ~= nil and string.find(id, ".py::", 1, true) == nil
end

local function receipt_path(snapshot: string): string
	return (string.gsub(snapshot, "%.json$", ".source.json"))
end

function migrate.references(directory: string)
	local forward = load_map()
	local map_digest = pylib.sha256File(MAP_PATH)
	local migrated = {}
	for _, file in pylib.glob(directory, "*.json") do
		if not pylib.endsWith(file, ".source.json") then
			local path = directory .. "/" .. file
			local receipt = receipt_path(path)
			if pylib.isFile(receipt) then
				local text = pylib.read(path)
				local renamed, count = migrate.rename(text, forward, old_id)
				if count > 0 then
					local source = pylib.readJson(receipt)
					local before = pylib.sha256(text)
					if source.snapshot_sha256 ~= before then
						error(`{file} does not match its receipt: refusing to migrate it`, 0)
					end
					pylib.write(path, renamed)
					source.id_migration = pylib.ordered({
						id_map = "spec/pytest-ids.json",
						id_map_sha256 = map_digest,
						from_snapshot_sha256 = before,
						renamed_ids = count,
					}, { "id_map", "id_map_sha256", "from_snapshot_sha256", "renamed_ids" })
					source.snapshot_sha256 = pylib.sha256(renamed)
					local mt = getmetatable(source)
					if mt and mt.__order then
						local seen = false
						for _, k in mt.__order do
							seen = seen or k == "id_migration"
						end
						if not seen then
							table.insert(mt.__order, "id_migration")
						end
					end
					pylib.write(receipt, pylib.dumps(source, { indent = 2 }) .. "\n")
					table.insert(migrated, `{file}: {count} ids`)
				end
			end
		end
	end
	return migrated
end

function migrate.verify(directory: string)
	local _, reverse = load_map()
	local checked = {}
	for _, file in pylib.glob(directory, "*.source.json") do
		local source = pylib.readJson(directory .. "/" .. file)
		local migration = pylib.get(source, "id_migration")
		if migration ~= nil then
			local lane = string.sub(file, 1, -#".source.json" - 1)
			local text = pylib.read(`{directory}/{lane}.json`)
			if pylib.sha256(text) ~= source.snapshot_sha256 then
				error(`{lane}.json does not match its receipt`, 0)
			end
			local undone = migrate.rename(text, reverse, new_id)
			if pylib.sha256(undone) ~= migration.from_snapshot_sha256 then
				error(`{lane}.json is not the recorded rename of the accepted snapshot`, 0)
			end
			if migration.id_map_sha256 ~= pylib.sha256File(MAP_PATH) then
				error(`{lane}: spec/pytest-ids.json changed since the migration`, 0)
			end
			table.insert(checked, lane)
		end
	end
	return checked
end

local function main(argv: { string }): number
	local command = argv[1]
	if command == "text" then
		local forward = load_map()
		for i = 2, #argv do
			local text = pylib.read(argv[i])
			local renamed, count = migrate.rename(text, forward, old_id)
			pylib.write(argv[i], renamed)
			print(`{argv[i]}: {count} ids`)
		end
	elseif command == "references" then
		for _, line in migrate.references(argv[2] or HERE .. "/references") do
			print(line)
		end
	elseif command == "verify" then
		local lanes = migrate.verify(argv[2] or HERE .. "/references")
		print(`verified {#lanes} migrated lanes: {table.concat(lanes, ", ")}`)
	else
		error({ usage = "expected one of: text FILE..., references [DIR], verify [DIR]" })
	end
	return 0
end

if pylib.isMain("migrate_spec_ids.luau") then
	pylib.exit(main)
end

return migrate
