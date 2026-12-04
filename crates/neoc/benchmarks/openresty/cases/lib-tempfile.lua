local ffi = require("ffi")
local lfs = require("lfs")
ffi.cdef[[int mkstemps(char *, int); int close(int);]]
local root = os.tmpname()
assert(os.remove(root))
assert(lfs.mkdir(root))
local template = root .. "/benchmark-XXXXXX.tmp"
return {
    { "create-and-close-named-tempfile", function()
        local path = ffi.new("char[?]", #template + 1, template)
        local fd = ffi.C.mkstemps(path, 4)
        assert(fd >= 0)
        assert(ffi.C.close(fd) == 0)
        local name = ffi.string(path)
        assert(os.remove(name))
        return name:sub(-4)
    end, ".tmp" },
}, function() assert(lfs.rmdir(root)) end
