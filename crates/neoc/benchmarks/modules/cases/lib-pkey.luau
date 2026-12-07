local pkey = require("@neoc/pkey")

local function unhex(hex)
    return (hex:gsub("..", function(pair) return string.char(assert(tonumber(pair, 16))) end))
end

-- RFC 8032 Ed25519 test 1.
local der = unhex("302e020100300506032b657004220420" .. "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
local signature = unhex("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555"
    .. "fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b")
local pair = assert(pkey.KeyPair.from_der("ed25519", der))
local public = pair:public_key()
assert(not public:verify("changed", signature) and not public:verify("", "short"))
local _, malformed = pkey.KeyPair.from_der("ed25519", "\1\2\3")
assert(malformed.kind == "invalid_key")

return {
    { "ed25519-sign", function() return assert(pair:sign("")) end, signature },
    { "ed25519-verify", function() return public:verify("", signature) end, true },
}
