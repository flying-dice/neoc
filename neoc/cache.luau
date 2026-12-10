--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-types --lib
-- The types of `require("@neoc/cache")`.
local time = require("./time")

--- A map of at most `max_size` entries that drops the least recently used. `tostring` gives
--- `Cache(len=1, max_size=4)`.
export type Cache = {
	--- The value under `key`, or `nil` when there is none or it has expired. A hit makes the entry the most
	--- recently used.
	get: (self: Cache, key: Key) -> unknown?,
	--- Store `value` under `key` as the most recently used; the least recently used entry goes when there is
	--- no room. `ttl` is this entry's time to live in place of the cache's: zero is "never expires". `nil` is
	--- not a value.
	---
	--- ```luau
	--- local time = require("@neoc/time")
	--- local c = assert(cache.Cache.new(100, time.Duration.from_secs(60)))
	--- c:set("session", { user = "ada" }) -- lives a minute
	--- c:set("config", { debug = false }, time.Duration.zero()) -- does not expire
	--- ```
	---
	--- Raises `SetError` when it fails; `pcall` catches it.
	set: (self: Cache, key: Key, value: any, ttl: time.Duration?) -> (),
	--- Remove `key`; whether it was there. Not an eviction: `on_evict` is not called.
	delete: (self: Cache, key: Key) -> boolean,
	--- Remove every entry. Not an eviction: `on_evict` is not called, and `stats` keeps its counts.
	clear: (self: Cache) -> (),
	--- How many entries are live. Expired entries are dropped first (each an eviction), so they are not
	--- counted.
	len: (self: Cache) -> number,
	--- The counts so far.
	stats: (self: Cache) -> Stats,
}

--- The statics of `Cache`.
export type CacheStatics = {
	--- A cache of at most `max_size` entries (1 or more). `ttl` is how long an entry lives unless `set` says
	--- otherwise; with none, or zero, entries do not expire. `on_evict` is called with the key and the value
	--- of each entry the cache drops on its own (no room, or expired), not for `delete`, `clear` or an
	--- overwrite.
	---
	--- ```luau
	--- local c = assert(cache.Cache.new(2))
	--- c:set("a", 1)
	--- c:set("b", 2)
	--- c:get("a") -- a is now the most recently used
	--- c:set("c", 3) -- b goes
	--- assert(c:get("a") == 1 and c:get("b") == nil and c:len() == 2)
	--- ```
	new: (max_size: number, ttl: time.Duration?, on_evict: ((arg1: Key, arg2: any) -> ())?) -> (Cache?, NewError?),
}

--- What an entry is stored under. `1` and `1.0` are the same key.
export type Key = string | number | boolean

--- The kinds of `NewError`.
export type NewErrorKind = "out_of_range"

--- Why a cache could not be made.
export type NewError =
	--- The size is 0, or more entries than a cache holds.
	{ kind: "out_of_range", max_size: number, max: number, message: string, op: string }

--- The kinds of `SetError`.
export type SetErrorKind = "nil_value"

--- Why a value was not stored.
export type SetError =
	--- The value is `nil`, which `get` could not tell from a miss.
	{ kind: "nil_value", message: string, op: string }

--- What a cache has counted since it was made. `clear` does not reset it.
export type Stats = {
	--- The `get`s that found their key.
	hits: number,
	--- The `get`s that did not, expired entries included.
	misses: number,
	--- The entries the cache dropped on its own: no room, or expired.
	evictions: number,
}

local cache: {
	Cache: CacheStatics,
} = nil :: any

return cache
