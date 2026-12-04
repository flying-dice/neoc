local mysql = require("resty.mysql")
local url = assert(os.getenv("NEOC_BENCH_MYSQL_URL"))
local user, password, host, port, database = url:match("^mysql://([^:]+):([^@]+)@([%d.]+):(%d+)/([^/]+)$")
assert(database, "invalid benchmark MySQL address")
local db = assert(mysql:new())
db:set_timeout(5000)
assert(db:connect({ host = host, port = tonumber(port), database = database, user = user, password = password }))
local range = [[
    WITH RECURSIVE jobs(id) AS (
        SELECT CAST(65 AS SIGNED) UNION ALL SELECT id + 1 FROM jobs WHERE id < 192
    )
    SELECT id, CONCAT('job-', id) AS title, CAST(id * 1.25 AS DOUBLE) AS runtime
    FROM jobs ORDER BY id
]]
local single = "SELECT CAST(128 AS SIGNED) AS id, CAST('job-128' AS CHAR) AS title"
return {
    { "query-128-rows", function()
        local rows = assert(db:query(range))
        return #rows == 128 and tonumber(rows[1].id) == 65 and rows[64].title == "job-128"
            and tonumber(rows[128].runtime) == 240
    end, true },
    { "query-one-row", function()
        local rows = assert(db:query(single))
        return #rows == 1 and tonumber(rows[1].id) == 128 and rows[1].title == "job-128"
    end, true },
}
