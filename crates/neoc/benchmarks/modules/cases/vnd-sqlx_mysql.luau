local mysql = require("vnd:sqlx_mysql")
local env = require("std:env")
local url = assert(env.var("NEOC_BENCH_MYSQL_URL"), "provide a disposable loopback MySQL server")
assert(url:match("^mysql://[^/]+@127%.0%.0%.1:%d+/"), "benchmark MySQL server must use loopback")
local db = assert(mysql.open(url), "could not connect to the benchmark MySQL server")
local range = db:prepare([[
    WITH RECURSIVE jobs(id) AS (
        SELECT CAST(? AS SIGNED) UNION ALL SELECT id + 1 FROM jobs WHERE id < ?
    )
    SELECT id, CONCAT('job-', id) AS title, CAST(id * 1.25 AS DOUBLE) AS runtime
    FROM jobs ORDER BY id
]])
local single = db:prepare("SELECT CAST(? AS SIGNED) AS id, CAST(? AS CHAR) AS title")
local _, invalid_url = mysql.open("not-a-url")
assert(invalid_url.kind == "invalid_url")
local missing, no_error = db:query_one("SELECT 1 AS value WHERE FALSE")
assert(missing == nil and no_error == nil)

return {
    { "query-128-rows", function()
        local rows = assert(range:query(65, 192))
        return #rows == 128 and rows[1].id == 65 and rows[64].title == "job-128"
            and rows[128].runtime == 240
    end, true },
    { "query-one-bound-row", function()
        local row = assert(single:query_one(128, "job-128"))
        return row.id == 128 and row.title == "job-128"
    end, true },
}
