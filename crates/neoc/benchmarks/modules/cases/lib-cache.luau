local cache = require("@neoc/cache")
local time = require("@neoc/time")
local plain = assert(cache.Cache.new(4096))
local expiring = assert(cache.Cache.new(4096, time.Duration.from_secs(3600)))
for i = 1, 4096 do
    plain:set(i, i)
    expiring:set(i, i)
end
local key = 0
return {
    { "length", function() return plain:len() end, 4096 },
    { "replace-with-ttl", function()
        key = key % 4096 + 1
        expiring:set(key, 7)
        return expiring:get(key)
    end, 7 },
}
