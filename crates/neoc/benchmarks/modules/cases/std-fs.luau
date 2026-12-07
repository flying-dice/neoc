local fs = require("@neoc/fs")
local tempfile = require("@neoc/tempfile")
local dir = assert(tempfile.tempdir())
local root = dir:path()
local file = root .. "/data.bin"
local content = string.rep("rows\0\255\n", 8192)
assert(fs.write(file, content))
for i = 1, 31 do
    assert(fs.write(root .. "/row-" .. i, "entry"))
end
local absent, err = fs.read(root .. "/missing")
assert(absent == nil and err.kind == "not_found")
assert(fs.exists(file))

return {
    { "list-32-file-directory", function()
        local entries = assert(fs.read_dir(dir:path()))
        assert(entries[1].path == file and entries[#entries].file_name == "row-9")
        assert(entries[1].kind == "file" and entries[1].depth == 1)
        return #entries
    end, 32 },
    { "read-56-kib-file", function()
        local bytes = assert(fs.read(file))
        return bytes == content
    end, true },
}
