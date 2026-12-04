local postgres = require("vnd:sqlx_postgres")
local env = require("std:env")
local url = assert(env.var("NEOC_BENCH_POSTGRES_URL"), "provide a disposable loopback PostgreSQL server")
assert(url:match("^postgres://[^/]+@127%.0%.0%.1:%d+/"), "benchmark PostgreSQL server must use loopback")
local db = assert(postgres.open(url), "could not connect to the benchmark PostgreSQL server")
local range = [[
    SELECT id, 'job-' || id AS title, (id * 1.25)::float8 AS runtime
    FROM generate_series($1::bigint, $2::bigint) AS jobs(id) ORDER BY id
]]
local single = "SELECT $1::bigint AS id, $2::text AS title"
local _, invalid_url = postgres.open("not-a-url")
assert(invalid_url.kind == "invalid_url")
local missing, no_error = db:query_one("SELECT 1 AS value WHERE FALSE")
assert(missing == nil and no_error == nil)

return {
    { "query-128-rows", function()
        local rows = assert(db:query(range, 65, 192))
        return #rows == 128 and rows[1].id == 65 and rows[64].title == "job-128"
            and rows[128].runtime == 240
    end, true },
    { "query-one-bound-row", function()
        local row = assert(db:query_one(single, 128, "job-128"))
        return row.id == 128 and row.title == "job-128"
    end, true },
}
