local sqlite = require("vnd:rusqlite")
local db = assert(sqlite.open(":memory:"))
assert(db:execute("CREATE TABLE jobs (id INTEGER PRIMARY KEY, title TEXT, runtime REAL)"))
assert(db:execute([[
    WITH RECURSIVE ids(id) AS (SELECT 1 UNION ALL SELECT id + 1 FROM ids WHERE id < 256)
    INSERT INTO jobs SELECT id, 'job-' || id, id * 1.25 FROM ids
]]) == 256)
local range = db:prepare("SELECT id, title, runtime FROM jobs WHERE id BETWEEN ? AND ? ORDER BY id")
local lookup = db:prepare("SELECT title FROM jobs WHERE id = ?")
local missing, no_error = lookup:query_one(1000)
assert(missing == nil and no_error == nil)
local _, count = lookup:query_one()
assert(count.kind == "parameter_count")

return {
    { "query-128-rows", function()
        local rows = assert(range:query(65, 192))
        return #rows == 128 and rows[1].id == 65 and rows[64].title == "job-128"
            and rows[128].runtime == 240
    end, true },
    { "query-one-indexed-row", function() return assert(lookup:query_one(128)).title end, "job-128" },
}
