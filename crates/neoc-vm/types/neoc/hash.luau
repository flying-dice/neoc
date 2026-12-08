--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/hash")`.

--- A hash function.
--- - `sha256`: SHA-256 (32 bytes).
--- - `sha384`: SHA-384 (48 bytes).
--- - `sha512`: SHA-512 (64 bytes).
--- - `sha3_256`: SHA3-256 (32 bytes).
--- - `sha3_512`: SHA3-512 (64 bytes).
--- - `blake3`: BLAKE3 (32 bytes).
--- - `xxh3`: XXH3, 64-bit, not cryptographic (8 bytes).
--- - `xxh64`: XXH64 with seed 0, not cryptographic (8 bytes).
--- - `md5`: MD5 (16 bytes). Broken; for interop only.
--- - `sha1`: SHA-1 (20 bytes). Broken; for interop only.
export type Algorithm = "sha256" | "sha384" | "sha512" | "sha3_256" | "sha3_512" | "blake3" | "xxh3" | "xxh64" | "md5" | "sha1"

--- A running hash. `digest` does not consume it: call it any time, and keep calling `update` after.
--- Clones share one state.
---
--- ```luau
--- local h = hash.Hasher.new("sha256")
--- h:update("hello "):update("world")
--- assert(h:digest() == hash.hash("sha256", "hello world"))
--- ```
export type Hasher = {
	--- The algorithm this hasher runs. Read-only.
	algorithm: Algorithm,
	--- Feed `data` into the digest; the hasher itself, to chain calls.
	update: (self: Hasher, data: string) -> Hasher,
	--- The digest of everything fed so far, as raw bytes.
	digest: (self: Hasher) -> string,
}

--- The statics of `Hasher`.
export type HasherStatics = {
	--- Start an incremental hash.
	new: (algorithm: Algorithm) -> Hasher,
}

local hash: {
	Hasher: HasherStatics,
	--- The digest of `data` under `algorithm`, as raw bytes.
	---
	--- ```luau
	--- local hex = require("@neoc/hex")
	--- assert(hex.encode(hash.hash("md5", "abc")) == "900150983cd24fb0d6963f7d28e17f72")
	--- ```
	hash: (algorithm: Algorithm, data: string) -> string,
	--- Every supported algorithm.
	algorithms: () -> { Algorithm },
} = nil :: any

return hash
