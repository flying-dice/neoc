local diff = require("@neoc/diff")

local prefix = string.rep("common prefix\n", 512)
local suffix = string.rep("common suffix\n", 512)
local before = prefix .. "old value\n" .. suffix
local after = prefix .. "new value\n" .. suffix
local changes = {
    { op = "equal", value = prefix },
    { op = "delete", value = "old value\n" },
    { op = "insert", value = "new value\n" },
    { op = "equal", value = suffix },
}
local patch = "--- a\n+++ b\n@@ -1,2 +1,2 @@\n common\n-old\n+new\n"

local _, mismatch = diff.apply_changes("wrong", changes)
assert(mismatch.kind == "does_not_reconstruct" and mismatch.expected == #"wrong" and mismatch.got == #before)
local _, invalid = diff.parse_unified("no headers")
assert(invalid.kind == "not_unified")

return {
    { "apply-change-list", function() return assert(diff.apply_changes(before, changes)) end, after },
    { "apply-unified-patch", function() return assert(diff.apply("common\nold\n", patch)) end, "common\nnew\n" },
}
