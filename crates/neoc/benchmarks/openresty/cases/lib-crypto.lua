local cipher = require("resty.openssl.cipher")
local key, nonce = string.rep("k", 32), string.rep("n", 12)
local aad = "content-type: application/octet-stream"
local plaintext = string.rep("\0payload\xFF", 4096)
local setup = assert(cipher.new("aes-256-gcm"))
local encrypted = assert(setup:encrypt(key, nonce, plaintext, false, aad))
local tag = assert(setup:get_aead_tag(16))
local chacha = "\xE6\x9A\x52\x3E\xAD\xFE\x8B\x6E\xA1\xC6\x97\x52\x5B\xFA\x05\xCE"
    .. "\x11\xF5\x8F\x1E\xA5\x1F\x40\x1F\xA2\xD1\x88\x3E"
return {
    { "aes256-gcm-decrypt", function()
        local operation = assert(cipher.new("aes-256-gcm"))
        return assert(operation:decrypt(key, nonce, encrypted, false, aad, tag))
    end, plaintext },
    { "chacha20-poly1305-short-encrypt", function()
        local operation = assert(cipher.new("chacha20-poly1305"))
        local bytes = assert(operation:encrypt(key, nonce, "hello, world"))
        return bytes .. assert(operation:get_aead_tag(16))
    end, chacha },
}
