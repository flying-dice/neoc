local crypto = require("@neoc/crypto")

local key = string.rep("k", 32)
local nonce = string.rep("n", 12)
local aad = "content-type: application/octet-stream"
local plaintext = string.rep("\0payload\xFF", 4096)
local encrypted = assert(crypto.encrypt("aes_256_gcm", key, nonce, plaintext, aad))
local chacha = "\xE6\x9A\x52\x3E\xAD\xFE\x8B\x6E\xA1\xC6\x97\x52\x5B\xFA\x05\xCE"
    .. "\x11\xF5\x8F\x1E\xA5\x1F\x40\x1F\xA2\xD1\x88\x3E"

assert(#encrypted == #plaintext + crypto.tag_size("aes_256_gcm"))
local _, mismatch = crypto.decrypt("aes_256_gcm", key, nonce, encrypted, "wrong header")
assert(mismatch.kind == "decryption_failed")
local _, short = crypto.encrypt("aes_256_gcm", "short", nonce, plaintext, aad)
assert(short.kind == "invalid_key_length" and short.expected == 32)

return {
    { "aes256-gcm-decrypt", function() return assert(crypto.decrypt("aes_256_gcm", key, nonce, encrypted, aad)) end, plaintext },
    { "chacha20-poly1305-short-encrypt", function() return assert(crypto.encrypt("chacha20_poly1305", key, nonce, "hello, world")) end, chacha },
}
