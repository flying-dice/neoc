--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-types --lib
-- The types of `require("@neoc/tracing")`.

--- How detailed an event or a span is, finest first. The host keeps what its filter lets through (`info` and
--- above unless it was told otherwise).
--- - `trace`: The finest detail.
--- - `debug`: Detail for whoever debugs it.
--- - `info`: Normal operation.
--- - `warn`: Something to look at.
--- - `error`: Something failed.
export type Level = "trace" | "debug" | "info" | "warn" | "error"

--- A span: a named stretch of the script's work, with fields, in the span it was opened in. Run work in it with
--- `in_scope`; record more on it with `record`.
export type Span = {
	--- Record `value` under `key` on the span, as `tracing`'s `Span::record` does. Nothing happens once the span
	--- has ended.
	---
	--- ```luau
	--- local span = tracing.span("import")
	--- span:in_scope(function()
	---     span:record("rows", 10)
	--- end)
	--- ```
	record: (self: Span, key: string, value: any) -> (),
	--- Run `body` in the span and end the span: what `body` does (the events it writes, the spans it opens, the
	--- tasks it starts) is in this span. Gives what `body` returned; what it raises is recorded as the span's
	--- failure and raised again. A span is put in scope once: a second call runs `body` outside any span of its
	--- own.
	---
	--- ```luau
	--- local units = tracing.span("list units", { scope = "system" }):in_scope(function()
	---     return listUnits()
	--- end)
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	in_scope: (self: Span, body: () -> ...any) -> unknown,
}

--- How a span is opened.
export type SpanOptions = {
	--- How detailed it is. When not given: `info`.
	level: Level?,
}

local tracing: {
	--- Open a span named `name` with `fields`, in the span the script is in now. It starts now; put work in it with
	--- `in_scope`.
	---
	--- ```luau
	--- local parsed = tracing.span("parse units", { n = #raw }):in_scope(function()
	---     return parse(raw)
	--- end)
	--- ```
	span: (name: string, fields: { [string]: any }?, options: SpanOptions?) -> Span,
	--- Write a `trace` event in the span the script is in now.
	trace: (message: string, fields: { [string]: any }?) -> (),
	--- Write a `debug` event in the span the script is in now.
	debug: (message: string, fields: { [string]: any }?) -> (),
	--- Write an `info` event in the span the script is in now.
	---
	--- ```luau
	--- tracing.info("read the overview", { units = 212 })
	--- ```
	info: (message: string, fields: { [string]: any }?) -> (),
	--- Write a `warn` event in the span the script is in now.
	warn: (message: string, fields: { [string]: any }?) -> (),
	--- Write an `error` event in the span the script is in now.
	---
	--- ```luau
	--- local ok, err = pcall(restart, unit)
	--- if not ok then tracing.error("restart failed", { unit = unit, error = tostring(err) }) end
	--- ```
	error: (message: string, fields: { [string]: any }?) -> (),
} = nil :: any

return tracing
