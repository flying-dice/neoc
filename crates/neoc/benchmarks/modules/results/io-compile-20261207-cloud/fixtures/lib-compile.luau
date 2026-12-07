-- benchmark-cleanup
local compile = require("@neoc/compile")
local tempfile = require("@neoc/tempfile")
local fs = require("@neoc/fs")
local process = require("@neoc/process")
local directory = assert(tempfile.tempdir())
local root = directory:path()
local entrypoint, output = root .. "/main.lua", root .. "/main"
assert(fs.write(entrypoint, 'print("compiled:" .. (6 * 7))\n'))
local config = { entrypoint = entrypoint, output = output }
local missing = { entrypoint = root .. "/missing.luau", output = root .. "/app" }

local function verify()
    local child = assert(process.spawn({ program = output }))
    local output_text = ""
    while true do
        local bytes, err = child:read()
        assert(err == nil)
        if bytes == nil then break end
        output_text ..= bytes
    end
    local result = assert(child:wait())
    child:close()
    assert(result.success and output_text == "compiled:42\n")
end

local function build()
    assert(compile.bundle(config))
    return true
end

build()
verify()
return {
    { "package-standalone-script", function() return build() end, true },
    { "reject-missing-entrypoint", function()
        local built, reason = compile.bundle(missing)
        return built == nil and reason.kind == "entrypoint_unreadable"
    end, true },
}, function()
    local ok, reason = pcall(verify)
    assert(directory:close())
    assert(ok, reason)
end
