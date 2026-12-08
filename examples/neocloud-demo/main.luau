-- GET /?title=Héllo, Wörld!  ->  { title, slug, words, short }
-- NeoCloud's modules bring no Luau types for luau-lsp to find, so a strict script says the types of what it uses where
-- it requires them
type Request = { param: (self: Request, name: string) -> string? }
type Http = { on_request: (handler: (req: Request) -> unknown) -> () }
local http = require("neocloud:http") :: Http
local json = require("@neoc/json")
local text_utils = require("text_utils") -- Luau library: its source is ../text_utils, bundled in by `neoc bundle`

http.on_request(function(req)
    local title = req:param("title") or "Hello, World!"
    local out = json.object()
    out:set("title", title)
    out:set("slug", text_utils.slugify(title))
    out:set("words", text_utils.word_count(title))
    out:set("short", text_utils.truncate(title, 8))
    return out
end)
