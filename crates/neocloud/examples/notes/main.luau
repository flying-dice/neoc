--[[
Notes: a Framework7 iPad Notes app (public/index.html) over a notes API on the app's own Postgres schema.

From the product requirements: plain text in folders, saved as it is typed, pinned notes on top, deleted notes kept
30 days. The window uses the private operations; agents get exactly four (list, read, create, append) and can never
edit, pin, move or delete.

Reference first: Postgres builds every response document (json_build_object / json_agg) and the handler hands the
lib:json handle straight back, so no row ever becomes a Lua table.
]]

local http = require("neocloud:http")
local sql = require("neocloud:sql")
local json = require("lib:json")
local unicode = require("lib:unicode")

local LIMIT = { body = 20000, folder = 60, search = 100 }

-- ---- schema, rules and sample data (run once per VM, under a lock so nodes starting together don't race) ----

local SCHEMA = [[
CREATE TABLE IF NOT EXISTS folders (id serial PRIMARY KEY, name text NOT NULL);
CREATE UNIQUE INDEX IF NOT EXISTS folders_name ON folders (lower(name COLLATE pg_c_utf8));
CREATE TABLE IF NOT EXISTS notes (
  id serial PRIMARY KEY, folder_id int NOT NULL, body text NOT NULL DEFAULT '',
  pinned boolean NOT NULL DEFAULT false, edited bigint NOT NULL, deleted bigint
);
CREATE TABLE IF NOT EXISTS meta (k text PRIMARY KEY, v text NOT NULL);

-- the rules live next to the data, so a limit holds whoever changes a note
CREATE OR REPLACE FUNCTION now_ms() RETURNS bigint LANGUAGE sql VOLATILE
  AS $$ SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint $$;
CREATE OR REPLACE FUNCTION is_blank(body text) RETURNS boolean LANGUAGE sql IMMUTABLE
  AS $$ SELECT btrim(body, E' \t\n\r') = '' $$;
CREATE OR REPLACE FUNCTION note_lines(body text) RETURNS text[] LANGUAGE sql IMMUTABLE AS $$
  SELECT coalesce(array_agg(btrim(l) ORDER BY n), '{}')
  FROM regexp_split_to_table(substr(body, 1, 2000), '\r\n|[\n\r  ]') WITH ORDINALITY AS t(l, n)
  WHERE btrim(l) <> '' $$;
CREATE OR REPLACE FUNCTION note_title(body text) RETURNS text LANGUAGE sql IMMUTABLE
  AS $$ SELECT coalesce(nullif(left((note_lines(body))[1], 120), ''), 'New Note') $$;
CREATE OR REPLACE FUNCTION note_preview(body text) RETURNS text LANGUAGE sql IMMUTABLE
  AS $$ SELECT coalesce((note_lines(body))[2], 'No additional text') $$;
-- notes whose folder was deleted come back to the first folder
CREATE OR REPLACE FUNCTION folder_of(fid int) RETURNS int LANGUAGE sql STABLE
  AS $$ SELECT coalesce((SELECT id FROM folders WHERE id = fid), (SELECT min(id) FROM folders)) $$;
CREATE OR REPLACE FUNCTION window_note(n notes) RETURNS json LANGUAGE sql STABLE AS $$
  SELECT json_build_object('id', n.id, 'folder', folder_of(n.folder_id), 'text', n.body, 'pinned', n.pinned,
    'edited', n.edited, 'deleted', n.deleted) $$;
CREATE OR REPLACE FUNCTION agent_note(n notes) RETURNS json LANGUAGE sql STABLE AS $$
  SELECT json_build_object('id', n.id, 'title', note_title(n.body), 'preview', note_preview(n.body),
    'folder', (SELECT name FROM folders WHERE id = folder_of(n.folder_id)), 'pinned', n.pinned,
    'edited', to_char(to_timestamp(n.edited / 1000.0) AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')) $$;
]]

-- The sample notes, at the same offsets from "now" as the requirements' Swift prototype (whose clock is 10:30 UTC on
-- 9 June 2026), re-anchored to 10:30 UTC today so a fresh install looks alive.
local SAMPLE = {
	{ folder = "Notes", pinned = true, edited = "2026-06-09T09:41:00Z", body = "Groceries\nOat milk, eggs, spinach, lemons\n\n- Sourdough from the market\n- Coffee beans (the dark roast)\n- Candles for Sunday" },
	{ folder = "Notes", edited = "2026-06-08T20:05:00Z", body = "Trip to Lisbon\nFlights Thursday 18:40, hotel near Alfama\n\nPack: adapter, walking shoes, the good camera.\nBook the tram 28 early, it gets crowded after ten." },
	{ folder = "Work", pinned = true, edited = "2026-06-09T08:15:00Z", body = "Standup notes\nBlocked on the API review until Wednesday\n\n- Ship the export fix\n- Ask Priya about the rollout window" },
	{ folder = "Recipes", edited = "2026-06-06T18:30:00Z", body = "Sourdough starter\nFeed twice a day at 1:1:1 until it doubles in four hours.\n\nDiscard half before each feed." },
	{ folder = "Work", edited = "2026-05-28T14:00:00Z", body = "Quarterly goals\nFewer meetings, longer focus blocks\n\n1. Finish the migration\n2. Write the onboarding guide\n3. Mentor two people" },
	{ folder = "Notes", edited = "2026-04-02T21:10:00Z", body = "Book list\nThe Overstory, Piranesi, The Dispossessed" },
	{ folder = "Notes", edited = "2025-12-03T19:00:00Z", body = "Gift ideas for Sam\nA field notebook, good pencils, the print from the market" },
	{ folder = "Recipes", edited = "2026-06-09T07:50:00Z", body = "Pancakes\nOne cup flour, one egg, one cup milk, a pinch of salt." },
	{ folder = "Notes", edited = "2026-06-03T12:00:00Z", deleted = "2026-06-04T09:00:00Z", body = "Old shopping list\nBatteries, string, tape" },
	{ folder = "Work", edited = "2026-05-18T16:20:00Z", deleted = "2026-05-20T09:00:00Z", body = "Draft email to the landlord\nHi, the boiler has been making a noise since Monday." },
}

local SEED_ANCHOR = [[(SELECT (extract(epoch FROM date_trunc('day', now() AT TIME ZONE 'UTC')) * 1000)::bigint + 37800000)]]
local SEED_OFFSET = [[(extract(epoch FROM (%s)::timestamptz - '2026-06-09T10:30:00Z'::timestamptz) * 1000)::bigint]]

local ready = false
local function setup()
	if ready then
		return
	end
	sql.batch({
		{ sql = "SELECT pg_advisory_xact_lock(hashtext(current_schema()))" },
		{ sql = SCHEMA },
		{
			sql = "INSERT INTO folders (name) SELECT n FROM unnest(ARRAY['Notes', 'Work', 'Recipes']) WITH ORDINALITY u(n, i) "
				.. "WHERE NOT EXISTS (SELECT 1 FROM meta WHERE k = 'seed-v1') ORDER BY i",
		},
		{
			sql = "INSERT INTO notes (folder_id, body, pinned, edited, deleted) "
				.. "SELECT (SELECT id FROM folders WHERE name = x->>'folder'), x->>'body', coalesce((x->>'pinned')::boolean, false), "
				.. SEED_ANCHOR .. " + " .. string.format(SEED_OFFSET, "x->>'edited'") .. ", "
				.. "CASE WHEN x->>'deleted' IS NULL THEN NULL ELSE " .. SEED_ANCHOR .. " + " .. string.format(SEED_OFFSET, "x->>'deleted'") .. " END "
				.. "FROM jsonb_array_elements($1) x WHERE NOT EXISTS (SELECT 1 FROM meta WHERE k = 'seed-v1')",
			params = { SAMPLE },
		},
		{ sql = "INSERT INTO meta (k, v) VALUES ('seed-v1', '1') ON CONFLICT DO NOTHING" },
	})
	ready = true
end

-- ---- helpers ----

local function fail(status, message)
	return http.response(status, { error = message })
end

local function trim(text)
	return (text:match("^%s*(.-)%s*$"))
end

--- Characters as a person sees them: an accented letter or an emoji is one.
local function length(text)
	return unicode.grapheme_count(text)
end

--- The first row of a query, as a handle (or nil).
local function first(statement, params)
	local rows = sql.query(statement, params)
	return rows and rows:get(1)
end

--- The single JSON column `doc` of a query's first row: a handle, or nil when there is no row.
local function document(statement, params)
	local row = first(statement, params)
	return row and row:get("doc")
end

--- The request body as a handle, or nil with a failure response.
local function body_of(req)
	local ok, body = pcall(req.json, req)
	if not ok or body == nil or type(body) ~= "userdata" then
		return nil, fail(400, "That request wasn't understood.")
	end
	return body
end

local function words(query)
	local out = {}
	for word in string.lower(query):gmatch("%S+") do
		if #out == 10 then
			break
		end
		table.insert(out, "%" .. word:gsub("[\\%%_]", "\\%0") .. "%")
	end
	return out
end

local NOTE_STATE = "SELECT deleted IS NOT NULL AS deleted, is_blank(body) AS blank FROM notes WHERE id = $1"
local NO_NOTE = "There is no such note."
local DELETED = "A deleted note cannot be changed: recover it first."

--- A live note's state, or a failure response.
local function live(id)
	local note = first(NOTE_STATE, { id })
	if note == nil then
		return nil, fail(404, NO_NOTE)
	end
	if note:get("deleted") then
		return nil, fail(409, DELETED)
	end
	return note
end

-- ---- the window (private) ----

local routes = {}

routes["GET /api/board"] = function()
	local results = sql.batch({
		{ sql = "DELETE FROM notes WHERE deleted IS NOT NULL AND deleted < now_ms() - 30 * 86400000::bigint" },
		{ sql = "DELETE FROM notes WHERE deleted IS NULL AND is_blank(body) AND edited < now_ms() - 3600000" },
		{
			rows = true,
			sql = [[SELECT json_build_object(
				'folders', (SELECT coalesce(json_agg(json_build_object('id', id, 'name', name) ORDER BY id), '[]') FROM folders),
				'notes', (SELECT coalesce(json_agg(json_build_object('id', n.id, 'folder', folder_of(n.folder_id),
					'title', note_title(n.body), 'preview', note_preview(n.body), 'pinned', n.pinned,
					'edited', n.edited, 'deleted', n.deleted) ORDER BY n.edited DESC), '[]')
					FROM (SELECT * FROM notes WHERE NOT is_blank(body) ORDER BY edited DESC LIMIT 2000) n)
			) AS doc]],
		},
	})
	return results:get(3):get("rows"):get(1):get("doc")
end

routes["GET /api/search"] = function(req)
	local terms = words(req:param("q") or "")
	if #terms == 0 then
		local empty = json.object()
		empty:set("ids", json.array())
		return empty
	end
	local clauses = {}
	for i = 1, #terms do
		table.insert(clauses, string.format("lower(body COLLATE pg_c_utf8) LIKE lower($%d COLLATE pg_c_utf8) ESCAPE '\\'", i))
	end
	return document(
		"SELECT json_build_object('ids', coalesce(json_agg(id ORDER BY edited DESC), '[]')) AS doc FROM "
			.. "(SELECT id, edited FROM notes WHERE deleted IS NULL AND " .. table.concat(clauses, " AND ")
			.. " ORDER BY edited DESC LIMIT 2000) t",
		terms
	)
end

routes["GET /api/notes/:id"] = function(_, id)
	return document("SELECT window_note(notes) AS doc FROM notes WHERE id = $1", { id }) or fail(404, NO_NOTE)
end

routes["POST /api/notes"] = function(req)
	local body, problem = body_of(req)
	if not body then
		return problem
	end
	local folder = body:get("folder")
	local note = document(
		"INSERT INTO notes (folder_id, body, edited) VALUES (coalesce((SELECT id FROM folders WHERE id = $1), "
			.. "(SELECT min(id) FROM folders)), '', now_ms()) RETURNING window_note(notes) AS doc",
		{ type(folder) == "number" and folder or -1 }
	)
	return http.response(201, note)
end

routes["PUT /api/notes/:id"] = function(req, id)
	local body, problem = body_of(req)
	if not body then
		return problem
	end
	local text = body:get("text")
	if type(text) ~= "string" then
		return fail(400, "A note needs its text.")
	end
	local _, gone = live(id)
	if gone then
		return gone
	end
	if length(text) > LIMIT.body then
		return fail(400, "A note holds 20,000 characters at most.")
	end
	-- the edited time moves only when the text changed
	return document(
		"UPDATE notes SET body = $2, edited = CASE WHEN body = $2 THEN edited ELSE now_ms() END WHERE id = $1 "
			.. "RETURNING window_note(notes) AS doc",
		{ id, text }
	)
end

routes["POST /api/notes/:id/pin"] = function(req, id)
	local body, problem = body_of(req)
	if not body then
		return problem
	end
	local _, gone = live(id)
	if gone then
		return gone
	end
	return document("UPDATE notes SET pinned = $2 WHERE id = $1 RETURNING window_note(notes) AS doc", { id, body:get("pinned") == true })
end

routes["POST /api/notes/:id/move"] = function(req, id)
	local body, problem = body_of(req)
	if not body then
		return problem
	end
	local _, gone = live(id)
	if gone then
		return gone
	end
	local folder = body:get("folder")
	if type(folder) ~= "number" or not first("SELECT 1 AS ok FROM folders WHERE id = $1", { folder }) then
		return fail(404, "There is no such folder.")
	end
	-- the edited time is kept
	return document("UPDATE notes SET folder_id = $2 WHERE id = $1 RETURNING window_note(notes) AS doc", { id, folder })
end

routes["POST /api/notes/:id/trash"] = function(_, id)
	local note = first(NOTE_STATE, { id })
	if note == nil then
		return fail(404, NO_NOTE)
	end
	if note:get("deleted") then
		return document("SELECT window_note(notes) AS doc FROM notes WHERE id = $1", { id })
	end
	if note:get("blank") then
		-- a blank note is removed for good
		sql.exec("DELETE FROM notes WHERE id = $1", { id })
		return http.response(200, "null", { ["content-type"] = "application/json" })
	end
	return document("UPDATE notes SET deleted = now_ms(), pinned = false WHERE id = $1 RETURNING window_note(notes) AS doc", { id })
end

routes["POST /api/notes/:id/recover"] = function(_, id)
	-- into its folder, or the first when that folder is gone
	return document(
		"UPDATE notes SET deleted = NULL, folder_id = folder_of(folder_id) WHERE id = $1 RETURNING window_note(notes) AS doc",
		{ id }
	) or fail(404, NO_NOTE)
end

routes["DELETE /api/notes/:id"] = function(_, id)
	local note = first(NOTE_STATE, { id })
	if note == nil then
		return http.response(204)
	end
	if not note:get("deleted") and not note:get("blank") then
		return fail(409, "Only a deleted note can be deleted forever.")
	end
	sql.exec("DELETE FROM notes WHERE id = $1", { id })
	return http.response(204)
end

routes["POST /api/folders"] = function(req)
	local body, problem = body_of(req)
	if not body then
		return problem
	end
	local raw = body:get("name")
	local name = trim(type(raw) == "string" and raw or "")
	if name == "" then
		return fail(400, "A folder needs a name.")
	end
	if length(name) > LIMIT.folder then
		return fail(400, "Use " .. LIMIT.folder .. " characters or fewer.")
	end
	local lower = string.lower(name)
	if lower == "all notes" or lower == "recently deleted" then
		return fail(400, "“" .. name .. "” is already a place in Notes. Choose another name.")
	end
	if first("SELECT 1 AS taken FROM folders WHERE lower(name COLLATE pg_c_utf8) = lower($1 COLLATE pg_c_utf8)", { name }) then
		return fail(400, "There is already a folder called “" .. name .. "”.")
	end
	return http.response(201, document("INSERT INTO folders (name) VALUES ($1) RETURNING json_build_object('id', id, 'name', name) AS doc", { name }))
end

routes["DELETE /api/folders/:id"] = function(_, id)
	if first("SELECT 1 AS first FROM folders WHERE id = $1 AND id = (SELECT min(id) FROM folders)", { id }) then
		return fail(409, "The first folder can't be deleted.")
	end
	-- its notes with text go to Recently Deleted; its blank notes go for good
	sql.batch({
		{ sql = "UPDATE notes SET deleted = now_ms(), pinned = false WHERE folder_id = $1 AND deleted IS NULL AND NOT is_blank(body)", params = { id } },
		{ sql = "DELETE FROM notes WHERE folder_id = $1 AND deleted IS NULL", params = { id } },
		{ sql = "DELETE FROM folders WHERE id = $1", params = { id } },
	})
	return http.response(204)
end

-- ---- agents: list, read, create, append. Nothing else. ----

local function folder_named(name)
	return first("SELECT id FROM folders WHERE lower(name COLLATE pg_c_utf8) = lower($1 COLLATE pg_c_utf8)", { trim(name) })
end

routes["GET /api/agent/notes"] = function(req)
	local clauses = { "deleted IS NULL", "NOT is_blank(body)" }
	local params = {}
	local folder = req:param("folder")
	if folder ~= nil then
		local found = folder_named(folder)
		if not found then
			return fail(400, "There is no folder called “" .. folder .. "”.")
		end
		table.insert(params, found:get("id"))
		table.insert(clauses, "folder_id = $" .. #params)
	end
	local search = req:param("search")
	if search ~= nil and length(trim(search)) > LIMIT.search then
		return fail(400, "Search for " .. LIMIT.search .. " characters or fewer.")
	end
	for _, term in words(search or "") do
		table.insert(params, term)
		table.insert(clauses, "lower(body COLLATE pg_c_utf8) LIKE lower($" .. #params .. " COLLATE pg_c_utf8) ESCAPE '\\'")
	end
	return document(
		"SELECT json_build_object('notes', coalesce(json_agg(agent_note(n) ORDER BY n.edited DESC), '[]')) AS doc FROM "
			.. "(SELECT * FROM notes WHERE " .. table.concat(clauses, " AND ") .. " ORDER BY edited DESC LIMIT 200) n",
		params
	)
end

routes["GET /api/agent/notes/:id"] = function(_, id)
	-- a deleted note reads as missing
	return document(
		"SELECT (agent_note(notes)::jsonb || jsonb_build_object('text', body)) AS doc FROM notes WHERE id = $1 AND deleted IS NULL",
		{ id }
	) or fail(404, NO_NOTE)
end

routes["POST /api/agent/notes"] = function(req)
	local body, problem = body_of(req)
	if not body then
		return problem
	end
	local text, folder = body:get("text"), body:get("folder")
	if type(text) ~= "string" or trim(text) == "" then
		return fail(400, "A note needs some text.")
	end
	if length(text) > LIMIT.body then
		return fail(400, "A note holds 20,000 characters at most.")
	end
	local target = -1 -- the first folder
	if type(folder) == "string" then
		local found = folder_named(folder)
		if not found then
			return fail(400, "There is no folder called “" .. folder .. "”.")
		end
		target = found:get("id")
	end
	return http.response(201, document(
		"INSERT INTO notes (folder_id, body, edited) VALUES (coalesce((SELECT id FROM folders WHERE id = $1), (SELECT min(id) FROM folders)), $2, now_ms()) "
			.. "RETURNING json_build_object('id', id, 'folder', (SELECT name FROM folders WHERE id = folder_id)) AS doc",
		{ target, text }
	))
end

routes["POST /api/agent/notes/:id/append"] = function(req, id)
	local body, problem = body_of(req)
	if not body then
		return problem
	end
	local text = body:get("text")
	if type(text) ~= "string" or trim(text) == "" then
		return fail(400, "There is nothing to add.")
	end
	local _, gone = live(id)
	if gone then
		return gone
	end
	-- adds a line to the end, never replaces text; the limit is checked on the joined text
	local joined = "body || CASE WHEN body = '' OR right(body, 1) = E'\\n' THEN '' ELSE E'\\n' END || $2"
	return document(
		"UPDATE notes SET body = " .. joined .. ", edited = now_ms() WHERE id = $1 AND length(" .. joined .. ") <= "
			.. LIMIT.body .. " RETURNING json_build_object('id', id, 'title', note_title(body)) AS doc",
		{ id, text }
	) or fail(400, "A note holds 20,000 characters at most.")
end

-- ---- routing ----

local compiled = {}
for key, handler in routes do
	local method, path = key:match("^(%S+) (.+)$")
	local pattern = "^" .. path:gsub("%-", "%%-"):gsub(":id", "(%%d+)") .. "$"
	table.insert(compiled, { method = method, pattern = pattern, handler = handler })
end

http.on_request(function(req)
	if string.sub(req.path, 1, 5) ~= "/api/" then
		return fail(404, "Not found.")
	end
	for _, route in compiled do
		if route.method == req.method then
			local id = req.path:match(route.pattern)
			if id then
				setup()
				return route.handler(req, tonumber(id))
			end
		end
	end
	for _, route in compiled do
		if req.path:match(route.pattern) then
			return fail(405, "That method isn't allowed here.")
		end
	end
	return fail(404, "Not found.")
end)
