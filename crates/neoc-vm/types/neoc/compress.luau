--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/compress")`.

--- The kinds of `DecodeError`.
export type DecodeErrorKind = "empty" | "max_size_zero" | "too_large" | "corrupt"

--- Why data was not decompressed.
export type DecodeError =
	--- There is no input: no format's stream is empty.
	{ kind: "empty", message: string, op: string }
	--- `max_size` is 0, which no output fits.
	| { kind: "max_size_zero", message: string, op: string }
	--- The output is more than `max_size` bytes.
	| { kind: "too_large", max_size: number, message: string, op: string }
	--- The input is not the format's, or is damaged.
	| { kind: "corrupt", format: Format, reason: string, message: string, op: string }

--- How `decode` decompresses.
export type DecodeOptions = {
	--- The most bytes it writes; more is an error. When not given: 256 MiB.
	max_size: number?,
}

--- The kinds of `EncodeError`.
export type EncodeErrorKind = "level_out_of_range" | "failed"

--- Why data was not compressed.
export type EncodeError =
	--- The format has no such level.
	{ kind: "level_out_of_range", format: Format, level: number, min: number, max: number, message: string, op: string }
	--- The encoder failed.
	| { kind: "failed", reason: string, message: string, op: string }

--- How `encode` compresses.
export type EncodeOptions = {
	--- How hard to compress: higher is smaller and slower. Its range and the level used when not given are
	--- the format's.
	level: number?,
}

--- A compression format.
--- - `gzip`: gzip (RFC 1952): levels 0 to 9, 6 when not given.
--- - `zlib`: zlib (RFC 1950): levels 0 to 9, 6 when not given.
--- - `zstd`: Zstandard: levels 1 to 22, 3 when not given.
--- - `brotli`: Brotli: levels 0 to 11, 6 when not given.
export type Format = "gzip" | "zlib" | "zstd" | "brotli"

local compress: {
	--- Compress `data`.
	---
	--- ```luau
	--- local packed = assert(compress.encode("gzip", string.rep("abc", 1000), { level = 9 }))
	--- assert(#packed < 100)
	--- assert(compress.decode("gzip", packed) == string.rep("abc", 1000))
	--- ```
	encode: (format: Format, data: string | buffer, options: EncodeOptions?) -> (string?, EncodeError?),
	--- Decompress `data`, which was compressed as `format`.
	---
	--- ```luau
	--- local packed = assert(compress.encode("zstd", string.rep("a", 1000)))
	--- local _, err = compress.decode("zstd", packed, { max_size = 10 })
	--- assert(err ~= nil and err.kind == "too_large")
	--- ```
	decode: (format: Format, data: string | buffer, options: DecodeOptions?) -> (string?, DecodeError?),
} = nil :: any

return compress
