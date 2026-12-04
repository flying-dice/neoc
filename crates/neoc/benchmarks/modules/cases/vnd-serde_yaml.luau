local yaml = require("vnd:serde_yaml")
local entries = table.create(96)
for i = 1, 96 do
    entries[i] = `  - id: {i}\n    name: job-{i}\n    enabled: true\n    tags: [build, release]\n`
end
local text = "jobs:\n" .. table.concat(entries)
local aliases = "base: &tags [build, release]\njobs: [" .. string.rep("*tags, ", 31) .. "*tags]\n"
local _, syntax = yaml.decode_string("key: [unclosed")
assert(syntax.kind == "syntax")
local null, none = yaml.decode_string("~")
assert(null == nil and none == nil)

return {
    { "decode-block-jobs", function()
        local rows = assert(yaml.decode_string(text)).jobs
        return #rows == 96 and rows[1].id == 1 and rows[96].name == "job-96"
            and rows[48].enabled and rows[48].tags[2] == "release"
    end, true },
    { "decode-flow-aliases", function()
        local doc = assert(yaml.decode_string(aliases))
        return #doc.jobs == 32 and doc.base[1] == "build" and doc.jobs[32][2] == "release"
    end, true },
}
