local jsonschema = require("vnd:jsonschema")
local schema = assert(jsonschema.compile([[{
    "type":"object", "required":["jobs"], "additionalProperties":false,
    "properties":{"jobs":{"type":"array","items":{"type":"object",
      "required":["id","name","tags"], "additionalProperties":false,
      "properties":{"id":{"type":"integer","minimum":1},
        "name":{"type":"string","pattern":"^[a-z]+-[0-9]+$"},
        "tags":{"type":"array","uniqueItems":true,"items":{"type":"string"}}}}}}
}]]))
local valid = { jobs = {} }
for i = 1, 64 do
    valid.jobs[i] = { id = i, name = `job-{i}`, tags = { "build", "release" } }
end
local invalid = { jobs = table.clone(valid.jobs) }
invalid.jobs[64] = { id = 0, name = "bad name", tags = { "build", "build" } }
local _, syntax = jsonschema.compile("{ bad }")
assert(syntax.kind == "syntax" and not schema:is_valid(invalid))

return {
    { "validate-64-jobs", function() return schema:is_valid(valid) end, true },
    { "collect-violations", function()
        local result, err = schema:validate(invalid)
        return result == nil and err.kind == "invalid" and #err.violations or 0
    end, 3 },
}
