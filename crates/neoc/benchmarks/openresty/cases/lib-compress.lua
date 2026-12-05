local zlib = require("zlib")
local zstd = require("zstd")
local function read(filename)
    local file = assert(io.open("/opt/neoc-bench/" .. filename, "rb"))
    local bytes = assert(file:read("*a"))
    assert(file:close())
    return bytes
end
local raw = string.rep("neoc sample row 0123456789\0\xFF\n", 4096)
local gzip, zstandard = read("payload.gz"), read("payload.zstd")
local function decode_zstd(limit)
    local size = assert(zstd.getFrameContentSize(zstandard))
    if size > limit then return nil end
    return assert(zstd.decompress(zstandard))
end
assert(decode_zstd(#raw - 1) == nil)
return {
    { "gzip-decode-payload", function()
        local output, done = zlib.inflate(31)(gzip)
        assert(done and #output == #raw)
        return output
    end, raw },
    { "zstd-decode-at-limit", function()
        return decode_zstd(#raw)
    end, raw },
}
