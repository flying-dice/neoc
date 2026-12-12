--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-types --lib
-- The types of `require("@neoc/json")`.

--- A JSON array in a document: a live handle. Indices count from 1.
export type Array = {
	--- The item at `index` (from 1): a scalar, or a handle for a container. `nil` past the end, and for a JSON
	--- `null` (`kind` tells the two apart).
	---
	--- ```luau
	--- local a = json.array()
	--- a:push("x")
	--- assert(a:get(1) == "x" and a:get(2) == nil)
	--- ```
	---
	--- Raises `JsonError` when it fails; `pcall` catches it.
	get: (self: Array, index: number) -> Node?,
	--- The value at the end of `path` (indices from 1 and keys), read in one go. `nil` when the path leads
	--- nowhere.
	---
	--- Raises `JsonError` when it fails; `pcall` catches it.
	at: (self: Array, path: { Segment }) -> Node?,
	--- What the item at `index` is; `nil` past the end.
	---
	--- Raises `JsonError` when it fails; `pcall` catches it.
	kind: (self: Array, index: number) -> Kind?,
	--- Replace the item at `index` (from 1). Past the end, the gap is filled with `null`s (at most
	--- `MAX_ARRAY_GAP`). `nil` writes a JSON `null`.
	---
	--- Raises `JsonError` when it fails; `pcall` catches it.
	set: (self: Array, index: number, value: Input) -> (),
	--- Append `value`. `nil` appends a JSON `null`.
	---
	--- Raises `JsonError` when it fails; `pcall` catches it.
	push: (self: Array, value: Input) -> (),
	--- How many items the array has; 0 when the handle's place no longer holds an array.
	len: (self: Array) -> number,
	--- `true` when the array has no items.
	is_empty: (self: Array) -> boolean,
	--- The array as plain tables, nested containers included. A `null` item is `nil` (a hole).
	to_table: (self: Array) -> unknown,
}

--- Which container a handle stands for.
--- - `object`: An `Object` handle.
--- - `array`: An `Array` handle.
export type Container = "object" | "array"

--- A value to write: a handle (its document is copied in), or plain data.
export type Input = Object | Array | any

--- The kinds of `JsonError`.
export type JsonErrorKind = "zero_index" | "stale" | "too_far" | "too_deep"

--- Why a document refused a read or a change. These are raised; `error_of` reads one back.
export type JsonError =
	--- An array index of 0: indices count from 1.
	{ kind: "zero_index", message: string, op: string }
	--- The handle's place in the document is gone, or now holds something else (its parent was replaced).
	| { kind: "stale", expected: Container, message: string, op: string }
	--- `Array:set` past the end by more than `MAX_ARRAY_GAP`.
	| { kind: "too_far", index: number, length: number, max_gap: number, message: string, op: string }
	--- The document would nest deeper than `MAX_DEPTH`.
	| { kind: "too_deep", max_depth: number, message: string, op: string }

--- What a JSON value is.
--- - `null`: JSON `null`.
--- - `bool`: `true` or `false`.
--- - `number`: A number.
--- - `string`: A string.
--- - `array`: An array.
--- - `object`: An object.
export type Kind = "null" | "bool" | "number" | "string" | "array" | "object"

--- What a read gives: a scalar as a Lua value, a container as a handle. JSON `null` reads as `nil`.
export type Node = Object | Array | string | number | boolean

--- A JSON object in a document: a live handle. Keys are read in sorted order.
export type Object = {
	--- The value under `key`: a scalar, or a handle for a container. `nil` when there is none, and for a JSON
	--- `null` (`kind` tells the two apart).
	---
	--- ```luau
	--- local o = json.object()
	--- o:set("name", "ada")
	--- assert(o:get("name") == "ada" and o:get("nope") == nil)
	--- ```
	get: (self: Object, key: string) -> Node?,
	--- The value at the end of `path` (keys and indices from 1), read in one go. `nil` when the path leads
	--- nowhere.
	---
	--- ```luau
	--- local o = json.object()
	--- o:set("users", { { name = "ada" } })
	--- assert(o:at({ "users", 1, "name" }) == "ada")
	--- ```
	---
	--- Raises `JsonError` when it fails; `pcall` catches it.
	at: (self: Object, path: { Segment }) -> Node?,
	--- What the value under `key` is; `nil` when there is no such key.
	---
	--- ```luau
	--- local o = json.object()
	--- o:set("gone", nil)
	--- assert(o:kind("gone") == "null" and o:kind("never") == nil)
	--- ```
	kind: (self: Object, key: string) -> Kind?,
	--- Insert or replace `key`. `nil` writes a JSON `null`.
	---
	--- Raises `JsonError` when it fails; `pcall` catches it.
	set: (self: Object, key: string, value: Input) -> (),
	--- `true` when the object has `key` (a `null` under it counts).
	has: (self: Object, key: string) -> boolean,
	--- The keys, sorted.
	keys: (self: Object) -> { string },
	--- How many keys the object has; 0 when the handle's place no longer holds an object.
	len: (self: Object) -> number,
	--- `true` when the object has no keys.
	is_empty: (self: Object) -> boolean,
	--- The object as plain tables, nested containers included. A `null` is left out.
	to_table: (self: Object) -> unknown,
}

--- One step of a path: an object key, or an array index from 1.
export type Segment = string | number

local json: {
	--- How many levels a document may nest: one under `serde_json`'s parse limit, so what is built here can be read
	--- back. A table that contains itself (or just nests this far) is refused.
	MAX_DEPTH: number,
	--- How many `null`s `Array:set` pads when the index is past the end.
	MAX_ARRAY_GAP: number,
	--- An empty object, on a new document.
	---
	--- ```luau
	--- local o = json.object()
	--- o:set("tags", { "a", "b" })
	--- local tags = o:get("tags") :: Array
	--- tags:push("c")
	--- assert(tags:len() == 3 and o:at({ "tags", 3 }) == "c")
	--- ```
	object: () -> Object,
	--- An empty array, on a new document.
	array: () -> Array,
	--- The `JsonError` a call of this module raised, read back from what `pcall` caught; `nil` for anything else.
	---
	--- ```luau
	--- local ok, caught = pcall(function() json.array():set(0, 1) end)
	--- local err = json.error_of(caught)
	--- assert(not ok and err ~= nil and err.kind == "zero_index")
	--- ```
	error_of: (caught: any) -> JsonError?,
} = nil :: any

return json
