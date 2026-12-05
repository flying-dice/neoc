local lfs = require("lfs")
local root = os.tmpname()
assert(os.remove(root))
assert(lfs.mkdir(root))
local file = root .. "/data.bin"
local content = string.rep("rows\0\255\n", 8192)
local function write(path, data)
    local handle = assert(io.open(path, "wb"))
    assert(handle:write(data))
    assert(handle:close())
end
write(file, content)
for i = 1, 31 do write(root .. "/row-" .. i, "entry") end
local function cleanup()
    assert(os.remove(file))
    for i = 1, 31 do assert(os.remove(root .. "/row-" .. i)) end
    assert(lfs.rmdir(root))
end
return {
    { "list-32-file-directory", function()
        local entries = {}
        for name in lfs.dir(root) do
            if name ~= "." and name ~= ".." then
                local path = root .. "/" .. name
                entries[#entries + 1] = {
                    file_name = name, path = path, kind = assert(lfs.symlinkattributes(path, "mode")), depth = 1,
                }
            end
        end
        table.sort(entries, function(a, b) return a.file_name < b.file_name end)
        assert(entries[1].path == file and entries[#entries].file_name == "row-9")
        assert(entries[1].kind == "file" and entries[1].depth == 1)
        return #entries
    end, 32 },
    { "read-56-kib-file", function()
        local handle = assert(io.open(file, "rb"))
        local bytes = assert(handle:read("*a"))
        assert(handle:close())
        return bytes == content
    end, true },
}, cleanup
