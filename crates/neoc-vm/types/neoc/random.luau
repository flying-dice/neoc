--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/random")`.

--- The kinds of `RandomError`.
export type RandomErrorKind = "too_large" | "empty_range" | "empty_alphabet" | "out_of_memory" | "entropy_unavailable"

--- Why random data could not be made.
export type RandomError =
	--- The request is bigger than one call may size.
	{ kind: "too_large", requested: number, max: number, message: string, op: string }
	--- `random_int` was given `min` greater than `max`.
	| { kind: "empty_range", min: number, max: number, message: string, op: string }
	--- `random_string` was given an empty alphabet.
	| { kind: "empty_alphabet", message: string, op: string }
	--- The buffer could not be allocated.
	| { kind: "out_of_memory", bytes: number, message: string, op: string }
	--- The OS entropy source failed.
	| { kind: "entropy_unavailable", reason: string, message: string, op: string }

--- The kinds of `UuidError`.
export type UuidErrorKind = "invalid_uuid" | "wrong_length"

--- Why bytes and a UUID could not be converted.
export type UuidError =
	--- The text is not a UUID.
	{ kind: "invalid_uuid", reason: string, message: string, op: string }
	--- A UUID is 16 bytes.
	| { kind: "wrong_length", length: number, message: string, op: string }

local random: {
	--- `n_bytes` cryptographically random bytes, as a raw string.
	---
	--- ```luau
	--- assert(#random.random_bytes(32) == 32)
	--- ```
	random_bytes: (n_bytes: number) -> (string?, RandomError?),
	--- A uniform random integer in the closed interval `[min, max]`: both ends can be drawn.
	---
	--- ```luau
	--- local roll = assert(random.random_int(1, 6))
	--- assert(roll >= 1 and roll <= 6)
	--- ```
	random_int: (min: number, max: number) -> (number?, RandomError?),
	--- A random string of `n` characters drawn uniformly from `alphabet` (default: digits, upper and lower case
	--- letters). The unit is a character, not a byte, so a multi-byte alphabet is safe.
	---
	--- ```luau
	--- local code = assert(random.random_string(6, "01"))
	--- assert(#code == 6)
	--- ```
	random_string: (n: number, alphabet: string?) -> (string?, RandomError?),
	--- A URL-safe base64 token (no padding) built from `n_bytes` random bytes.
	token_urlsafe: (n_bytes: number) -> (string?, RandomError?),
	--- A random (version 4) UUID, as a canonical hyphenated string.
	uuid_v4: () -> string,
	--- A timestamp-ordered (version 7) UUID, as a canonical hyphenated string.
	uuid_v7: () -> string,
	--- The 16 raw bytes of a UUID written as text. Case does not matter, and braces (`{...}`) and the plain
	--- 32-digit form are read too.
	---
	--- ```luau
	--- local bytes = assert(random.uuid_parse("550e8400-e29b-41d4-a716-446655440000"))
	--- assert(#bytes == 16)
	--- local _, err = random.uuid_parse("not-a-uuid")
	--- assert(err ~= nil and err.kind == "invalid_uuid")
	--- ```
	uuid_parse: (input: string) -> (string?, UuidError?),
	--- 16 raw bytes as a canonical hyphenated UUID string.
	uuid_format: (input: string | buffer) -> (string?, UuidError?),
} = nil :: any

return random
