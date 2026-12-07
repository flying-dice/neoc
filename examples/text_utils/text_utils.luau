--!strict
-- `require("text_utils")`. A library of several files is a folder instead: `text_utils/init.luau` is the module and
-- `require("text_utils.helpers")` is `text_utils/helpers.luau`.
--
-- Pure Luau plus one neoc module, `@neoc/unicode`: whoever uses this library must allow it (`"allow"` in neoc.json,
-- `"apis"` in neocloud.json).
local unicode = require("@neoc/unicode")

local M = {}

-- "Héllo, Wörld!" -> "hello-world": accents are decomposed and dropped (so are letters outside ASCII), anything else
-- that is not a letter or digit becomes a single dash.
function M.slugify(text: string): string
    local plain = unicode.normalize(unicode.fold(text), "nfkd")
    local ascii = string.gsub(plain, "[\128-\255]", "")
    local slug = string.gsub(string.gsub(ascii, "[^%w]+", "-"), "^%-*(.-)%-*$", "%1")
    return slug
end

-- Cut to `max` user-perceived characters (graphemes, not bytes), adding an ellipsis when something was cut.
function M.truncate(text: string, max: number): string
    if unicode.grapheme_count(text) <= max then
        return text
    end
    local parts = unicode.graphemes(text)
    local kept = {}
    for i = 1, math.max(max - 1, 0) do
        kept[i] = parts[i]
    end
    return table.concat(kept) .. "…"
end

function M.word_count(text: string): number
    local count = 0
    for _ in string.gmatch(text, "%S+") do
        count += 1
    end
    return count
end

return M
