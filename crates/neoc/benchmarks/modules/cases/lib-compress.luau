local compress = require("@neoc/compress")

local raw = string.rep("neoc sample row 0123456789\0\xFF\n", 4096)
local gzip = assert(compress.encode("gzip", raw))
local zstd = assert(compress.encode("zstd", raw))
local exact = { max_size = #raw }

local _, limited = compress.decode("gzip", gzip, { max_size = #raw - 1 })
assert(limited.kind == "too_large" and limited.max_size == #raw - 1)
local _, corrupt = compress.decode("zstd", "not a frame")
assert(corrupt.kind == "corrupt" and corrupt.format == "zstd")

return {
    { "gzip-decode-at-limit", function() return assert(compress.decode("gzip", gzip, exact)) end, raw },
    { "zstd-decode-at-limit", function() return assert(compress.decode("zstd", zstd, exact)) end, raw },
}
