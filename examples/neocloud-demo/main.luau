-- GET /?title=Héllo, Wörld!  ->  { title, slug, words, short, shard, hash }
local http = require("neocloud:http")
local json = require("@neoc/json")
local text_utils = require("text_utils") -- Luau library: its source is ../text_utils, bundled in by `neoc bundle`
local fast_hash = require("fast_hash") -- native library: installed on the node by its operator, granted to this app

http.on_request(function(req)
    local title = req:param("title") or "Hello, World!"
    local out = json.object()
    out:set("title", title)
    out:set("slug", text_utils.slugify(title))
    out:set("words", text_utils.word_count(title))
    out:set("short", text_utils.truncate(title, 8))
    out:set("hash", fast_hash.xxh3(title))
    out:set("shard", fast_hash.bucket(title, 8))
    return out
end)
