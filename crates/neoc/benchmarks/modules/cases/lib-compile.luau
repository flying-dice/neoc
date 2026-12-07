local compile = require("@neoc/compile")
local tempfile = require("@neoc/tempfile")
local fs = require("@neoc/fs")
local dir = assert(tempfile.tempdir())
local root = dir:path()
local entrypoint = root .. "/main.luau"
local source = "-- self-contained benchmark source\nreturn 42\n"
assert(fs.write(entrypoint, source))
local blocked = { entrypoint = entrypoint, output = root }
local missing = { entrypoint = root .. "/missing.luau", output = root .. "/app" }
assert(not pcall(compile.bundle, { entrypoint = entrypoint }))
local result, err = compile.bundle(missing)
assert(result == nil and err.kind == "entrypoint_unreadable" and err.path == missing.entrypoint)
assert(not fs.exists(missing.output))

return {
    { "pack-running-binary-to-unwritable-directory", function()
        assert(dir)
        local built, reason = compile.bundle(blocked)
        return built == nil and reason.kind == "output_unwritable" and reason.path == root
    end, true },
    { "reject-missing-entrypoint", function()
        local built, reason = compile.bundle(missing)
        return built == nil and reason.kind == "entrypoint_unreadable"
    end, true },
}
