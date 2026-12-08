local hashkit = require("@hashkit")
local json = require("@std/json")
local greeting = require("./lib/greeting")
print(greeting("hasher"), json.serialize({ fingerprint = hashkit.fingerprint("hello"), shard = hashkit.shard("user:42", 8) }))
