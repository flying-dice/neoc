local compress = require("@neoc/compress")
local fs = require("@neoc/fs")
local raw = string.rep("neoc sample row 0123456789\0\xFF\n", 4096)
local gzip = assert(fs.read("/opt/neoc-bench/payload.gz"))
local zstd = assert(fs.read("/opt/neoc-bench/payload.zstd"))
local exact = { max_size = #raw }
return {
    { "gzip-decode-payload", function() return assert(compress.decode("gzip", gzip)) end, raw },
    { "zstd-decode-at-limit", function() return assert(compress.decode("zstd", zstd, exact)) end, raw },
}
