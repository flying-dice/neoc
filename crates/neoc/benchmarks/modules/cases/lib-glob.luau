local glob = require("@neoc/glob")
local rules = assert(glob.GlobSet.new {
    "*.luau",
    "*.lua",
    "src/**",
    "**/init.luau",
    "src/neocloud/**",
    "src/neocloud/tenants/*",
    "src/neocloud/tenants/production/modules/*",
    "src/neocloud/tenants/production/modules/init.luau",
    "**/.cache/**",
    "**/.cache/*.luau",
    "**/.cache/*.lua",
    "src/neocloud/tenants/production/**",
    "**/*.luau",
    "packages/**",
    "**/modules/init.luau",
    "**/module/init.luau",
    "**/staging/**",
    "docs/**",
    "*.toml",
    "*.json",
    "**/tenants/**",
    "**/init.lua",
    "*.luau",
    "src/neocloud/tenants/production/modules/tests/**",
})
local source = "src/neocloud/tenants/production/modules/init.luau"
local hidden = "src\\neocloud\\tenants\\production\\.cache\\init.luau"
local visible_indices = { 1, 3, 4, 5, 6, 7, 8, 12, 13, 15, 21, 23 }
local hidden_indices = { 9, 10 }
local function same_indices(actual, expected)
    if #actual ~= #expected then return false end
    for i, index in ipairs(expected) do
        if actual[i] ~= index then return false end
    end
    return true
end

local _, invalid = glob.GlobSet.new { "*", "src/[" }
assert(invalid.kind == "invalid_pattern" and invalid.pattern == "src/[")
local _, long = glob.GlobSet.new { string.rep("x", 4097) }
assert(long.kind == "invalid_pattern" and #long.pattern == 128)
assert(rules:is_match(hidden) and not rules:is_match("src/.private/init.luau"))
assert(#rules:matches("README.md") == 0)

return {
    { "visible-overlaps", function() return same_indices(rules:matches(source), visible_indices) end, true },
    { "hidden-backslashes", function() return same_indices(rules:matches(hidden), hidden_indices) end, true },
}
