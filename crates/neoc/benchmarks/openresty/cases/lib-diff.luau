local diff = require("@neoc/diff")
local prefix = string.rep("common prefix\n", 512)
local suffix = string.rep("common suffix\n", 512)
local before = prefix .. "OLD\n" .. suffix
local after = prefix .. "new\n" .. suffix
return {
    { "diff-ascii-character-edits", function()
        local changes = diff.chars(before, after)
        local applied = assert(diff.apply_changes(before, changes))
        local deleted, inserted = {}, {}
        for _, change in changes do
            if change.op == "delete" then table.insert(deleted, change.value) end
            if change.op == "insert" then table.insert(inserted, change.value) end
        end
        return table.concat(deleted) == "OLD" and table.concat(inserted) == "new" and applied == after
    end, true },
}
