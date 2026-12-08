local json = require("@simd_json")
local doc = assert(json.decode('{"name":"ada","tags":["a","b"],"none":null}'))
assert(doc.tags[2] == "b" and doc.none == json.null)
doc.tags[3] = "c"
print((json.encode({ name = doc.name, tags = doc.tags })))
