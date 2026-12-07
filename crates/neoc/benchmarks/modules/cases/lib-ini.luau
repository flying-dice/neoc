local ini = require("@neoc/ini")

local sections = {}
for i = 1, 128 do
    sections[i] = string.format("[SERVICE%d]\n// header\nHost => example.local\nPort: 8443\nEnabled\n", i)
end
local input = table.concat(sections)
local options = { lowercase_keys = true, delimiters = { "=>", ":" }, comment_symbols = { "//" } }
local settings = { [""] = { name = "world" }, alpha = { b = 2, a = "1", c = true } }

local _, control = ini.parse("key=val\0ue")
assert(control.kind == "control_byte" and control.offset == 7)
local _, header = ini.parse("name=world\n[bad")
assert(header.kind == "unclosed_section" and header.line == 2)

local function parse()
    local result = assert(ini.parse(input, options))
    local count = 0
    for _ in result do count += 1 end
    local last = result.service128
    return count == #sections and last.host == "example.local" and last.port == "8443" and last.enabled == true
end

return {
    { "custom-delimiters-and-comments", parse, true },
    { "stringify-config", function() return ini.stringify(settings) end, "name=world\n\n[alpha]\na=1\nb=2\nc\n" },
}
