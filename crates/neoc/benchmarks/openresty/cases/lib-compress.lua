local ffi = require("ffi")
local zlib = require("zlib")
ffi.cdef[[
    size_t ZSTD_decompress(void *, size_t, const void *, size_t);
    unsigned int ZSTD_isError(size_t);
]]
local libzstd = ffi.load("libzstd.so.1")
local function read(filename)
    local file = assert(io.open("/opt/neoc-bench/" .. filename, "rb"))
    local bytes = assert(file:read("*a"))
    assert(file:close())
    return bytes
end
local raw = string.rep("neoc sample row 0123456789\0\xFF\n", 4096)
local gzip, zstd = read("payload.gz"), read("payload.zstd")
return {
    { "gzip-decode-payload", function()
        local output, done = zlib.inflate(31)(gzip)
        assert(done and #output == #raw)
        return output
    end, raw },
    { "zstd-decode-at-limit", function()
        local buf = ffi.new("char[?]", #raw)
        local size = libzstd.ZSTD_decompress(buf, #raw, zstd, #zstd)
        assert(libzstd.ZSTD_isError(size) == 0 and size == #raw)
        return ffi.string(buf, size)
    end, raw },
}
