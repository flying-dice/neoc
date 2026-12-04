local sqlite = require("lsqlite3")
local db = assert(sqlite.open_memory())
assert(db:exec("CREATE TABLE jobs (id INTEGER PRIMARY KEY, title TEXT, runtime REAL)") == sqlite.OK)
assert(db:exec([[
    WITH RECURSIVE ids(id) AS (SELECT 1 UNION ALL SELECT id + 1 FROM ids WHERE id < 256)
    INSERT INTO jobs SELECT id, 'job-' || id, id * 1.25 FROM ids
]]) == sqlite.OK)
local range = assert(db:prepare("SELECT id, title, runtime FROM jobs WHERE id BETWEEN ? AND ? ORDER BY id"))
local lookup = assert(db:prepare("SELECT title FROM jobs WHERE id = ?"))
return {
    { "query-128-rows", function()
        assert(range:reset() == sqlite.OK)
        assert(range:bind_values(65, 192) == sqlite.OK)
        local rows = {}
        for row in range:nrows() do rows[#rows + 1] = row end
        return #rows == 128 and rows[1].id == 65 and rows[64].title == "job-128"
            and rows[128].runtime == 240
    end, true },
    { "query-one-indexed-row", function()
        assert(lookup:reset() == sqlite.OK)
        assert(lookup:bind_values(128) == sqlite.OK)
        assert(lookup:step() == sqlite.ROW)
        return lookup:get_named_values().title
    end, "job-128" },
}
