local regex = require("@neoc/regex")

local count = 256
local source = "(?P<key>[a-z]+)=(?P<value>[0-9]+)"
local text = string.rep("metric=124\n", count)
local pattern = assert(regex.Pattern.new(source))
local _, syntax = regex.Pattern.new("(abc")
assert(syntax.kind == "syntax")
local _, large = regex.Pattern.new("(?:(?:a{100}){100}){100}")
assert(large.kind == "too_big")
assert(pattern:find("no match") == nil)

local function captures()
    local matches = pattern:find_all(text)
    local last = matches[#matches]
    return #matches == count and last.start == #text - 10 and last.finish == #text - 1
        and last.named.key == "metric" and last.named.value == "124" and last.groups[1].text == "metric"
end

return {
    { "compiled-dense-captures", captures, true },
    { "one-shot-match", function() return regex.is_match(source, "metric=124") end, true },
}
