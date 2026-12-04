local json = require("vnd:serde_json")
local entries = table.create(128)
local body = table.create(128)
for i = 1, 128 do
    entries[i] = { id = i, name = `job-{i}`, tags = { "build", "release" } }
    body[i] = string.format('{"id":%d,"name":"job-%d","tags":["build","release"]}', i, i)
end
local text = "[" .. table.concat(body, ",") .. "]"
local _, syntax = json.from_str('{"ok": 1,\n bad}')
assert(syntax.kind == "syntax" and syntax.line == 2 and syntax.column == 2)
local null, none = json.from_str("null")
assert(null == nil and none == nil)

return {
    { "decode-128-jobs", function()
        local result = assert(json.from_str(text))
        return result:len() == 128 and result:get(1):get("id") == 1
            and result:get(128):get("name") == "job-128" and result:get(64):get("tags"):get(2) == "release"
    end, true },
    { "encode-128-jobs", function() return assert(json.to_string(entries)) end, text },
}
