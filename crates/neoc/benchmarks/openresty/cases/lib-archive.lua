local ffi = require("ffi")
ffi.cdef[[
    typedef struct zip zip_t;
    typedef struct zip_file zip_file_t;
    zip_t *zip_open(const char *, int, int *);
    long long zip_get_num_entries(zip_t *, unsigned int);
    zip_file_t *zip_fopen(zip_t *, const char *, unsigned int);
    long long zip_fread(zip_file_t *, void *, unsigned long long);
    int zip_fclose(zip_file_t *);
    void zip_discard(zip_t *);
]]
local libzip = ffi.load("libzip.so.4")
local archive = libzip.zip_open("/opt/neoc-bench/archive.zip", 16, nil)
assert(archive ~= nil)
local entry = "data/part-64.bin"
local expected = string.rep("\000\001\254\255", 256)
assert(libzip.zip_get_num_entries(archive, 0) == 64)
return {
    { "zip-read-entry", function()
        local file = libzip.zip_fopen(archive, entry, 0)
        assert(file ~= nil)
        local buf = ffi.new("char[?]", #expected)
        local size = tonumber(libzip.zip_fread(file, buf, #expected))
        assert(libzip.zip_fclose(file) == 0 and size == #expected)
        return ffi.string(buf, size)
    end, expected },
}, function() libzip.zip_discard(archive) end
