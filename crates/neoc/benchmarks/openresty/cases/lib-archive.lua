local ffi = require("ffi")
ffi.cdef[[
    typedef struct zip zip_t;
    typedef struct zip_file zip_file_t;
    typedef struct zip_source zip_source_t;
    typedef struct zip_error zip_error_t;
    zip_source_t *zip_source_buffer_create(const void *, unsigned long long, int, zip_error_t *);
    zip_t *zip_open_from_source(zip_source_t *, int, zip_error_t *);
    void zip_source_free(zip_source_t *);
    long long zip_get_num_entries(zip_t *, unsigned int);
    zip_file_t *zip_fopen(zip_t *, const char *, unsigned int);
    long long zip_fread(zip_file_t *, void *, unsigned long long);
    int zip_fclose(zip_file_t *);
    void zip_discard(zip_t *);
]]
local libzip = ffi.load("libzip.so.4")
local handle = assert(io.open("/opt/neoc-bench/archive.zip", "rb"))
local packed = assert(handle:read("*a"))
assert(handle:close())
local storage = ffi.new("char[?]", #packed, packed)
local source = libzip.zip_source_buffer_create(storage, #packed, 0, nil)
assert(source ~= nil)
local ZIP_RDONLY = 16
local archive = libzip.zip_open_from_source(source, ZIP_RDONLY, nil)
if archive == nil then
    libzip.zip_source_free(source)
    error("unable to open benchmark archive")
end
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
}, function()
    libzip.zip_discard(archive)
    storage = nil
end
