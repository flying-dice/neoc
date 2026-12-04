local pgmoon = require("pgmoon")
local url = assert(os.getenv("NEOC_BENCH_POSTGRES_URL"))
local user, password, host, port, database = url:match("^postgres://([^:]+):([^@]+)@([%d.]+):(%d+)/([^/]+)$")
assert(database, "invalid benchmark PostgreSQL address")
local db = pgmoon.new({ host = host, port = port, database = database, user = user, password = password,
    socket_type = "nginx" })
db:settimeout(5000)
assert(db:connect())
local range = [[
    SELECT id, 'job-' || id AS title, (id * 1.25)::float8 AS runtime
    FROM generate_series($1::bigint, $2::bigint) AS jobs(id) ORDER BY id
]]
local single = "SELECT $1::bigint AS id, $2::text AS title"
return {
    { "query-128-rows", function()
        local rows = assert(db:query(range, 65, 192))
        return #rows == 128 and tonumber(rows[1].id) == 65 and rows[64].title == "job-128"
            and rows[128].runtime == 240
    end, true },
    { "query-one-bound-row", function()
        local rows = assert(db:query(single, 128, "job-128"))
        return #rows == 1 and tonumber(rows[1].id) == 128 and rows[1].title == "job-128"
    end, true },
}
