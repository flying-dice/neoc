local count = 256
local source = "(?P<key>[a-z]+)=(?P<value>[0-9]+)"
local text = string.rep("metric=124\n", count)
return {
    { "one-shot-match", function() return ngx.re.find("metric=124", source, "j") ~= nil end, true },
    { "compiled-dense-captures", function()
        local each = assert(ngx.re.gmatch(text, source, "jo"))
        local matches = {}
        for match in each do matches[#matches + 1] = match end
        local last = matches[#matches]
        return #matches == count and last.key == "metric" and last.value == "124" and last[1] == "metric"
    end, true },
}
