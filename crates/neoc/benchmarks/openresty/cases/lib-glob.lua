local ffi = require("ffi")
ffi.cdef[[int fnmatch(const char *, const char *, int);]]
local pattern = "build-[0-9]*.json"
local path = "build-042.json"
return {
    { "match-filename-once", function() return ffi.C.fnmatch(pattern, path, 0) == 0 end, true },
}
