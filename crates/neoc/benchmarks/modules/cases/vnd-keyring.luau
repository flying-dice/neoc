local keyring = require("vnd:keyring")
local store = keyring.mock()
for i = 1, 128 do
    local service = if i <= 64 then "worker" else "publisher"
    assert(assert(store:entry(service, `user-{i}`)):set_password("sample password"))
end
local binary = assert(store:entry("tokens", "binary"))
local bytes = string.rep("\000\255credential-data", 256)
assert(binary:set_secret(bytes))
local _, encoding = binary:get_password()
assert(encoding.kind == "bad_encoding")
local missing, no_error = assert(store:entry("tokens", "missing")):get_secret()
assert(missing == nil and no_error == nil)
local filter = { service = "worker" }

return {
    { "mock-search-64-of-129", function() return #assert(store:search(filter)) end, 64 },
    { "mock-binary-secret-read", function() return assert(binary:get_secret()) end, bytes },
}
