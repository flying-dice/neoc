local module = assert(loadfile("/usr/local/share/lua/5.1/diff_match_patch.lua"))
setfenv(module, setmetatable({ bit32 = require("bit") }, { __index = _G }))
local diff = module()
local prefix = string.rep("common prefix\n", 512)
local suffix = string.rep("common suffix\n", 512)
local before = prefix .. "OLD\n" .. suffix
local after = prefix .. "new\n" .. suffix
return {
    { "diff-ascii-character-edits", function()
        local changes = diff.diff_main(before, after)
        local deleted, inserted = {}, {}
        for _, change in ipairs(changes) do
            if change[1] == diff.DIFF_DELETE then table.insert(deleted, change[2]) end
            if change[1] == diff.DIFF_INSERT then table.insert(inserted, change[2]) end
        end
        return table.concat(deleted) == "OLD" and table.concat(inserted) == "new"
            and diff.diff_text1(changes) == before and diff.diff_text2(changes) == after
    end, true },
}
