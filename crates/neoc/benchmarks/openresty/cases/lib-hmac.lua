local hmac = require("resty.openssl.hmac")
local prefix, suffix = "what do ya want ", "for nothing?"
local message = prefix .. suffix
-- RFC 4231 test case 2.
local sha256 = "\x5B\xDC\xC1\x46\xBF\x60\x75\x4E\x6A\x04\x24\x26\x08\x95\x75\xC7"
    .. "\x5A\x00\x3F\x08\x9D\x27\x39\x83\x9D\xEC\x58\xB9\x64\xEC\x38\x43"
local sha512 = "\x16\x4B\x7A\x7B\xFC\xF8\x19\xE2\xE3\x95\xFB\xE7\x3B\x56\xE0\xA3"
    .. "\x87\xBD\x64\x22\x2E\x83\x1F\xD6\x10\x27\x0C\xD7\xEA\x25\x05\x54"
    .. "\x97\x58\xBF\x75\xC0\x5A\x99\x4A\x6D\x03\x4F\x65\xF8\xF0\xE6\xFD"
    .. "\xCA\xEA\xB1\xA3\x4D\x4A\x6B\x4B\x63\x6E\x07\x0A\x38\xBC\xE7\x37"
return {
    { "sha256-one-shot", function()
        return assert(assert(hmac.new("Jefe", "sha256")):final(message))
    end, sha256 },
    { "sha512-streaming", function()
        local mac = assert(hmac.new("Jefe", "sha512"))
        assert(mac:update(prefix))
        assert(mac:update(suffix))
        return assert(mac:final())
    end, sha512 },
}
