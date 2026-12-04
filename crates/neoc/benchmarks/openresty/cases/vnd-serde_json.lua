local json = require("cjson.safe")
local body = {}
for i = 1, 128 do
    body[i] = string.format('{"id":%d,"name":"job-%d","tags":["build","release"]}', i, i)
end
local text = "[" .. table.concat(body, ",") .. "]"
return {
    { "decode-128-jobs", function()
        local result = assert(json.decode(text))
        return #result == 128 and result[1].id == 1 and result[128].name == "job-128"
            and result[64].tags[2] == "release"
    end, true },
}
