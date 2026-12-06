local json = require("@std/json")

local doc = json.deserialize('{"name": "lute", "tags": ["a", "b"], "n": 1.5, "ok": true, "nothing": null}')
print(doc.name, #doc.tags, doc.n, doc.ok, doc.nothing == json.null)
print(json.serialize({ list = { 1, 2, 3 }, empty = json.object({}) }))
print(json.serialize(json.deserialize('[1, "two", true, null, {"k": "v"}, []]')))
print(pcall(json.deserialize, "{not json"))
