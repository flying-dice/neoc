local sha256 = require("resty.sha256")
local expected = "\xBA\x78\x16\xBF\x8F\x01\xCF\xEA\x41\x41\x40\xDE\x5D\xAE\x22\x23"
    .. "\xB0\x03\x61\xA3\x96\x17\x7A\x9C\xB4\x10\xFF\x61\xF2\x00\x15\xAD"
return {
    { "sha256-short-one-shot", function()
        local digest = assert(sha256:new())
        assert(digest:update("abc"))
        return digest:final()
    end, expected },
}
