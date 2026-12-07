local mime = require("@neoc/mime")

local prefs = { ["text/html"] = ".xhtml", ["application/json"] = ".jsonld" }
assert(mime.to_extension("text/html") == ".html")
assert(mime.to_extension("application/x-neoc-nothing") == nil)
assert(mime.detect("Makefile") == nil)
local _, invalid = mime.to_extension("not-a-mime")
assert(invalid.kind == "invalid_mime" and invalid.mime_type == "not-a-mime")

return {
    { "preferred-extension", function() return mime.to_extension("text/html", prefs) end, ".xhtml" },
    { "detect-by-path", function() return mime.detect("assets/images/logo.png") end, "image/png" },
}
