local config = require("pl.config")
local stringio = require("pl.stringio")
local sections = {}
for i = 1, 128 do
    sections[i] = string.format("[service%d]\n# details\nhost=example.local\nport=8443\nenabled=true\n", i)
end
local input = table.concat(sections)
local options = { convert_numbers = false, variablilize = false }
return {
    { "parse-128-sections", function()
        local result = assert(config.read(stringio.open(input), options))
        local count = 0
        for _ in pairs(result) do count = count + 1 end
        local last = result.service128
        return count == #sections and last.host == "example.local" and last.port == "8443" and last.enabled == "true"
    end, true },
}
