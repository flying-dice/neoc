--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/hmac")`.

--- The digest a MAC is built on.
--- - `sha256`: HMAC-SHA-256 (32-byte tag).
--- - `sha384`: HMAC-SHA-384 (48-byte tag).
--- - `sha512`: HMAC-SHA-512 (64-byte tag).
export type Algorithm = "sha256" | "sha384" | "sha512"

--- A running MAC. `digest` does not consume it: call it any time, and keep calling `update` after.
--- Clones share one state. Spans never see the key or the data.
---
--- ```luau
--- local m = hmac.Hmac.new("sha256", "secret")
--- m:update("hello "):update("world")
--- assert(hmac.verify(m:digest(), hmac.hmac("sha256", "secret", "hello world")))
--- ```
export type Hmac = {
	--- The algorithm this MAC runs. Read-only.
	algorithm: Algorithm,
	--- Feed `data` into the MAC; the MAC itself, to chain calls.
	update: (self: Hmac, data: string | buffer) -> Hmac,
	--- The tag of everything fed so far, as raw bytes.
	digest: (self: Hmac) -> string,
}

--- The statics of `Hmac`.
export type HmacStatics = {
	--- Start an incremental MAC under `key`.
	new: (algorithm: Algorithm, key: string | buffer) -> Hmac,
}

local hmac: {
	Hmac: HmacStatics,
	--- The tag of `data` under `algorithm` and `key`, as raw bytes.
	---
	--- ```luau
	--- local hex = require("@neoc/hex")
	--- local tag = hmac.hmac("sha256", "Jefe", "what do ya want for nothing?")
	--- assert(hex.encode(tag) == "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843")
	--- ```
	hmac: (algorithm: Algorithm, key: string | buffer, data: string | buffer) -> string,
	--- Whether two tags are equal, compared in constant time: the time taken does not depend on where they differ.
	--- Tags of different lengths are not equal (a length is not secret).
	verify: (a: string | buffer, b: string | buffer) -> boolean,
	--- Every supported algorithm.
	algorithms: () -> { Algorithm },
} = nil :: any

return hmac
