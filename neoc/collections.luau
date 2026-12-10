--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-types --lib
-- The types of `require("@neoc/collections")`.

--- A whole number every copy of the handle counts on. Arithmetic wraps at the edges of 64 bits; a script reads
--- it as a Lua number, which is exact up to 2^53.
export type Counter = {
	--- The current value.
	get: (self: Counter) -> number,
	--- Add one; the new value.
	increment: (self: Counter) -> number,
	--- Subtract one; the new value.
	decrement: (self: Counter) -> number,
	--- Add `n` (negative to subtract); the new value.
	add: (self: Counter, n: number) -> number,
	--- Set the value to `n`.
	set: (self: Counter, n: number) -> (),
}

--- The statics of `Counter`.
export type CounterStatics = {
	--- A counter at `initial`, or at zero.
	---
	--- ```luau
	--- local hits = collections.Counter.new()
	--- assert(hits:increment() == 1 and hits:add(4) == 5 and hits:get() == 5)
	--- ```
	new: (initial: number?) -> Counter,
}

--- A map from string keys to plain data, shared by every copy of the handle.
export type Map = {
	--- The value under `key`, or `nil` when there is none. It is a copy: changing it does not change the map.
	get: (self: Map, key: string) -> unknown?,
	--- Put `value` (plain data: tables, strings, numbers, booleans) under `key`, replacing what was there. A
	--- `nil` value removes the key.
	set: (self: Map, key: string, value: any) -> (),
	--- Remove `key`; whether it was there.
	delete: (self: Map, key: string) -> boolean,
	--- Whether there is a value under `key`.
	has: (self: Map, key: string) -> boolean,
	--- How many entries the map holds.
	size: (self: Map) -> number,
	--- Every key, sorted.
	keys: (self: Map) -> { string },
	--- Remove every entry.
	clear: (self: Map) -> (),
}

--- The statics of `Map`.
export type MapStatics = {
	--- An empty map.
	---
	--- ```luau
	--- local map = collections.Map.new()
	--- map:set("user", { name = "alice" })
	--- local user = map:get("user") :: { name: string } -- this script's own knowledge of what it stored
	--- assert(user.name == "alice" and map:size() == 1)
	--- ```
	new: () -> Map,
}

local collections: {
	Map: MapStatics,
	Counter: CounterStatics,
} = nil :: any

return collections
