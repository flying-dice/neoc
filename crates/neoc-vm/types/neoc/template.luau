--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/template")`.

--- The kinds of `CompileError`.
export type CompileErrorKind = "syntax" | "too_complex" | "unsupported"

--- Why a template was not compiled.
export type CompileError =
	--- The source is not a template: an unclosed tag or block, a word that is not the language's.
	{ kind: "syntax", reason: string, message: string, op: string }
	--- The template nests deeper than can be rendered safely: blocks, brackets or operators in one tag, or
	--- the macro calls it makes.
	| { kind: "too_complex", reason: string, message: string, op: string }
	--- The template uses what this module refuses: `include`, `import` or `extends`, or a macro call as an
	--- operand of arithmetic or of an ordering comparison.
	| { kind: "unsupported", reason: string, message: string, op: string }

--- The kinds of `FilterError`.
export type FilterErrorKind = "empty_name"

--- Why a filter was not added.
export type FilterError =
	--- The name is empty.
	{ kind: "empty_name", message: string, op: string }

--- The kinds of `RenderError`.
export type RenderErrorKind = "syntax" | "too_complex" | "unsupported" | "failed" | "recursion_limit" | "recursive_render" | "engine_panic"

--- Why a template was not rendered. `syntax`, `too_complex` and `unsupported` come from the one-shot `render`
--- alone: a compiled template is past them.
export type RenderError =
	--- The source is not a template.
	{ kind: "syntax", reason: string, message: string, op: string }
	--- The template nests deeper than can be rendered safely.
	| { kind: "too_complex", reason: string, message: string, op: string }
	--- The template uses what this module refuses.
	| { kind: "unsupported", reason: string, message: string, op: string }
	--- The render failed on its data: a variable the context does not have, a filter that does not exist or
	--- that failed, a value of the wrong type.
	| { kind: "failed", reason: string, message: string, op: string }
	--- A macro called itself deeper than the stack allows.
	| { kind: "recursion_limit", reason: string, message: string, op: string }
	--- A filter rendered a template while one was being rendered.
	| { kind: "recursive_render", message: string, op: string }
	--- The engine panicked on this template and its data.
	| { kind: "engine_panic", reason: string, message: string, op: string }

--- How a one-shot render writes its values.
export type RenderOptions = {
	--- Escape HTML in every value written (`<` as `&lt;`), a filter's output included; `| safe` leaves one raw. Default: `false`.
	autoescape: boolean?,
}

--- A compiled template. `tostring` names it.
export type Template = {
	--- Render the template with `context` as its variables.
	---
	--- ```luau
	--- local greeting = assert(template.compile("Hi {{ who }}"))
	--- assert(greeting:render({ who = "Skywarp" }) == "Hi Skywarp")
	--- ```
	render: (self: Template, context: { [string]: any }) -> (string?, RenderError?),
}

local template: {
	--- Parse `source` once, for a template that is rendered many times.
	compile: (source: string) -> (Template?, CompileError?),
	--- Parse `source` and render it with `context` as its variables.
	---
	--- ```luau
	--- assert(template.render("Hello, {{ name }}!", { name = "world" }) == "Hello, world!")
	--- assert(template.render("{{ s }}", { s = "<b>" }, { autoescape = true }) == "&lt;b&gt;")
	--- local _, err = template.render("{{ missing }}", {})
	--- assert(err ~= nil and err.kind == "failed")
	--- ```
	render: (source: string, context: { [string]: any }, options: RenderOptions?) -> (string?, RenderError?),
	--- Make `filter` the filter `name` of every later render in this VM, a compiled template's included. It is
	--- given the value being filtered and the filter's named arguments (`{{ price | money(digits=2) }}`), and
	--- returns the value to write; what it raises fails the render.
	---
	--- ```luau
	--- template.add_filter("shout", function(value)
	---     return string.upper(tostring(value))
	--- end)
	--- assert(template.render("{{ s | shout }}", { s = "loud" }) == "LOUD")
	--- ```
	add_filter: (name: string, filter: (value: any, args: { [string]: any }) -> ...any) -> (boolean?, FilterError?),
} = nil :: any

return template
