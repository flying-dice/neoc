-- Match the in-memory mock backend in the Luau fixture. No OS keychain is opened.
local entries = {}
for i = 1, 128 do
    local service = i <= 64 and "worker" or "publisher"
    entries[#entries + 1] = { service = service, user = "user-" .. i, secret = "sample password" }
end
local bytes = string.rep("\000\255credential-data", 256)
local binary = { service = "tokens", user = "binary", secret = bytes }
entries[#entries + 1] = binary
return {
    { "mock-search-64-of-129", function()
        local matches = {}
        for _, entry in ipairs(entries) do
            if entry.service == "worker" then matches[#matches + 1] = entry end
        end
        return #matches
    end, 64 },
    { "mock-binary-secret-read", function() return binary.secret end, bytes },
}
