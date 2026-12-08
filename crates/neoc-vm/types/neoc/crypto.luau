--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/crypto")`.

--- An AEAD cipher.
--- - `aes_128_gcm`: AES-128 in Galois/Counter Mode (16-byte key).
--- - `aes_256_gcm`: AES-256 in Galois/Counter Mode (32-byte key).
--- - `chacha20_poly1305`: ChaCha20-Poly1305, RFC 8439 (32-byte key).
export type Algorithm = "aes_128_gcm" | "aes_256_gcm" | "chacha20_poly1305"

--- The kinds of `CryptoError`.
export type CryptoErrorKind = "invalid_key_length" | "invalid_nonce_length" | "ciphertext_too_short" | "decryption_failed" | "encryption_failed"

--- Why a message could not be encrypted or decrypted.
export type CryptoError =
	--- The key is not the length the algorithm takes (`key_size`).
	{ kind: "invalid_key_length", expected: number, got: number, message: string, op: string }
	--- The nonce is not 12 bytes (`nonce_size`).
	| { kind: "invalid_nonce_length", expected: number, got: number, message: string, op: string }
	--- The ciphertext is shorter than the authentication tag, so it cannot be one.
	| { kind: "ciphertext_too_short", minimum: number, got: number, message: string, op: string }
	--- The tag did not verify: the key, the nonce, the AAD or the ciphertext is not the one used to encrypt.
	--- Which one is deliberately not said.
	| { kind: "decryption_failed", message: string, op: string }
	--- The backend refused to encrypt (in practice, a message too long for memory).
	| { kind: "encryption_failed", reason: string, message: string, op: string }

local crypto: {
	--- Encrypt `plaintext` and authenticate it together with the optional `aad` (data that is sent in the clear and
	--- must match at decrypt time). The result is the encrypted message followed by the 16-byte tag. Leaving `aad`
	--- out is the same as an empty one.
	---
	--- ```luau
	--- local random = require("@neoc/random")
	--- local key = assert(random.random_bytes(crypto.key_size("aes_256_gcm")))
	--- local nonce = assert(random.random_bytes(crypto.nonce_size("aes_256_gcm")))
	--- local sealed = assert(crypto.encrypt("aes_256_gcm", key, nonce, "attack at dawn", "header"))
	--- assert(assert(crypto.decrypt("aes_256_gcm", key, nonce, sealed, "header")) == "attack at dawn")
	--- local _, err = crypto.decrypt("aes_256_gcm", key, nonce, sealed, "other header")
	--- assert(err ~= nil and err.kind == "decryption_failed")
	--- ```
	encrypt: (algorithm: Algorithm, key: string | buffer, nonce: string | buffer, plaintext: string | buffer, aad: (string | buffer)?) -> (string?, CryptoError?),
	--- Decrypt `ciphertext` (with its trailing tag), requiring `aad` to be the value bound when it was encrypted.
	decrypt: (algorithm: Algorithm, key: string | buffer, nonce: string | buffer, ciphertext: string | buffer, aad: (string | buffer)?) -> (string?, CryptoError?),
	--- Every supported algorithm.
	algorithms: () -> { Algorithm },
	--- The key length `algorithm` takes, in bytes.
	key_size: (algorithm: Algorithm) -> number,
	--- The nonce length `algorithm` takes, in bytes.
	nonce_size: (algorithm: Algorithm) -> number,
	--- The length of the authentication tag `encrypt` appends to the ciphertext, in bytes.
	tag_size: (algorithm: Algorithm) -> number,
} = nil :: any

return crypto
