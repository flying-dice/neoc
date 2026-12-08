--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/args")`.

--- The kinds of `ArgsError`.
export type ArgsErrorKind = "invalid_config" | "unknown_argument" | "invalid_value" | "missing_required" | "missing_subcommand" | "invalid_subcommand" | "conflict" | "usage"

--- Why arguments could not be read, or a help text written.
export type ArgsError =
	--- The config describes no command line: two flags with one name or one short, a reserved name, a short
	--- that is not one usable character, a subcommand that cannot be named so.
	{ kind: "invalid_config", reason: string, message: string, op: string }
	--- An argument is a flag the command does not have.
	| { kind: "unknown_argument", text: string, message: string, op: string }
	--- A flag's value is not what the flag takes (`--count=abc`), or is missing.
	| { kind: "invalid_value", text: string, message: string, op: string }
	--- A required flag was not given.
	| { kind: "missing_required", text: string, message: string, op: string }
	--- The config has subcommands and none was given.
	| { kind: "missing_subcommand", text: string, message: string, op: string }
	--- The subcommand given is not one the config has.
	| { kind: "invalid_subcommand", text: string, message: string, op: string }
	--- A flag that takes one value was given twice.
	| { kind: "conflict", text: string, message: string, op: string }
	--- Anything else clap refuses.
	| { kind: "usage", text: string, message: string, op: string }

--- A command line: the program's name, its flags, and its subcommands.
export type Config = {
	--- The program's name, for the help and the usage line.
	name: string,
	--- What the help says the program does.
	description: string?,
	--- The flags, in the order the help shows them.
	flags: { Flag }?,
	--- The subcommands by name. With any, one of them must be given, and the positional arguments are the
	--- subcommand's.
	subcommands: { [string]: SubcommandConfig }?,
}

--- A flag a command takes. Its `type` says what its value is.
export type Flag =
	--- A flag that is `true` when given and `false` when not.
	{ type: "boolean", name: string, short: string?, desc: string? }
	--- A flag that takes text: `--out file` or `--out=file`.
	| { type: "string", name: string, short: string?, desc: string?, default: string?, required: boolean?, multiple: boolean? }
	--- A flag that takes a number: `--count 3`, `--count=-7`.
	| { type: "number", name: string, short: string?, desc: string?, default: number?, required: boolean?, multiple: boolean? }

--- What a flag was given: by its `type`, and a list when the flag is `multiple`.
export type FlagValue = boolean | number | string | { number } | { string }

--- What `parse` read.
export type Outcome =
	--- The arguments were read.
	{ kind: "parsed", flags: { [string]: FlagValue }, positional: { string }, rest: { string }, subcommand: Subcommand? }
	--- `--help` or `-h` was given: nothing else was checked, and this is the text to show.
	| { kind: "help", text: string }

--- The subcommand that was given, and what it was given.
export type Subcommand = {
	--- Its name.
	name: string,
	--- Its flags by name. A string or number flag that was not given and has no default is not there.
	flags: { [string]: FlagValue },
	--- Its arguments that are not flags, in order.
	positional: { string },
	--- Everything after `--`, as it is.
	rest: { string },
}

--- A subcommand: its own flags, and its own positional arguments.
export type SubcommandConfig = {
	--- What the help says of it.
	description: string?,
	--- Its flags, in the order the help shows them.
	flags: { Flag }?,
}

local args: {
	--- Read `argv` against `config`.
	---
	--- ```luau
	--- local parsed = assert(args.parse({ "--verbose", "--out=a.txt", "in.txt" }, {
	---     name = "tool",
	---     flags = {
	---         { name = "verbose", short = "v", type = "boolean" },
	---         { name = "out", type = "string", default = "stdout" },
	---     },
	--- }))
	--- if parsed.kind == "help" then
	---     print(parsed.text)
	--- else
	---     assert(parsed.flags.verbose == true and parsed.flags.out == "a.txt")
	---     assert(parsed.positional[1] == "in.txt")
	--- end
	--- ```
	parse: (argv: { string }, config: Config) -> (Outcome?, ArgsError?),
	--- The help text of `config`, as `--help` shows it.
	help: (config: Config) -> (string?, ArgsError?),
} = nil :: any

return args
