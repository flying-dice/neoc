--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/pkey")`.

--- A signature scheme.
--- - `ed25519`: Ed25519 (64-byte signatures). The modern default.
--- - `ecdsa-p256`: ECDSA over NIST P-256 with SHA-256, signatures as fixed 64-byte `r||s` (JOSE ES256).
--- - `rsa-pss-sha256`: RSA-PSS with SHA-256 (2048-bit generated keys).
--- - `rsa-pkcs1v15-sha256`: RSA PKCS#1 v1.5 with SHA-256 (2048-bit generated keys).
export type Algorithm = "ed25519" | "ecdsa-p256" | "rsa-pss-sha256" | "rsa-pkcs1v15-sha256"

--- A private key, which signs. Clones share one key.
---
--- ```luau
--- local pair = assert(pkey.KeyPair.generate("ed25519"))
--- local signature = assert(pair:sign("message"))
--- assert(pair:public_key():verify("message", signature))
--- ```
export type KeyPair = {
	--- The algorithm this key is for. Read-only.
	algorithm: Algorithm,
	--- The public half.
	public_key: (self: KeyPair) -> PublicKey,
	--- Sign `message`; the raw signature bytes.
	sign: (self: KeyPair, message: string | buffer) -> (string?, PkeyError?),
	--- The private key as a PKCS#8 PEM string (LF line endings).
	to_pem: (self: KeyPair) -> (string?, PkeyError?),
	--- The private key as PKCS#8 DER bytes.
	to_der: (self: KeyPair) -> (string?, PkeyError?),
}

--- The statics of `KeyPair`.
export type KeyPairStatics = {
	--- A fresh key pair. RSA keys are 2048-bit.
	generate: (algorithm: Algorithm) -> (KeyPair?, PkeyError?),
	--- Load a private key from a PKCS#8 PEM string. The algorithm is required: a plain RSA key does not
	--- record the scheme (PSS or PKCS#1 v1.5).
	from_pem: (algorithm: Algorithm, pem: string) -> (KeyPair?, PkeyError?),
	--- Load a private key from PKCS#8 DER bytes. The algorithm is required, as for `from_pem`.
	from_der: (algorithm: Algorithm, der: string | buffer) -> (KeyPair?, PkeyError?),
}

--- The kinds of `PkeyError`.
export type PkeyErrorKind = "invalid_key" | "generate_failed" | "sign_failed" | "encode_failed"

--- Why a key could not be made, loaded, used or written out.
export type PkeyError =
	--- The PEM or DER is not a valid key of the algorithm named (malformed, or a key of another algorithm).
	{ kind: "invalid_key", reason: string, message: string, op: string }
	--- A key could not be generated.
	| { kind: "generate_failed", reason: string, message: string, op: string }
	--- The backend refused to sign.
	| { kind: "sign_failed", reason: string, message: string, op: string }
	--- A key could not be written as PEM or DER.
	| { kind: "encode_failed", reason: string, message: string, op: string }

--- A public key, which verifies. Clones share one key.
export type PublicKey = {
	--- The algorithm this key is for. Read-only.
	algorithm: Algorithm,
	--- Whether `signature` is a valid signature over `message`: `false` for a wrong message, another key's
	--- signature, or one that is malformed.
	verify: (self: PublicKey, message: string | buffer, signature: string | buffer) -> boolean,
	--- The key as an SPKI PEM string (LF line endings).
	to_pem: (self: PublicKey) -> (string?, PkeyError?),
	--- The key as SPKI DER bytes.
	to_der: (self: PublicKey) -> (string?, PkeyError?),
}

--- The statics of `PublicKey`.
export type PublicKeyStatics = {
	--- Load a public key from an SPKI PEM string.
	from_pem: (algorithm: Algorithm, pem: string) -> (PublicKey?, PkeyError?),
	--- Load a public key from SPKI DER bytes.
	from_der: (algorithm: Algorithm, der: string | buffer) -> (PublicKey?, PkeyError?),
}

local pkey: {
	KeyPair: KeyPairStatics,
	PublicKey: PublicKeyStatics,
	--- Every supported algorithm, Ed25519 first.
	algorithms: () -> { Algorithm },
} = nil :: any

return pkey
