local mysql = require("vnd:sqlx_mysql")
local env = require("std:env")
local url = assert(env.var("NEOC_BENCH_MYSQL_URL"))
local db = assert(mysql.open(url))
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
        return #rows == 128 and rows[1].id == 65 and rows[64].title == "job-128"
            and rows[128].runtime == 240
    end, true },
    { "query-one-row", function()
        local row = assert(db:query_one(single))
        return row.id == 128 and row.title == "job-128"
    end, true },
}
