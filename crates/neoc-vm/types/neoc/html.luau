--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/html")`.

local html: {
	--- `text` with `&`, `<`, `>`, `"` and `'` written as entities: safe as HTML text and inside a quoted attribute.
	---
	--- ```luau
	--- assert(html.escape('<a href="x">it\'s</a>') == "&lt;a href=&quot;x&quot;&gt;it&apos;s&lt;/a&gt;")
	--- ```
	escape: (text: string) -> string,
	--- `text` with the five entities and numeric references (`&#65;`, `&#x41;`) read back, in one pass. Anything
	--- else that starts with `&` passes through unchanged: other named entities (`&copy;`), a reference to NUL, to
	--- a surrogate or past U+10FFFF, one without its `;`.
	---
	--- ```luau
	--- assert(html.unescape("&lt;b&gt; &#65;&#x42; &copy; &amp;lt;") == "<b> AB &copy; &lt;")
	--- ```
	unescape: (text: string) -> string,
} = nil :: any

return html
