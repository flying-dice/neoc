local yaml = require("lyaml")
local entries = {}
for i = 1, 96 do
    entries[i] = string.format("  - id: %d\n    name: job-%d\n    enabled: true\n    tags: [build, release]\n", i, i)
end
local text = "jobs:\n" .. table.concat(entries)
local aliases = "base: &tags [build, release]\njobs: [" .. string.rep("*tags, ", 31) .. "*tags]\n"
return {
    { "decode-block-jobs", function()
        local rows = assert(yaml.load(text)).jobs
        return #rows == 96 and rows[1].id == 1 and rows[96].name == "job-96"
            and rows[48].enabled and rows[48].tags[2] == "release"
    end, true },
    { "decode-flow-aliases", function()
        local doc = assert(yaml.load(aliases))
        return #doc.jobs == 32 and doc.base[1] == "build" and doc.jobs[32][2] == "release"
    end, true },
}
