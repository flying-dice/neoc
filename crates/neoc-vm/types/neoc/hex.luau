--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/hex")`.

--- The kinds of `DecodeError`.
export type DecodeErrorKind = "invalid_character" | "odd_length"

--- Why a string is not valid hex.
export type DecodeError =
	--- A character that is not `0`-`9`, `a`-`f` or `A`-`F`.
	{ kind: "invalid_character", character: string, offset: number, message: string, op: string }
	--- The digits (whitespace aside) do not pair up into whole bytes.
	| { kind: "odd_length", message: string, op: string }

local hex: {
	--- Encode `input` to lowercase hex: two characters per byte, from `0`-`9` and `a`-`f`.
	---
	--- ```luau
	--- assert(hex.encode("\255\171") == "ffab")
	--- ```
	encode: (input: string | buffer) -> string,
	--- Encode `input` to uppercase hex (`0`-`9` and `A`-`F`).
	encode_upper: (input: string | buffer) -> string,
	--- Decode hex back to raw bytes. Case-insensitive, and ASCII whitespace is skipped (so `"de ad be ef"` and
	--- wrapped dumps decode as they are); anything else that is not a hex digit is refused.
	---
	--- ```luau
	--- assert(assert(hex.decode("de ad\tBE\nef")) == "\222\173\190\239")
	--- local _, err = hex.decode("abc")
	--- assert(err ~= nil and err.kind == "odd_length")
	--- ```
	decode: (input: string | buffer) -> (string?, DecodeError?),
} = nil :: any

return hex
