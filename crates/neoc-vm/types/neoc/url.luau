--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/url")`.

--- A base URL for `resolve`: a `Url`, or text that is one.
export type Base = Url | string

--- One `key=value` of a query string.
export type QueryPair = {
	--- The key, decoded.
	key: string,
	--- The value, decoded.
	value: string,
}

--- Which characters `encode` leaves alone: the WHATWG percent-encode sets.
--- - `component`: Everything but `A-Za-z0-9-_.~`: what `encodeURIComponent` does, safe for any string fragment.
--- - `path`: What a URL path leaves alone: encodes control characters, space, `"`, `#`, `<`, `>`, `?`, `` ` ``, `{`, `}`.
--- - `query`: What a query string leaves alone: encodes control characters, space, `"`, `#`, `<`, `>`.
--- - `fragment`: What a fragment leaves alone: encodes control characters, space, `"`, `<`, `>`, `` ` ``.
export type Set = "component" | "path" | "query" | "fragment"

--- An absolute URL, immutable: the `with_*` methods return a changed copy. `tostring` gives the canonical
--- form.
export type Url = {
	--- The scheme, lower-cased (`https`). Read-only.
	scheme: string,
	--- The username, or an empty string. Read-only.
	username: string,
	--- The password, or `nil`. Read-only.
	password: string?,
	--- The host, or `nil` for a URL without one. Read-only.
	host: string?,
	--- The explicit port, or `nil` when it is the scheme's default. Read-only.
	port: number?,
	--- The percent-encoded path. Read-only.
	path: string,
	--- The query string without the `?`, or `nil`. Read-only.
	query: string?,
	--- The fragment without the `#`, or `nil`. Read-only.
	fragment: string?,
	--- The serialised origin (`https://example.com:8443`), or `"null"` for an opaque one. Read-only.
	origin: string,
	--- The whole URL as text. Read-only.
	href: string,
	--- `true` when `other` is the same URL.
	equals: (self: Url, other: Url) -> boolean,
	--- Resolve `reference` against this URL by the RFC 3986 section 5 rules.
	---
	--- ```luau
	--- local base = assert(url.parse("https://example.com/dir/page"))
	--- assert(tostring((assert(base:resolve("other")))) == "https://example.com/dir/other")
	--- ```
	resolve: (self: Url, reference: string) -> (Url?, UrlError?),
	--- A copy with the scheme replaced. The spec refuses most swaps between special schemes (`https`, `ws`,
	--- ...) and the others.
	with_scheme: (self: Url, scheme: string) -> (Url?, UrlError?),
	--- A copy with the host replaced.
	with_host: (self: Url, host: string) -> (Url?, UrlError?),
	--- A copy with the port replaced, or cleared when `nil`.
	with_port: (self: Url, port: number?) -> (Url?, UrlError?),
	--- A copy with the path replaced; it is re-encoded against the WHATWG path set.
	with_path: (self: Url, path: string) -> Url,
	--- A copy with the query string replaced, or cleared when `nil`.
	with_query: (self: Url, query: string?) -> Url,
	--- A copy with the fragment replaced, or cleared when `nil`.
	with_fragment: (self: Url, fragment: string?) -> Url,
	--- The query pairs in order, repeated keys included.
	query_pairs: (self: Url) -> { QueryPair },
	--- The query as a map. A repeated key keeps its **last** value (`?a=1&a=2` is `{ a = "2" }`), like
	--- `Object.fromEntries(new URLSearchParams(...))`; use `query_pairs` to see every value.
	query_map: (self: Url) -> { [string]: string },
}

--- The statics of `Url`.
export type UrlStatics = {
	--- Parse an absolute URL.
	---
	--- ```luau
	--- local u = assert(url.Url.parse("https://ada:secret@example.com:8443/a/b?x=1#frag"))
	--- assert(u.host == "example.com" and u.port == 8443 and u.query == "x=1")
	--- local _, err = url.Url.parse("not a url")
	--- assert(err ~= nil and err.kind == "invalid_url")
	--- ```
	parse: (input: string) -> (Url?, UrlError?),
}

--- The kinds of `UrlError`.
export type UrlErrorKind = "invalid_url" | "cannot_resolve" | "invalid_scheme" | "invalid_host" | "cannot_set_port" | "invalid_utf8"

--- Why a URL operation failed.
export type UrlError =
	--- The text is not an absolute URL.
	{ kind: "invalid_url", input: string, reason: string, message: string, op: string }
	--- A reference could not be resolved against the base.
	| { kind: "cannot_resolve", reference: string, reason: string, message: string, op: string }
	--- The scheme is not valid, or the spec does not allow this URL's scheme to change to it (special and
	--- non-special schemes do not swap).
	| { kind: "invalid_scheme", scheme: string, message: string, op: string }
	--- The host is not valid for this URL.
	| { kind: "invalid_host", host: string, reason: string, message: string, op: string }
	--- This URL cannot have a port (it has no host, or its scheme is `file`).
	| { kind: "cannot_set_port", message: string, op: string }
	--- The percent-decoded bytes are not UTF-8.
	| { kind: "invalid_utf8", reason: string, message: string, op: string }

local url: {
	Url: UrlStatics,
	--- Parse an absolute URL; the same as `Url.parse`.
	---
	--- ```luau
	--- local u = assert(url.parse("https://example.com/a%20b?x=1"))
	--- assert(u.path == "/a%20b" and tostring(u) == "https://example.com/a%20b?x=1")
	--- ```
	parse: (input: string) -> (Url?, UrlError?),
	--- Resolve a reference against `base` (a `Url` or text) by the RFC 3986 section 5 rules.
	---
	--- ```luau
	--- assert(tostring((assert(url.resolve("https://example.com/dir/page", "?q=1")))) == "https://example.com/dir/page?q=1")
	--- ```
	resolve: (base: Base, reference: string) -> (Url?, UrlError?),
	--- Percent-encode `input` against `set` (`"component"` when not given).
	---
	--- ```luau
	--- assert(url.encode("hello world!/?") == "hello%20world%21%2F%3F")
	--- assert(url.encode("a b?c", "path") == "a%20b%3Fc")
	--- ```
	encode: (input: string, set: Set?) -> string,
	--- Percent-decode `input`. `+` stays `+` (it is a space only in a form-encoded query: see `decode_query`).
	--- The decoded bytes must be UTF-8.
	---
	--- ```luau
	--- assert(assert(url.decode("hello%20world%21")) == "hello world!")
	--- ```
	decode: (input: string) -> (string?, UrlError?),
	--- Form-encode query pairs into a query string, in order; a space is `+`.
	---
	--- ```luau
	--- local q = url.encode_query({ { key = "name", value = "ada lovelace" }, { key = "role", value = "a/b" } })
	--- assert(q == "name=ada+lovelace&role=a%2Fb")
	--- ```
	encode_query: (pairs: { QueryPair }) -> string,
	--- Parse an `application/x-www-form-urlencoded` payload into its pairs, in order; `+` is a space.
	---
	--- ```luau
	--- local pairs = url.decode_query("name=ada+lovelace&role=a%2Fb")
	--- assert(pairs[1].value == "ada lovelace" and pairs[2].value == "a/b")
	--- ```
	decode_query: (input: string) -> { QueryPair },
} = nil :: any

return url
