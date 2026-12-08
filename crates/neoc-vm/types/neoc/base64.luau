--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/base64")`.

--- The kinds of `DecodeError`.
export type DecodeErrorKind = "invalid_byte" | "invalid_length" | "invalid_last_symbol" | "invalid_padding"

--- Why a string is not valid base64 in the alphabet and padding the function reads.
export type DecodeError =
	--- A character that is not in the alphabet.
	{ kind: "invalid_byte", offset: number, byte: number, message: string, op: string }
	--- The number of characters cannot be base64 (one more than a multiple of 4, say).
	| { kind: "invalid_length", length: number, message: string, op: string }
	--- The last character has bits set that the data does not use.
	| { kind: "invalid_last_symbol", offset: number, byte: number, message: string, op: string }
	--- The `=` padding is missing, in excess, or where the alphabet has none.
	| { kind: "invalid_padding", message: string, op: string }

local base64: {
	--- Encode `input` using the standard alphabet (A-Z, a-z, 0-9, +, /) with `=` padding.
	---
	--- ```luau
	--- assert(base64.encode("hello") == "aGVsbG8=")
	--- ```
	encode: (input: string | buffer) -> string,
	--- Encode using the standard alphabet without `=` padding.
	encode_no_pad: (input: string | buffer) -> string,
	--- Encode using the URL-safe alphabet (`-` and `_` instead of `+` and `/`), with `=` padding.
	encode_url_safe: (input: string | buffer) -> string,
	--- Encode using the URL-safe alphabet without padding.
	encode_url_safe_no_pad: (input: string | buffer) -> string,
	--- Decode a standard-alphabet base64 string back to raw bytes.
	---
	--- ```luau
	--- local data = assert(base64.decode("aGVsbG8="))
	--- assert(data == "hello")
	--- local _, err = base64.decode("not*base64!")
	--- assert(err ~= nil and err.kind == "invalid_byte")
	--- ```
	decode: (input: string | buffer) -> (string?, DecodeError?),
	--- Decode standard-alphabet base64 that has no padding.
	decode_no_pad: (input: string | buffer) -> (string?, DecodeError?),
	--- Decode URL-safe base64 with padding.
	decode_url_safe: (input: string | buffer) -> (string?, DecodeError?),
	--- Decode URL-safe base64 without padding.
	decode_url_safe_no_pad: (input: string | buffer) -> (string?, DecodeError?),
} = nil :: any

return base64
