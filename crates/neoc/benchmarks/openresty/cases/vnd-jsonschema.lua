local json = require("cjson.safe")
local jsonschema = require("jsonschema")
local document = assert(json.decode([[{
    "type":"object", "required":["jobs"], "additionalProperties":false,
    "properties":{"jobs":{"type":"array","items":{"type":"object",
      "required":["id","name","tags"], "additionalProperties":false,
      "properties":{"id":{"type":"integer","minimum":1},
        "name":{"type":"string","pattern":"^[a-z]+-[0-9]+$"},
        "tags":{"type":"array","uniqueItems":true,"items":{"type":"string"}}}}}}
}]]))
local validate = assert(jsonschema.generate_validator(document))
local input = { jobs = {} }
for i = 1, 64 do input.jobs[i] = { id = i, name = "job-" .. i, tags = { "build", "release" } } end
return {
    { "validate-64-jobs", function() return validate(input) end, true },
}
