local tempfile = require("@neoc/tempfile")
local owner = assert(tempfile.tempdir())
local root = owner:path()
local file_config = { dir = root, prefix = "benchmark-", suffix = ".tmp" }
local dir_config = { dir = root, prefix = "benchmark-", suffix = ".work" }
local missing, err = tempfile.tempfile({ dir = root .. "/missing" })
assert(missing == nil and err.kind == "not_found")
local file = assert(tempfile.tempfile(file_config))
assert(file:path():sub(-4) == ".tmp")
assert(file:close())
local kept, closed = file:keep()
assert(kept == nil and closed.kind == "closed")

return {
    { "create-and-close-named-tempfile", function()
        assert(owner)
        local created = assert(tempfile.tempfile(file_config))
        local suffix = created:path():sub(-4)
        assert(created:close())
        return suffix
    end, ".tmp" },
    { "create-and-close-named-tempdir", function()
        local created = assert(tempfile.tempdir(dir_config))
        local suffix = created:path():sub(-5)
        assert(created:close())
        return suffix
    end, ".work" },
}
