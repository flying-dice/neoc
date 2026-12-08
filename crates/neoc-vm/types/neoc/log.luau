--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/log")`.

--- How a line is written.
--- - `json`: One flat JSON object: `level`, `ts`, `msg`, then the fields.
--- - `text`: `ts [level] msg key=value ...`, for reading by eye.
export type Format = "json" | "text"

--- How serious a line is, least first. A logger writes the lines at its level and above.
--- - `trace`: The finest detail.
--- - `debug`: Detail for whoever debugs it.
--- - `info`: Normal operation.
--- - `warn`: Something to look at.
--- - `error`: Something failed.
--- - `off`: Nothing is written: a logger at this level is silent.
export type Level = "trace" | "debug" | "info" | "warn" | "error" | "off"

--- A logger: a level, a format, and the fields every one of its lines carries.
export type Logger = {
	--- A child logger: this one's level, format and fields, with `fields` over them. This logger is not
	--- changed.
	---
	--- ```luau
	--- local request = log.new({ level = "debug" }):with({ request_id = "abc" })
	--- request:info("query executed", { rows = 100 }) -- the line carries request_id
	--- ```
	with: (self: Logger, fields: { [string]: any }) -> Logger,
	--- Write a `trace` line, when this logger's level lets it.
	trace: (self: Logger, message: string, fields: { [string]: any }?) -> (),
	--- Write a `debug` line, when this logger's level lets it.
	debug: (self: Logger, message: string, fields: { [string]: any }?) -> (),
	--- Write an `info` line, when this logger's level lets it.
	info: (self: Logger, message: string, fields: { [string]: any }?) -> (),
	--- Write a `warn` line, when this logger's level lets it.
	warn: (self: Logger, message: string, fields: { [string]: any }?) -> (),
	--- Write an `error` line, unless this logger is `off`.
	error: (self: Logger, message: string, fields: { [string]: any }?) -> (),
}

--- How a logger is made.
export type LoggerOptions = {
	--- The least serious level it writes. When not given: `info`.
	level: Level?,
	--- How it writes a line. When not given: `json`.
	format: Format?,
}

local log: {
	--- A logger of its own level and format.
	---
	--- ```luau
	--- local logger = log.new({ level = "debug", format = "text" })
	--- logger:debug("cache warmed", { entries = 12 })
	--- ```
	new: (options: LoggerOptions?) -> Logger,
	--- Write a `trace` line through the default logger, whose level is `info`: nothing is written.
	trace: (message: string, fields: { [string]: any }?) -> (),
	--- Write a `debug` line through the default logger, whose level is `info`: nothing is written.
	debug: (message: string, fields: { [string]: any }?) -> (),
	--- Write an `info` line through the default logger (JSON, to stderr).
	---
	--- ```luau
	--- log.info("request handled", { method = "GET", status = 200 })
	--- ```
	info: (message: string, fields: { [string]: any }?) -> (),
	--- Write a `warn` line through the default logger.
	warn: (message: string, fields: { [string]: any }?) -> (),
	--- Write an `error` line through the default logger.
	error: (message: string, fields: { [string]: any }?) -> (),
} = nil :: any

return log
