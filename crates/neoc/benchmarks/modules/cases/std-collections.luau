local collections = require("@neoc/collections")
local records = {}
for i = 1, 32 do
    records[i] = { name = "user-" .. i, score = i * 3, tags = { "member", "active" }, verified = true }
end

local snapshots = collections.Map.new()
snapshots:set("users", { revision = 7, records = records })
local copy = snapshots:get("users")
assert(copy.revision == 7 and #copy.records == 32 and copy.records[32].tags[2] == "active")
copy.records[1].score = -1
assert(snapshots:get("users").records[1].score == 3)
local ok, err = pcall(snapshots.set, snapshots, "users", { data = buffer.create(1) })
assert(not ok and tostring(err):find("@neoc/collections.Map:set: argument #2 'value'", 1, true))
assert(snapshots:get("users").revision == 7 and snapshots:get("missing") == nil)

local counts = collections.Map.new()
counts:set("active", 0)
counts:set("removed", true)
counts:set("removed", nil)
assert(counts:get("removed") == nil and not counts:has("removed") and counts:size() == 1)
local count = 0

return {
    { "get-nested-map-value", function()
        return snapshots:get("users").records[32].score
    end, 96 },
    { "replace-scalar-map-value", function()
        count = 1 - count
        counts:set("active", count)
        return counts:get("active") == count
    end, true },
}
