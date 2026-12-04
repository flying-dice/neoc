local cache = require("resty.lrucache")
local plain, expiring = assert(cache.new(4096)), assert(cache.new(4096))
for i = 1, 4096 do
    plain:set(i, i)
    expiring:set(i, i)
end
local key = 0
return {
    { "length", function() return plain:count() end, 4096 },
    { "replace-with-ttl", function()
        key = key % 4096 + 1
        expiring:set(key, 7, 3600)
        return expiring:get(key)
    end, 7 },
}
