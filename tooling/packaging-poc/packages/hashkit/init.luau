-- hashkit: a higher-level API over fast_hash. Pure Luau; it names fast_hash as a dependency and ships no binaries.
local fast_hash = require("@fh") -- the alias hashkit chose in its loom.config.luau
local hashkit = {}
function hashkit.fingerprint(text: string): string
	return "fp:" .. fast_hash.xxh3(text)
end
function hashkit.shard(key: string, shards: number): number
	return fast_hash.bucket(key, shards)
end
return hashkit
