--!nonstrict
-- Tests of the kit's own logic that need no image: the `lute` reference kind and doctor's name rules.
--
--   scripts/lute.sh run tooling/module-kit/test_neoc_kit.luau [filter]
--
-- Run on the pinned Lute (scripts/lute.sh; in the kit image, /opt/kit/lute). smoke.sh runs them inside the image too.
-- Lute and neoc are stood in for by small shell scripts, so nothing here builds or downloads anything. The tests that
-- check the kit against neoc itself (the built-in names, the resolver's reserved namespaces, the harness under neoc) run
-- the neoc that KIT_NEOC names (default `neoc` on PATH, the image's) and are skipped, saying so, when there is none; they
-- read neoc's sources from the checkout this file is in, and are skipped when it is not a NeoC checkout.
-- The exit status is 1 when a case fails.

local process = require("@lute/process")
local reporter = require("@std/test/reporter")
local runner = require("@std/test/runner")
local test = require("@std/test")

local K = require("./kit")
local json = K.json
local P = K.path
local regex = K.regex

local HERE = P.dirname(P.resolve(process.args[1] or "tooling/module-kit/test_neoc_kit.luau"))
local CHECKOUT = P.dirname(P.dirname(HERE))
local FILTER = process.args[2]

-- ------------------------------------------------------------------------------------------------ test support

local function fail(message: string)
	error({ kind = "AssertionError", message = message }, 0)
end

local function show(value): string
	if type(value) == "table" then
		return json.dumps(value)
	end
	return tostring(value)
end

local function same(x, y): boolean
	if type(x) ~= "table" or type(y) ~= "table" then
		return x == y
	end
	for key, value in x do
		if not same(value, y[key]) then
			return false
		end
	end
	for key in y do
		if x[key] == nil then
			return false
		end
	end
	return true
end

local function eq(x, y, note: string?)
	if not same(x, y) then
		fail(`{note or "values differ"}: {show(x)} ~= {show(y)}`)
	end
end

local function ok(value, note: string?)
	if not value then
		fail(`{note or "expected a true value"}: {show(value)}`)
	end
end

local function contains(text, needle: string, note: string?)
	if type(text) ~= "string" or not string.find(text, needle, 1, true) then
		fail(`{note or "text lacks"} {K.repr(needle)} in {K.repr(tostring(text))}`)
	end
end

local function lacks(text, needle: string, note: string?)
	if type(text) == "string" and string.find(text, needle, 1, true) then
		fail(`{note or "text has"} {K.repr(needle)} in {K.repr(text)}`)
	end
end

local function matches(text: string, pattern: string, note: string?)
	if not regex.compile(pattern):search(text) then
		fail(`{note or "text does not match"} {pattern}: {K.repr(text)}`)
	end
end

local function nomatch(text: string, pattern: string)
	if regex.compile(pattern):search(text) then
		fail(`text matches {pattern}: {K.repr(text)}`)
	end
end

--- Runs `fn`; the error it raises is returned, and a run that does not raise fails the case.
local function raises(fn, ...)
	local succeeded, err = pcall(fn, ...)
	if succeeded then
		fail("expected an error, none was raised")
	end
	return err
end

local function raisesDrift(fn, ...)
	local err = raises(fn, ...)
	ok(K.is_drift(err), `expected a Drift, got {show(err)}`)
	return K.message(err)
end

local function raisesExit(fn, ...)
	local err = raises(fn, ...)
	ok(K.is_system_exit(err), `expected a SystemExit, got {show(err)}`)
	return K.message(err)
end

local skipped = {}

--- A skipped case says why (and passes: nothing was checked).
local function skip(name: string, reason: string)
	table.insert(skipped, `{name}: {reason}`)
end

local Ctx = {}
Ctx.__index = Ctx

local ISOLATED_VARIABLES = { "LUTE", "NEOC_ALLOW", "KIT_LUTE_NOT_MEASURED", "GITHUB_ACTIONS", "GITHUB_STEP_SUMMARY", "SPEC_BENCH_REPORT", "KIT_REFERENCE" }

-- A test that may set environment variables, patch the kit's functions and constants, and make files: all are put back.
local function newCtx(name: string)
	local self = setmetatable({ name = name, cleanups = {}, patches = {}, saved = {} }, Ctx)
	for key, value in K.environ do
		self.saved[key] = value
	end
	for _, variable in ISOLATED_VARIABLES do
		K.environ[variable] = nil
	end
	table.clear(K._LUTE_VERSIONS)
	table.clear(K._LUTE_DIGESTS)
	return self
end

function Ctx:cleanup(fn)
	table.insert(self.cleanups, fn)
end

function Ctx:finish()
	for index = #self.cleanups, 1, -1 do
		pcall(self.cleanups[index])
	end
	for index = #self.patches, 1, -1 do
		local patch = self.patches[index]
		patch.target[patch.key] = patch.old
	end
	table.clear(K.environ)
	for key, value in self.saved do
		K.environ[key] = value
	end
	table.clear(K._LUTE_VERSIONS)
	table.clear(K._LUTE_DIGESTS)
end

--- target[key] = value, put back when the case ends; returns the stand-in.
function Ctx:patch(target, key, value)
	table.insert(self.patches, { target = target, key = key, old = target[key] })
	target[key] = value
	return value
end

--- A function that records its calls (`calls`, each the list of its arguments) and answers `answer`
--- (a value, or a function of the arguments).
local function spy(answer)
	local self = { calls = {} }
	setmetatable(self, {
		__call = function(_, ...)
			table.insert(self.calls, { ... })
			if type(answer) == "function" then
				return answer(...)
			end
			return answer
		end,
	})
	return self
end

--- Standard output and standard error of the kit are kept for the case: `out()` and `err()` read them.
function Ctx:capture()
	local out, err = {}, {}
	self:patch(K, "out_write", function(text)
		table.insert(out, text)
	end)
	self:patch(K, "err_write", function(text)
		table.insert(err, text)
	end)
	return {
		out = function()
			return table.concat(out)
		end,
		err = function()
			return table.concat(err)
		end,
	}
end

function Ctx:tempdir(): string
	local root = K.mkdtemp("neoc-kit-test-")
	self:cleanup(function()
		K.rmtree(root)
	end)
	return root
end

--- Makes the parent folders and writes a text or byte file.
local function writeFile(path: string, text: string)
	K.mkdir_p(P.dirname(path))
	K.write_text(path, text)
end

local function readFile(path: string): string
	return K.read_bytes(path)
end

local function program(path: string, output: string, exitCode: number?): string
	writeFile(path, "#!/bin/sh\ncat <<'EOF'\n" .. output .. "\nEOF\nexit " .. tostring(exitCode or 0) .. "\n")
	K.chmod(path, "755")
	return path
end

-- A stand-in side is a shell script; where its output holds NONCE it prints the `nonce=` argument the kit gave it, as
-- `harness.lua` does in its completion record.
local NONCE = "@NONCE@"
local ECHO_NONCE = 'for word in "$@"; do case "$word" in nonce=*) nonce="${word#nonce=}";; esac; done\n'
local DONE = "neoc-kit-harness: done"

--- A stand-in for neoc, Lute or LuaJIT: it prints `version` when asked for it (--version, -v) and otherwise `output`,
--- after appending the folder it runs in and its arguments to the file `record`, if given.
local function runtime(path: string, output: string, version: string?, record: string?): string
	version = version or "1.0.0"
	local note = if record then `echo "$(basename "$PWD") $*" >> "{record}"\n` else ""
	writeFile(
		path,
		`#!/bin/sh\ncase "$1" in --version|-v) echo "{version}"; exit 0;; esac\n{note}{ECHO_NONCE}`
			.. `cat <<'EOF' | sed "s/{NONCE}/$nonce/"\n{output}\nEOF\n`
	)
	K.chmod(path, "755")
	return path
end

--- The harness's last line when it has run every operation.
local function finished(output: string): string
	local record = `{DONE} {NONCE}`
	return if output ~= "" then output .. "\n" .. record else record
end

--- What the harness prints for operations given as { name, seconds, check }, and its completion record.
local function lines(operations): string
	local out = {}
	for _, operation in operations do
		table.insert(out, `time {operation[1]} {operation[2]}\ncheck {operation[1]} {operation[3]}`)
	end
	return finished(table.concat(out, "\n"))
end

local function realNeoc(): string?
	return K.which(K.getenv("KIT_NEOC") or "neoc")
end

local function neocSource(path: string): string?
	local source = P.join(CHECKOUT, path)
	if not P.is_file(source) then
		return nil
	end
	return K.read_text(source)
end

local MODULE_TEMPLATE = '[module]\nname = "%s"\npath = ".."\n%s\n'
local function MODULE(name: string, extra: string?): string
	return string.format(MODULE_TEMPLATE, name, extra or "")
end
local function LUTE_REFERENCE(extra: string?, name: string?): string
	return `[[reference]]\nname = "{name or "lute-json"}"\nkind = "lute"\n{extra or ""}\n`
end
local STUB = {
	report = function()
		return {}
	end,
	describe = function()
		return "kit"
	end,
}

--- A throwaway module folder: bench/kit.toml and what it names. `files` maps paths below the root to their text.
local function newModule(ctx, kitToml: string, files)
	local module = {}
	module.root = ctx:tempdir()
	module.dir = module.root .. "/bench"
	K.mkdir_p(module.dir)
	if not string.find(kitToml, "[[reference]]", 1, true) then -- the kit reads at least one reference
		kitToml ..= '[[reference]]\nname = "cjson"\nkind = "openresty"\n'
	end
	K.write_text(module.dir .. "/kit.toml", kitToml)
	for name, text in files or {} do
		writeFile(module.root .. "/" .. name, text)
	end
	function module.config()
		return K.Config(module.dir .. "/kit.toml")
	end
	return module
end

local function suite(name: string, fn)
	test.suite(name, function(s)
		local function case(caseName: string, body)
			local full = `{name}: {caseName}`
			if FILTER and not string.find(full, FILTER, 1, true) then
				return
			end
			s:case(caseName, function()
				local ctx = newCtx(full)
				local succeeded, err = pcall(body, ctx)
				ctx:finish()
				if not succeeded then
					if type(err) == "table" and err.kind == "AssertionError" then
						error(err.message, 0)
					end
					error(type(err) == "table" and show(err) or tostring(err), 0)
				end
			end)
		end
		fn(case)
	end)
end

local function sortedCopy(list)
	local copy = table.clone(list)
	table.sort(copy)
	return copy
end

-- ------------------------------------------------------------------------------------------------ ReservedNames

suite("ReservedNames", function(case)
	case("a name is reserved in any spelling the resolver takes", function()
		for _, name in { "neoc", "@neoc", "@neoc/json", "lute", "@lute/fs", "std", "@std/json", "batteries", "STD", "@Lute" } do
			ok(K.reserved(name) ~= nil, name)
		end
		for _, name in { "simd_json", "neoc_json", "stdlib", "lutes", "acme_std", "@simd_json", "@@std", "@@lute/fs" } do
			eq(K.reserved(name), nil, name)
		end
	end)

	local function findings(ctx, kitToml, files)
		ctx:patch(K, "builtin_grant", function(grant)
			return if grant == "@lute/process" or grant == "@neoc/fs" then "grantable" else "unknown"
		end)
		return K.check_names(newModule(ctx, kitToml, files).config())
	end

	case("a clean module has no findings", function(ctx)
		eq(findings(ctx, MODULE("simd_json", "allow = []")), {})
	end)

	case("each reserved module name is refused with the reason and a fix", function(ctx)
		for _, name in { "neoc", "lute", "std", "batteries" } do
			local found = findings(ctx, MODULE(name))
			eq(#found, 1, name)
			eq(found[1][1], "names")
			contains(found[1][2], `reserved namespace @{name}`)
			contains(found[1][2], "@neoc, @lute, @std, @batteries")
			contains(found[1][2], `acme_{name}`)
		end
	end)

	case("a reserved lib is refused like a reserved name", function(ctx)
		-- the library's own name is what a module is granted by (decision 033), so `lib` is held to the same rule
		local found = findings(ctx, MODULE("simd_json", 'lib = "std"'))
		eq(#found, 1)
		contains(found[1][2], "[module] lib")
		contains(found[1][2], "reserved namespace @std")
		eq(findings(ctx, MODULE("simd_json", 'lib = "simd_json_native"')), {})
	end)

	case("a module name with an at sign is refused", function(ctx)
		local found = findings(ctx, MODULE("@simd_json"))
		eq(#found, 1)
		contains(found[1][2], "without an @")
		contains(found[1][2], "'simd_json'")
	end)

	case("a reserved alias in kit.toml is refused", function(ctx)
		local found = findings(ctx, MODULE("simd_json", 'alias = "std"'))
		eq(#found, 1)
		contains(found[1][2], "[module] alias")
		contains(found[1][2], "@std")
	end)

	case("a reserved alias in a luaurc is refused even with comments and trailing commas", function(ctx)
		local luaurc = '// aliases\n{\n  "aliases": {\n    "simd_json": "./native/simd_json",\n    "lute": "./vendor/lute", // no\n  },\n}\n'
		local found = findings(ctx, MODULE("simd_json"), { [".luaurc"] = luaurc })
		eq(#found, 1)
		contains(found[1][2], ".luaurc")
		contains(found[1][2], "alias 'lute'")
		contains(found[1][2], "@simd_json")
	end)

	case("a reserved alias in a config luau is refused", function(ctx)
		local config = 'return {\n  luau = {\n    aliases = {\n      Std = "./vendor/std", -- shadows Lute\'s\n      kept = "./kept",\n    },\n  },\n}\n'
		local found = findings(ctx, MODULE("simd_json", 'alias = "sj"'), { [".config.luau"] = config })
		eq(#found, 1)
		contains(found[1][2], ".config.luau declares the alias 'Std'")
		contains(found[1][2], "reserved namespace @std")
		contains(found[1][2], "require it as @sj")
	end)

	case("a config file in the project or the repository root is read too", function(ctx)
		local module = newModule(
			ctx,
			(string.gsub(MODULE("simd_json"), 'path = ".."', 'path = "../crate"')),
			{
				["crate/Cargo.toml"] = "",
				[".luaurc"] = '{"aliases": {"batteries": "./b"}}',
				["crate/.config.luau"] = 'return { luau = { aliases = { neoc = "./n" } } }',
			}
		)
		K.subprocess_run({ "git", "init", "-q", module.root }, { check = true })
		ctx:patch(K, "builtin_grant", function()
			return "unknown"
		end)
		local found = K.check_names(module.config())
		local whose = {}
		for _, finding in found do
			local before = K.partition(finding[2], " declares")
			table.insert(whose, string.match(before, "([^/]*)$"))
		end
		table.sort(whose)
		eq(whose, { ".config.luau", ".luaurc" })
		eq(#found, 2)
	end)

	case("a config file that cannot be read is never called clean", function(ctx)
		for _, item in {
			{ ".luaurc", "{ not json" },
			{ ".luaurc", "\255\254\0" },
			{ ".luaurc", "[]" },
			{ ".config.luau", "local aliases = {}\nreturn { luau = { aliases = aliases } }" },
			{ ".config.luau", "\255\254" },
		} do
			local found = findings(ctx, MODULE("simd_json"), { [item[1]] = item[2] })
			eq(#found, 1, item[1] .. " " .. show(item[2]))
			contains(found[1][2], item[1] .. " ")
			contains(found[1][2], "does not call the project clean")
		end
	end)

	case("a grant that is not a built-in module is refused", function(ctx)
		local found = findings(ctx, MODULE("simd_json") .. '[bench]\nallow = ["@simd_json", "@neoc/fs", "@lute/process", "@std/json"]\n')
		local named = {}
		for _, finding in found do
			local after = select(2, K.partition(finding[2], "has "))
			table.insert(named, (K.partition((K.partition(after, ",")), ":")))
		end
		eq(named, { "'@simd_json'", "'@std/json'" })
		for _, finding in found do
			contains(finding[2], "decision 033")
			contains(finding[2], "a third-party module is granted by its library name")
			contains(finding[2], "never an alias")
		end
		contains(found[1][2], "use 'simd_json'")
		contains(found[2][2], "the library's own name, not the require path")
	end)

	case("a grant that needs none is refused saying so", function(ctx)
		ctx:patch(K, "builtin_grant", function()
			return "library"
		end)
		local found = K.check_names(newModule(ctx, MODULE("m") .. '[bench]\nallow = ["@std/json"]\n').config())
		eq(#found, 1)
		contains(found[1][2], "takes no grant of its own")
	end)

	case("a grant list that is not a list is ignored", function(ctx)
		eq(findings(ctx, MODULE("m") .. '[bench]\nallow = "@x"\n'), {})
	end)

	case("every finding is reported at once", function(ctx)
		local found = findings(ctx, MODULE("neoc", 'alias = "@std"') .. '[bench]\nallow = ["@neoc"]\n')
		eq(#found, 3)
	end)
end)

-- ------------------------------------------------------------------------------------------------ StandardSteps

suite("StandardSteps", function(case)
	case("every step of the standard require feature is known", function()
		local feature = P.join(CHECKOUT, "crates/neoc-module-spec/features/require.feature")
		if not P.is_file(feature) then
			return skip("StandardSteps: every step of the standard require feature is known", "not a NeoC checkout")
		end
		local steps = {}
		local stepLine = regex.compile([[^\s*(Given|When|Then|And|But)\s]])
		for _, line in K.splitlines(K.read_text(feature)) do
			if stepLine:match(line) then
				table.insert(steps, line)
			end
		end
		ok(#steps > 20)
		local unknown = {}
		for _, line in steps do
			if not K.STANDARD_STEPS:match((string.gsub(line, "{module}", "m"))) then
				table.insert(unknown, K.strip(line))
			end
		end
		eq(unknown, {})
	end)

	case("an ordinary step is not taken for one", function()
		eq(K.STANDARD_STEPS:match("    When I call m.encode({})"), nil)
	end)
end)

-- ------------------------------------------------------------------------------------------------ LuaurcParsing

suite("LuaurcParsing", function(case)
	local function aliases(ctx, text)
		local path = ctx:tempdir() .. "/.luaurc"
		K.write_text(path, text)
		return K.luaurc_aliases(path)
	end

	case("plain json comments and trailing commas read", function(ctx)
		local names, problem = aliases(ctx, '{"aliases": {"a": "./a", "B": "./b"}}')
		eq({ names, problem }, { { "a", "B" } })
		names, problem = aliases(ctx, '{"aliases": {"a": "./a",}, // c\n}')
		eq(names, { "a" })
		eq(problem, nil)
		names, problem = aliases(ctx, '{"languageMode": "strict"}')
		eq(names, {})
		eq(problem, nil)
	end)

	case("block comments and slashes inside strings", function(ctx)
		local text = '/* header\n   spanning lines */ {"aliases": {/* x */ "std": "http://x//y", "n": "/* not a comment */"}}'
		local names, problem = aliases(ctx, text)
		eq(names, { "std", "n" })
		eq(problem, nil)
	end)

	case("a byte order mark is skipped", function(ctx)
		local names, problem = aliases(ctx, '\239\187\191{"aliases": {"std": "./s"}}')
		eq(names, { "std" })
		eq(problem, nil)
	end)

	case("paths is read as aliases are", function(ctx)
		local names = aliases(ctx, '{"paths": {"lute": "./l"}}')
		eq(names, { "lute" })
	end)

	case("what does not parse is refused with the reason", function(ctx)
		for _, text in {
			'{"aliases": {"std": "./s"}} trailing',
			'{"aliases": {"std": "./s"',
			'/* unterminated {"aliases": {}}',
			'{"aliases": {"std": "./s"}}}',
			"",
		} do
			local names, problem = aliases(ctx, text)
			eq(names, {}, text)
			contains(problem, "does not parse as JSON with comments and trailing commas", text)
		end
	end)

	case("other shapes are refused", function(ctx)
		local names, problem = aliases(ctx, "[1]")
		eq({ names, problem }, { {}, "is not a JSON object" })
		names, problem = aliases(ctx, '{"aliases": []}')
		eq(problem, 'has a "aliases" that is not an object')
		names, problem = aliases(ctx, '{"paths": 1}')
		eq(problem, 'has a "paths" that is not an object')
	end)

	case("a file that cannot be decoded or opened is refused", function(ctx)
		local names, problem = aliases(ctx, "\255\254\0{")
		eq(names, {})
		contains(problem, "cannot be read")
		names, problem = K.luaurc_aliases(P.join(K.getenv("TMPDIR") or "/tmp", "neoc-kit-no-such-folder", ".luaurc"))
		eq(names, {})
		contains(problem, "cannot be read")
	end)
end)

-- ------------------------------------------------------------------------------------------ ConfigLuauParsing

suite("ConfigLuauParsing", function(case)
	local function aliases(ctx, text)
		local path = ctx:tempdir() .. "/.config.luau"
		K.write_text(path, text)
		return K.config_luau_aliases(path)
	end

	case("the documented form reads", function(ctx)
		local names, problem = aliases(ctx, 'return { luau = { aliases = { std = "./s", ["my-lib"] = "./m" } } }')
		eq(names, { "std", "my-lib" })
		eq(problem, nil)
	end)

	case("comments whitespace a shebang style comment and separators", function(ctx)
		local text = '--!strict\n--[[ block\n  comment ]] --[==[ another ]==]\nreturn {\n\tluau = {\n\t\tlanguagemode = "strict";\n'
			.. "\t\taliases = { lute = \"./l\"; Batteries = './b', },\n\t\tlint = { Foo = true, Bar = false, Baz = nil, n = -1.5e3 },\n"
			.. "\t},\n};\n"
		local names, problem = aliases(ctx, text)
		eq(names, { "lute", "Batteries" })
		eq(problem, nil)
	end)

	case("aliases directly in the table and paths are read too", function(ctx)
		local names = aliases(ctx, 'return { aliases = { a = "x" }, luau = { paths = { b = "y" } } }')
		eq(names, { "a", "b" })
	end)

	case("strings with escapes and long strings", function(ctx)
		local text = 'return { luau = { aliases = { ["s\\116d"] = "a\\n\\x41\\"", ["\\\\x"] = [[long\ntext]], ["q\\\'"] = [==[a]]b]==],'
			.. ' [ [[l]] ] = "k" } } }'
		local names, problem = aliases(ctx, text)
		eq(problem, nil)
		eq(names, { "std", "\\x", "q'", "l" })
		for _, escape in { "n", "t", "r", "a", "b", "f", "v" } do
			local _, escapeProblem = aliases(ctx, 'return { luau = { aliases = { ["\\' .. escape .. '"] = "x" } } }')
			eq(escapeProblem, nil, escape)
		end
	end)

	case("a long string loses only its first newline", function()
		eq(K.luau_tokens("[[\nabc]]"), { { "string", "abc" } })
	end)

	case("positional values and nested tables are read", function()
		local source = '{ "a", { b = 1 }, c = { 2, 3 } }'
		local tokens = K.luau_tokens(source)
		local data, stop = K.luau_table(tokens, 1)
		eq(data, { "a", { b = "1" }, c = { "2", "3" } })
		eq(stop, #tokens + 1)
	end)

	case("anything beyond literals cannot be validated", function(ctx)
		for _, text in {
			"local aliases = {}\nreturn { luau = { aliases = aliases } }",
			"return { luau = { aliases = { std = require('x') } } }",
			'return { luau = { aliases = { std = "a" .. "b" } } }',
			"return { luau = { aliases = { [x] = 'y' } } }",
			"return { luau = { aliases = { [1] = 'y' } } }",
			'return { luau = { aliases = { ["\\q"] = "y" } } }',
			"return { luau = { aliases = { std = ",
			"return { luau = { aliases = { std = 'x' }",
			"return",
			"return {} extra",
			"return {} {}",
			"return { luau = { aliases = { std = 'x' } } } ; ;",
			"return { @ }",
			"return { luau = 'x',, }",
		} do
			local names, problem = aliases(ctx, text)
			eq(names, {}, text)
			contains(problem, "cannot read its aliases", text)
		end
	end)

	case("a missing field separator is refused as neoc does", function(ctx)
		-- neoc: Expected ',' after table constructor element
		for _, text in {
			'return { luau = { aliases = { std = "./s" lute = "./l" } } }',
			'return { luau = { aliases = { std = "./s" ["lute"] = "./l" } } }',
			'return { luau = { aliases = { "a" "b" } } }',
			'return { luau = { aliases = { a = { b = "c" } d = "e" } } }',
			'return { aliases = { std = "./s" } luau = {} }',
		} do
			local names, problem = aliases(ctx, text)
			eq(names, {}, text)
			contains(problem, "cannot read its aliases", text)
			contains(problem, "separator", text)
		end
	end)

	case("the last field needs no separator", function(ctx)
		eq((aliases(ctx, 'return { luau = { aliases = { std = "./s", lute = "./l" } } }')), { "std", "lute" })
		eq((aliases(ctx, 'return { luau = { aliases = { std = "./s"; lute = "./l"; } } }')), { "std", "lute" })
	end)

	case("a trailing semicolon is allowed", function(ctx)
		eq((aliases(ctx, "return { aliases = { std = 'x' } };")), { "std" })
	end)

	case("an alias table that is not a table is refused", function(ctx)
		local names, problem = aliases(ctx, "return { aliases = 'x' }")
		eq({ names, problem }, { {}, 'has a "aliases" that is not a table' })
		names, problem = aliases(ctx, "return { luau = 'x' }")
		eq(names, {})
		eq(problem, nil)
	end)

	case("a file that cannot be decoded is refused", function(ctx)
		local names, problem = aliases(ctx, "\255\254")
		eq(names, {})
		contains(problem, "cannot read its aliases")
	end)
end)

-- ---------------------------------------------------------------------------------------------- BuiltinGrants

suite("BuiltinGrants", function(case)
	-- `builtin_grant` asks neoc: with a stand-in here, with the real one in Resolver below.
	local function neoc(ctx): string
		local script = ctx:tempdir() .. "/neoc"
		writeFile(
			script,
			'#!/bin/sh\n[ -z "$NEOC_ALLOW" ] || exit 0\ncase "$*" in\n'
				.. "  *'\"@lute/process\"'*) echo '  x require: permission denied for module' >&2; "
				.. "echo '\"@lute/process\"' >&2; exit 1;;\n"
				.. "  *'\"@std/json\"'*) exit 0;;\n"
				.. "  *'\"@batteries/glob\"'*) echo 'require: permission denied for module \"@lute/fs\"' >&2; exit 1;;\n"
				.. '  *) echo "runtime error: not a valid alias" >&2; exit 1;;\nesac\n'
		)
		K.chmod(script, "755")
		return script
	end

	case("neoc refusing for want of a grant says it is a built-in module", function(ctx)
		ctx:patch(K, "NEOC", neoc(ctx))
		K.environ.NEOC_ALLOW = "@lute/process" -- a person's own environment must not change the answer
		eq(K.builtin_grant("@lute/process"), "grantable")
	end)

	case("the probe runs in a folder with an empty neoc json that stops the upward lookup", function(ctx)
		local root = ctx:tempdir()
		local seen = root .. "/seen"
		local script = root .. "/neoc"
		writeFile(script, `#!/bin/sh\ncat neoc.json > "{seen}"\nexit 0\n`)
		K.chmod(script, "755")
		ctx:patch(K, "NEOC", script)
		eq(K.builtin_grant("@lute/fs"), "library")
		local loaded = json.loads(readFile(seen))
		ok(json.is_object(loaded) and next(loaded) == nil)
	end)

	case("a module of lutes library is not a grant and any other is unknown", function(ctx)
		ctx:patch(K, "NEOC", neoc(ctx))
		eq(K.builtin_grant("@std/json"), "library")
		eq(K.builtin_grant("@batteries/glob"), "library")
		eq(K.builtin_grant("@simd_json"), "unknown")
		eq(K.builtin_grant("@lute/nope"), "unknown")
	end)

	case("what is not a require path is unknown without asking", function(ctx)
		ctx:patch(K, "NEOC", "/nonexistent/neoc")
		for _, grant in { "@", "@a b", '@x"); os.exit(1) --', "@a//b", "@a/" } do
			eq(K.builtin_grant(grant), "unknown", grant)
		end
	end)

	case("a neoc that cannot be run is a refusal naming why", function(ctx)
		ctx:patch(K, "NEOC", "/nonexistent/neoc")
		contains(raisesDrift(K.builtin_grant, "@lute/process"), "cannot ask /nonexistent/neoc")
		ctx:patch(K, "subprocess_run", function()
			error({ kind = "SubprocessError", message = "timed out after 60 seconds" })
		end)
		raisesDrift(K.builtin_grant, "@lute/process")
	end)
end)

-- --------------------------------------------------------------------------------------------------- Pinning

suite("Pinning", function(case)
	local COMMIT = "3f2a9c0de1b24a5f6789abcdef0123456789abcd"

	-- What the kit pins neoc-module to: a release's published tag, a dev build's commit (which must be pushed).
	local function kitOf(ctx, version: string, commit: string?)
		if commit == nil then
			commit = COMMIT
		end
		K.environ.NEOC_KIT_VERSION = version
		local out = `neoc {version}\ncommit: {if commit ~= "" then commit else "unknown"}\nmodule ABI: neoc-module/1 luau/740 mlua/0.12.2\n`
		ctx:patch(K, "subprocess_run", function()
			return { returncode = 0, stdout = out, stderr = "" }
		end)
		local k = K.Kit()
		K.subprocess_run = ctx.patches[#ctx.patches].old
		return k
	end

	case("a release kit pins the published tag not the commit", function(ctx)
		local k = kitOf(ctx, "0.3.0")
		eq(k:pin(), `neoc-module = \{ git = "{K.NEOC_REPO}", tag = "v0.3.0" }`)
		eq(k:advice("neoc-module-spec"), `neoc-module-spec = \{ git = "{K.NEOC_REPO}", tag = "v0.3.0" }`)
		lacks(k:advice(), COMMIT)
	end)

	case("a prerelease is a release with its own tag", function(ctx)
		contains(kitOf(ctx, "0.3.0-rc.1"):pin(), 'tag = "v0.3.0-rc.1"')
	end)

	case("a dev kit pins its commit and says it must be pushed first", function(ctx)
		for _, version in { "dev", "edge", "pr-34" } do
			local k = kitOf(ctx, version)
			eq(k:pin(), `neoc-module = \{ git = "{K.NEOC_REPO}", rev = "{COMMIT}" }`)
			contains(k:advice(), `rev = "{COMMIT}"`)
			contains(k:advice(), "push that commit")
		end
	end)

	case("a dev kit with no commit says where the pin comes from", function(ctx)
		local k = kitOf(ctx, "dev", "")
		contains(k:advice(), "NeoC commit this kit was built from")
		lacks(k:advice(), "push that commit")
	end)

	case("a missing pin is reported with the advice", function(ctx)
		for _, item in { { "0.3.0", 'tag = "v0.3.0" }' }, { "edge", "push that commit" } } do
			local problems, notes = {}, {}
			K.check_neoc_pin(kitOf(ctx, item[1]), "Cargo.lock", {}, "neoc-module", problems, notes, true)
			contains(problems[1], item[2])
		end
	end)
end)

-- --------------------------------------------------------------------------------------------------- Doctor

suite("Doctor", function(case)
	local function doctor(ctx, kitToml, strict)
		local cfg = newModule(ctx, kitToml).config()
		ctx:patch(K, "kit", function()
			return STUB
		end)
		ctx:patch(K, "builtin_grant", function(grant)
			return if grant == "@lute/process" or grant == "@neoc/fs" then "grantable" else "unknown"
		end)
		local captured = ctx:capture()
		local pins = ctx:patch(K, "check_pins", spy(nil))
		local template = ctx:patch(K, "check_template", spy({}))
		local succeeded, result = pcall(K.doctor, cfg, strict)
		if not succeeded then
			return result, pins, template, captured.out()
		end
		return result, pins, template, captured.out()
	end

	case("a reserved name refuses before anything else is checked", function(ctx)
		for _, strict in { false, true } do
			local drift, pins = doctor(ctx, MODULE("lute"), strict)
			ok(K.is_drift(drift))
			contains(K.message(drift), "1 name(s) refused")
			contains(K.message(drift), "reserved namespace @lute")
			eq(#pins.calls, 0)
		end
	end)

	case("an at grant that is not a built-in refuses without strict", function(ctx)
		local drift = doctor(ctx, MODULE("simd_json") .. '[bench]\nallow = ["@simd_json"]\n')
		ok(K.is_drift(drift))
		contains(K.message(drift), "never an alias")
	end)

	case("a built-in grant is accepted", function(ctx)
		local code, pins, template, out = doctor(ctx, MODULE("simd_json") .. '[bench]\nallow = ["@lute/process"]\n')
		eq(code, 0)
		eq(#pins.calls, 1)
		eq(#template.calls, 1)
		contains(out, "names: none reserved")
		contains(out, "DRY: every rule holds")
	end)

	case("dry findings warn and with strict refuse", function(ctx)
		local cfg = newModule(ctx, MODULE("m")).config()
		ctx:patch(K, "kit", function()
			return STUB
		end)
		ctx:patch(K, "check_pins", spy(nil))
		ctx:patch(K, "check_template", spy({ { "layout", "README.md is missing" } }))
		local captured = ctx:capture()
		eq(K.doctor(cfg, false), 0)
		local drift = raisesDrift(K.doctor, cfg, true)
		contains(captured.err(), "[layout] README.md is missing")
		contains(drift, "1 DRY rule finding(s)")
	end)

	case("main exits 2 on a reserved name", function(ctx)
		local module = newModule(ctx, MODULE("std"))
		ctx:patch(K, "kit", function()
			return STUB
		end)
		local captured = ctx:capture()
		local code = K.main({ "--config", module.dir .. "/kit.toml", "doctor" })
		eq(code, 2)
		contains(captured.err(), "reserved namespace @std")
	end)
end)

-- ---------------------------------------------------------------------------------------------- LuteBinary

suite("LuteBinary", function(case)
	local function setUp(ctx)
		local self = {}
		self.module = newModule(ctx, MODULE("m") .. LUTE_REFERENCE(), { ["bench/bench.lute.luau"] = "-- lute side\n" })
		self.cfg = self.module.config()
		self.ref = self.cfg.references[1]
		self.lute = program(self.module.root .. "/lute", "1.0.0")
		return self
	end

	case("no lute named is a clear refusal", function(ctx)
		local self = setUp(ctx)
		local message = raisesDrift(K.lute_binary, self.cfg, self.ref)
		contains(message, "set LUTE=/path/to/lute")
		contains(message, 'lute = "path"')
	end)

	case("the environment names the binary", function(ctx)
		local self = setUp(ctx)
		K.environ.LUTE = self.lute
		eq(K.lute_binary(self.cfg, self.ref), P.resolve(self.lute))
	end)

	case("kit toml names the binary relative to itself and the environment wins", function(ctx)
		local self = setUp(ctx)
		local other = program(self.module.root .. "/other-lute", "1.0.0")
		self.cfg.bench.lute = "../lute"
		eq(K.lute_binary(self.cfg, self.ref), P.resolve(self.lute))
		self.ref.lute = "../other-lute"
		eq(K.lute_binary(self.cfg, self.ref), P.resolve(other))
		K.environ.LUTE = self.lute
		eq(K.lute_binary(self.cfg, self.ref), P.resolve(self.lute))
	end)

	case("a missing file is refused naming where it came from", function(ctx)
		local self = setUp(ctx)
		K.environ.LUTE = self.module.root .. "/nowhere"
		local message = raisesDrift(K.lute_binary, self.cfg, self.ref)
		contains(message, "LUTE names")
		contains(message, "not an executable file")
		K.environ.LUTE = nil
		self.cfg.bench.lute = "nowhere"
		contains(raisesDrift(K.lute_binary, self.cfg, self.ref), "lute in kit.toml names")
	end)

	case("a file that is not executable is refused", function(ctx)
		local self = setUp(ctx)
		K.chmod(self.lute, "644")
		K.environ.LUTE = self.lute
		raisesDrift(K.lute_binary, self.cfg, self.ref)
	end)

	case("only the pinned release is accepted", function(ctx)
		local self = setUp(ctx)
		for _, version in { "0.9.0", "1.0.1", "" } do
			table.clear(K._LUTE_VERSIONS)
			program(self.lute, version)
			K.environ.LUTE = self.lute
			contains(raisesDrift(K.lute_binary, self.cfg, self.ref), `not the pinned Lute {K.LUTE_VERSION}`)
		end
	end)

	case("a binary that fails its version is refused", function(ctx)
		local self = setUp(ctx)
		program(self.lute, "1.0.0", 3)
		K.environ.LUTE = self.lute
		raisesDrift(K.lute_binary, self.cfg, self.ref)
	end)

	case("a binary that cannot be run is refused", function(ctx)
		local self = setUp(ctx)
		K.environ.LUTE = self.lute
		ctx:patch(K, "subprocess_run", function()
			error({ kind = "OSError", message = "exec format error" })
		end)
		contains(raisesDrift(K.lute_binary, self.cfg, self.ref), "reports 'no version'")
	end)

	case("the published arm64 binaries are refused for benchmarking naming the remedy", function(ctx)
		local self = setUp(ctx)
		K.environ.LUTE = self.lute
		local digest = K.sha256_hex(readFile(self.lute))
		ctx:patch(K, "LUTE_UNOPTIMISED", { [digest] = "macos-aarch64" })
		local text = raisesDrift(K.lute_binary, self.cfg, self.ref)
		contains(text, "published macos-aarch64 binary")
		contains(text, "unoptimised")
		contains(text, ".issues/lute/the-arm64-release-binary-is-unoptimised.md")
		contains(text, "crates/neoc/benchmarks/lute/Dockerfile")
		contains(text, "from its tag as a release")
		-- running a script is not benchmarking: `kit lute` takes it
		eq(K.lute_binary(self.cfg, self.ref, false), P.resolve(self.lute))
	end)

	case("the pinned arm64 digests are the ones scripts lute sh pins", function()
		local pinned = P.join(CHECKOUT, "scripts", "lute.sh")
		if not P.is_file(pinned) then
			return skip("LuteBinary: the pinned arm64 digests", "scripts/lute.sh is not in this checkout")
		end
		local text = K.read_text(pinned)
		for digest, platform in K.LUTE_UNOPTIMISED do
			local block = regex.compile(platform .. [[\)\n\s+sha=\w+\n\s+binsha=(\w+)]]):search(text)
			ok(block ~= nil, platform)
			eq(block[1], digest, platform)
		end
	end)

	case("a good binary is checked once", function(ctx)
		local self = setUp(ctx)
		K.environ.LUTE = self.lute
		eq(K.lute_binary(self.cfg, self.ref), K.lute_binary(self.cfg, self.ref))
		local count = 0
		for _ in K._LUTE_DIGESTS do
			count += 1
		end
		eq(count, 1)
	end)

	case("the script defaults to the bench scripts name and must exist", function(ctx)
		local self = setUp(ctx)
		eq(K.lute_script_name(self.cfg, self.ref), "bench.lute.luau")
		eq(K.lute_script(self.cfg, self.ref), "bench.lute.luau")
		self.ref.script = "other.luau"
		local message = raisesDrift(K.lute_script, self.cfg, self.ref)
		contains(message, "other.luau")
		contains(message, "@std, @batteries, @lute/*")
		contains(message, "process.args")
	end)

	case("a script in a folder keeps its folder in the default", function(ctx)
		local self = setUp(ctx)
		self.cfg.script = "cases/bench.lua"
		eq(K.lute_script_name(self.cfg, self.ref), "cases/bench.lute.luau")
		self.ref.script = "elsewhere/x.luau"
		eq(K.lute_script_name(self.cfg, self.ref), "elsewhere/x.luau")
	end)

	case("a lute reference needs no environment and an unknown kind lists the kinds", function(ctx)
		local self = setUp(ctx)
		eq(K.build_reference(self.cfg, self.ref), {})
		contains(raisesExit(K.build_reference, self.cfg, { name = "x", kind = "go" }), "openresty, lua, lute")
	end)

	case("the other kinds get their environment", function(ctx)
		local self = setUp(ctx)
		local openresty = K.build_reference(self.cfg, { name = "cjson", kind = "openresty" })
		eq(K.sorted_keys(openresty), { "LUA_CPATH", "LUA_PATH" })
		local source = self.module.root .. "/lua-sources"
		K.mkdir_p(source)
		local lua = K.build_reference(self.cfg, { name = "x", kind = "lua", path = "../lua-sources", lua_path = { "?.lua" } })
		eq(lua.LUA_PATH, `./?.lua;{P.resolve(source)}/?.lua;;`)
		eq(lua.LUA_CPATH, ";;")
	end)

	case("the side runs the script on lute with the options and every side is told its runtime", function(ctx)
		local self = setUp(ctx)
		K.environ.LUTE = self.lute
		local sides = K.commands(self.cfg, { neoc = {}, ["lute-json"] = {} }, { "only=op" })
		local command, env = sides["lute-json"][1], sides["lute-json"][2]
		eq(command, { P.resolve(self.lute), "run", "bench.lute.luau", "runtime=lute", "only=op" })
		eq(env, {})
		local neocCommand = sides.neoc[1]
		eq({ table.unpack(neocCommand, 1, 3) }, { K.NEOC, "run", "--no-prompt" })
		eq({ table.unpack(neocCommand, #neocCommand - 2) }, { "bench.lua", "runtime=neoc", "only=op" })
	end)

	case("an openresty reference runs on luajit told its runtime", function(ctx)
		local module = newModule(ctx, MODULE("m") .. '[[reference]]\nname = "cjson"\nkind = "openresty"\n')
		local cfg = module.config()
		local sides = K.commands(cfg, { neoc = {}, cjson = K.build_reference(cfg, cfg.references[1]) }, {})
		eq(sides.cjson[1], { K.LUAJIT, "bench.lua", "runtime=luajit" })
	end)

	case("the bench allow list reaches the neoc side", function(ctx)
		local module = newModule(ctx, MODULE("m") .. '[bench]\nallow = ["@lute/fs", "@neoc/fs"]\n')
		local cfg = module.config()
		local command = K.commands(cfg, { neoc = {} }, {}).neoc[1]
		eq(command[table.find(command, "--allow") + 1], "m,@neoc/time,@lute/fs,@neoc/fs")
	end)

	case("build refuses a missing lute before building the module", function(ctx)
		local self = setUp(ctx)
		local built = ctx:patch(K, "build_module", spy({}))
		raisesDrift(K.build, self.cfg)
		eq(#built.calls, 0)
	end)

	case("build builds the module and every reference or the ones named", function(ctx)
		local self = setUp(ctx)
		K.environ.LUTE = self.lute
		ctx:patch(K, "build_module", function()
			return { NEOC_X = "x" }
		end)
		eq(K.build(self.cfg), { neoc = { NEOC_X = "x" }, ["lute-json"] = {} })
		eq(K.build(self.cfg, { neoc = true }), { neoc = { NEOC_X = "x" } })
	end)

	case("a reference that is not measured is not built and needs no lute", function(ctx)
		local self = setUp(ctx)
		K.environ.KIT_LUTE_NOT_MEASURED = "no optimised Lute here"
		ctx:patch(K, "build_module", function()
			return {}
		end)
		eq(K.build(self.cfg), { neoc = {} })
		eq(K.not_measured(self.cfg), { ["lute-json"] = "no optimised Lute here" })
		local message = raisesExit(K.build, self.cfg, { ["lute-json"] = true })
		contains(message, "NOT MEASURED")
		contains(message, "--side neoc")
		eq(K.build(self.cfg, { neoc = true }), { neoc = {} })
	end)

	case("nothing is not measured unless the reason is given", function(ctx)
		local self = setUp(ctx)
		eq(K.lute_not_measured(), nil)
		K.environ.KIT_LUTE_NOT_MEASURED = "  "
		eq(K.not_measured(self.cfg), {})
		K.environ.KIT_LUTE_NOT_MEASURED = " why "
		eq(K.lute_not_measured(), "why")
	end)
end)

-- ---------------------------------------------------------------------------------------------------- Staging

suite("Staging", function(case)
	local function readHarness(path)
		return readFile(path)
	end

	case("the harness is put beside every script and at the root", function(ctx)
		local module = newModule(
			ctx,
			MODULE("m") .. '[bench]\nscript = "cases/bench.lua"\n' .. LUTE_REFERENCE('script = "lute/run.luau"') .. LUTE_REFERENCE("", "other"),
			{
				["bench/cases/bench.lua"] = "-- neoc\n",
				["bench/lute/run.luau"] = "-- lute\n",
				["bench/cases/bench.lute.luau"] = "-- other\n",
				["bench/out/old"] = "ignored",
			}
		)
		ctx:patch(K, "KIT", HERE)
		ctx:patch(K, "CACHE", module.root .. "/cache")
		local folder = K.stage(module.config())
		for _, beside in { folder, folder .. "/cases", folder .. "/lute" } do
			eq(readHarness(beside .. "/harness.lua"), readHarness(HERE .. "/harness.lua"), beside)
		end
		ok(P.is_file(folder .. "/cases/bench.lute.luau"))
		ok(not P.exists(folder .. "/out"))
		-- neoc requires the module through the alias of its name, which leads to the built library as cargo names it
		local cfg = module.config()
		local luaurc = K.json.loads(K.read_text(folder .. "/.luaurc"))
		eq(luaurc.aliases[cfg.name], K.module_alias_target(cfg))
		eq(P.basename(K.module_alias_target(cfg)), `lib{cfg.name}`)
	end)

	local function stageWith(ctx, files)
		local all = { ["bench/cases/bench.lua"] = "-- neoc\n" }
		for path, text in files do
			all[path] = text
		end
		local module = newModule(ctx, MODULE("m") .. '[bench]\nscript = "cases/bench.lua"\n' .. LUTE_REFERENCE(""), all)
		ctx:patch(K, "KIT", HERE)
		ctx:patch(K, "CACHE", module.root .. "/cache")
		local cfg = module.config()
		local passed, result = pcall(K.stage, cfg)
		return cfg, passed, result
	end

	case("the bench folder's own .luaurc keeps its aliases and gains the module's", function(ctx)
		local cfg, passed, folder = stageWith(ctx, { ["bench/.luaurc"] = '{"aliases": {"util": "./util"}, "languageMode": "strict"}' })
		ok(passed, tostring(folder))
		local luaurc = K.json.loads(K.read_text(folder .. "/.luaurc"))
		eq(luaurc.aliases.util, "./util")
		eq(luaurc.languageMode, "strict")
		eq(luaurc.aliases[cfg.name], K.module_alias_target(cfg))
	end)

	case("the bench folder's own alias of the module wins", function(ctx)
		local cfg, passed, folder = stageWith(ctx, { ["bench/.luaurc"] = '{"aliases": {"m": "./mine"}}' })
		ok(passed, tostring(folder))
		eq(K.json.loads(K.read_text(folder .. "/.luaurc")).aliases[cfg.name], "./mine")
	end)

	case("a root .luaurc the kit cannot rewrite, or a .config.luau, without the module's alias is kept, saying the alias to add", function(ctx)
		for _, files in {
			{ ["bench/.luaurc"] = '{\n  "aliases": { "util": "./util", }, // mine\n}\n' },
			{ ["bench/.config.luau"] = "return { luau = { aliases = { util = './util' } } }\n" },
		} do
			local logged = {}
			ctx:patch(K, "log", function(message)
				table.insert(logged, message)
			end)
			local cfg, passed, folder = stageWith(ctx, files)
			ok(passed, tostring(folder))
			for path, text in files do
				eq(K.read_text(P.join(folder, P.basename(path))), text)
			end
			ok(not (files["bench/.config.luau"] and P.exists(P.join(folder, ".luaurc"))), "no .luaurc hides the .config.luau")
			contains(table.concat(logged, "\n"), `"{cfg.name}": "{K.module_alias_target(cfg)}"`)
		end
	end)

	case("a script's own .luaurc names the module when the root .config.luau does not, and the script runs", function(ctx)
		local neocBin = realNeoc()
		if not neocBin then
			return skip("Stage: a nested .luaurc names the module", "no neoc: set KIT_NEOC")
		end
		ctx:patch(K, "log", function() end)
		local _, passed, folder = stageWith(ctx, {
			["bench/.config.luau"] = "return { luau = { aliases = { util = './util' } } }\n",
			["bench/cases/.luaurc"] = '{"aliases": {"m": "./lib/m"}}',
			["bench/cases/lib/m.luau"] = 'return "nested"\n',
			["bench/cases/bench.lua"] = "print(require('@m'))\n",
		})
		ok(passed, tostring(folder))
		local run = K.subprocess_run({ neocBin, "run", "--no-prompt", "cases/bench.lua" }, { cwd = folder, capture_output = true })
		eq(run.returncode, 0, run.stderr)
		contains(run.stdout, "nested")
	end)

	-- each form of the bench folder's own configuration that names the module is kept as it is, and neoc, run in the
	-- staged folder, resolves `@m` through it (to a Luau file standing in for the library, so no build is needed)
	for _, form in {
		{ "a .luaurc with comments and trailing commas", ".luaurc", '{\n  "aliases": { "m": "./lib/m", }, // mine\n}\n' },
		{ "a .config.luau", ".config.luau", "return { luau = { aliases = { m = './lib/m' } } }\n" },
		{ "a plain .luaurc", ".luaurc", '{"aliases": {"m": "./lib/m"}}' },
	} do
		case(`the bench folder's {form[1]} naming the module is kept, and neoc resolves the alias through it`, function(ctx)
			local neocBin = realNeoc()
			if not neocBin then
				return skip(`Stage: {form[1]} naming the module resolves in neoc`, "no neoc: set KIT_NEOC")
			end
			local text = form[3]
			local cfg, passed, folder = stageWith(ctx, { [`bench/{form[2]}`] = text, ["bench/lib/m.luau"] = 'return "staged"\n' })
			ok(passed, tostring(folder))
			eq(K.read_text(P.join(folder, form[2])), text)
			ok(not (form[2] == ".config.luau" and P.exists(P.join(folder, ".luaurc"))), "no .luaurc hides the .config.luau")
			local run = K.subprocess_run(
				{ neocBin, "run", "--no-prompt", "-e", "print(require('@m'))" },
				{ cwd = folder, capture_output = true }
			)
			eq(run.returncode, 0, run.stderr)
			contains(run.stdout, "staged")
			local _ = cfg
		end)
	end

	local function staged(ctx, bench: string, reference: string, env)
		local module = newModule(
			ctx,
			MODULE("m") .. `[bench]\nscript = "{bench}"\n` .. LUTE_REFERENCE(reference),
			{ ["bench/cases/bench.lua"] = "-- neoc\n", ["fixtures/bench.lute.luau"] = "-- lute\n" }
		)
		ctx:patch(K, "KIT", HERE)
		ctx:patch(K, "CACHE", module.root .. "/cache")
		for key, value in env or {} do
			K.environ[key] = value
		end
		return module, module.config()
	end

	case("a script outside the scratch folder is refused and nothing is written beside it", function(ctx)
		-- `cache/run/../../fixtures` is the module's own fixtures folder: the harness must not land beside the original
		local module, cfg = staged(ctx, "cases/bench.lua", 'script = "../../fixtures/bench.lute.luau"')
		local message = raisesDrift(K.stage, cfg)
		contains(message, "outside the scratch folder")
		contains(message, "../../fixtures/bench.lute.luau")
		ok(not P.exists(module.root .. "/fixtures/harness.lua"))
		module, cfg = staged(ctx, "../../fixtures/bench.lua", "")
		raisesDrift(K.stage, cfg)
		ok(not P.exists(module.root .. "/fixtures/harness.lua"))
	end)

	case("a reference that is not measured is not staged", function(ctx)
		local module, cfg = staged(ctx, "cases/bench.lua", 'script = "../../fixtures/bench.lute.luau"', { KIT_LUTE_NOT_MEASURED = "no Lute here" })
		local folder = K.stage(cfg)
		ok(P.is_file(folder .. "/cases/harness.lua"))
		ok(not P.exists(module.root .. "/fixtures/harness.lua"))
	end)

	case("a second run starts from a fresh folder", function(ctx)
		local module = newModule(ctx, MODULE("m"), { ["bench/bench.lua"] = "-- neoc\n" })
		ctx:patch(K, "KIT", HERE)
		ctx:patch(K, "CACHE", module.root .. "/cache")
		K.write_text(K.stage(module.config()) .. "/left-over", "x")
		ok(not P.exists(K.stage(module.config()) .. "/left-over"))
	end)
end)

-- ---------------------------------------------------------------------------------------- OperationOutcomes

suite("OperationOutcomes", function(case)
	-- `reference_state` and `judge`, on the trials the harness printed.
	local function trial(time, check, err, unsupported)
		local pairsOf = function(map)
			local list = {}
			for _, key in K.sorted_keys(map or {}) do
				table.insert(list, { key, map[key] })
			end
			return json.object(list)
		end
		local set = {}
		for _, name in unsupported or {} do
			set[name] = true
		end
		return { time = pairsOf(time), check = pairsOf(check), error = pairsOf(err), unsupported = set }
	end

	case("what a reference did across the trials", function()
		local timed = trial({ op = 1.0 })
		local state, message = K.reference_state({ timed, timed }, "op")
		eq({ state, message }, { "timed" })
		state, message = K.reference_state({ timed, trial(nil, nil, { op = "boom" }) }, "op")
		eq({ state, message }, { "raised", "boom" })
		state, message = K.reference_state({ trial(nil, nil, nil, { "op" }), trial(nil, nil, nil, { "op" }) }, "op")
		eq({ state, message }, { "not provided" })
		state, message = K.reference_state({ trial({ other = 1.0 }), trial({ other = 1.0 }) }, "op")
		eq({ state, message }, { "not provided" })
		state, message = K.reference_state({ timed, trial() }, "op")
		eq(state, "raised")
		contains(message, "some trials and not in others")
	end)

	case("parsing reads the four kinds of line and ignores the rest", function()
		local out = "time a 0.5\ncheck a x done\nunsupported b\nerror c boom\nsomething else\ndone\n"
		eq(K.parse(out), { time = { a = 0.5 }, check = { a = "x done" }, unsupported = { b = true }, error = { c = "boom" } })
		eq(K.parse(""), { time = {}, check = {}, unsupported = {}, error = {} })
	end)

	local function judge(ours: number, theirs, gated: boolean?, warn: number?, check)
		if gated == nil then
			gated = true
		end
		check = check or { "a", "a" }
		local neoc = { trial({ op = ours }, { op = check[1] }), trial({ op = ours }, { op = check[1] }) }
		local ref
		if type(theirs) == "table" then
			ref = { theirs, theirs }
		else
			ref = { trial({ op = theirs }, { op = check[2] }), trial({ op = theirs }, { op = check[2] }) }
		end
		return K.judge("op", { name = "r" }, neoc, ref, gated, 1.5, warn)
	end

	case("a reference that does not offer the operation does not gate it", function()
		local entry, result, refUs, ratio, problem = judge(1.0, trial(nil, nil, nil, { "op" }))
		eq({ entry.gated, entry.provided, result, problem }, { false, false, "n/a: not provided" })
		eq({ refUs, ratio }, { "–", "–" })
	end)

	case("a gated reference that raises fails", function()
		local entry, result, _, _, problem = judge(1.0, trial(nil, nil, { op = string.rep("x", 100) }))
		eq(problem, "fail")
		eq(result, "FAIL: raised `" .. string.rep("x", 60) .. "`")
		eq({ entry.gated, entry.error, entry.provided }, { true, string.rep("x", 100), true })
	end)

	case("an ungated reference that raises is reported and passes", function()
		local entry, result, _, _, problem = judge(1.0, trial(nil, nil, { op = "boom" }), false)
		eq({ problem, result }, { nil, "not gated: raised `boom`" })
		eq(entry.gated, false)
	end)

	case("timed operations are judged by ratio and result", function()
		eq(select(5, judge(1.0, 1.0)), nil)
		eq(select(2, judge(1.0, 1.0)), "pass")
		eq(select(2, judge(1.0, 1.0, false)), "pass (not gated)")
		local entry, result, refUs, ratio, problem = judge(1.3, 1.0, true, 1.1)
		eq({ problem, result, ratio, refUs }, { "warn", "WARN: slower than 1.1×", "1.300", "1000000.0" })
		eq(entry.warned, true)
		eq(select(2, judge(1.3, 1.0, false, 1.1)), "pass (not gated)")
		eq({ select(2, judge(2.0, 1.0)) }, { "FAIL: slower than 1.5×", "1000000.0", "2.000", "fail" })
		eq(select(2, judge(2.0, 1.0, false)), "not gated: slower than 1.5×")
		entry, result, _, _, problem = judge(1.0, 1.0, true, nil, { "mine", string.rep("theirs", 100) })
		eq({ result, problem, entry.same_result }, { "FAIL: results differ", "fail", false })
		eq(#entry.their_check, 200)
	end)

	case("the operations a report has no ratio for are listed", function()
		local cfg = { references = { { name = "a" }, { name = "b", gate = { "y" } }, { name = "c", gate = {} } } }
		local report = {
			operations = json.object({
				{ "x", { a = { ratio = 1.0 }, b = {}, c = {} } },
				{ "y", { a = {}, b = { result = "n/a" }, c = {} } },
			}),
		}
		eq(K.no_ratio(cfg, report), { "y against a", "y against b" })
	end)
end)

-- ------------------------------------------------------------------------------------------- FakeRuntimes

--- The stand-ins `environment` and a constrained bench need: lscpu, taskset, prlimit and a LuaJIT that reports.
local function bin(root: string, programs)
	local folder = root .. "/bin"
	K.mkdir_p(folder)
	for name, text in programs do
		writeFile(folder .. "/" .. name, "#!/bin/sh\n" .. text)
		K.chmod(folder .. "/" .. name, "755")
	end
	K.environ.PATH = `{folder}:{K.environ.PATH}`
	return folder
end

local function linux(ctx, root: string)
	ctx:patch(K, "sched_getaffinity", function()
		return { 0, 1, 2 }
	end)
	bin(root, {
		lscpu = 'echo "Vendor ID: GenuineIntel"\necho "Model name:   Test CPU @ 3GHz"\necho "no colon"[0]\n',
		taskset = 'shift 2\nexec "$@"\n',
		prlimit = 'while [ "$1" != "--" ]; do shift; done\nshift\nexec "$@"\n',
	})
end

suite("Environment", function(case)
	case("the environment describes the machine neoc luajit and lute", function(ctx)
		local root = ctx:tempdir()
		linux(ctx, root)
		ctx:patch(K, "NEOC", runtime(root .. "/neoc", "", "neoc 9.9.9"))
		ctx:patch(K, "LUAJIT", runtime(root .. "/luajit", "", "LuaJIT 2.1"))
		local env = K.environment({ pinned_cpu = 2, data_limit = 5 }, "Lute 1.0.0")
		eq(env.cpu, "GenuineIntel Test CPU @ 3GHz")
		eq({ env.neoc, env.luajit, env.lute }, { "neoc 9.9.9", "LuaJIT 2.1", "Lute 1.0.0" })
		eq({ env.visible_cpus, env.pinned_cpu, env.data_limit }, { 3, 2, 5 })
		eq(env.arch, K.machine())
		eq(type(env.docker_desktop), "boolean")
		for _, key in { "cgroup_cpu_max", "cgroup_cpuset", "cgroup_memory_max", "kernel" } do
			ok(env[key] ~= nil, key)
		end
	end)

	case("a machine that names no cpu model is known by its architecture", function(ctx)
		local root = ctx:tempdir()
		linux(ctx, root)
		bin(root, { lscpu = "echo nothing useful\n" })
		ctx:patch(K, "NEOC", runtime(root .. "/neoc", "", "neoc"))
		ctx:patch(K, "LUAJIT", root .. "/no-luajit")
		local env = K.environment({})
		eq(env.cpu, K.machine())
		eq(env.luajit, json.null)
		eq(env.lute, json.null)
	end)

	case("a version is the commands output or none", function(ctx)
		local root = ctx:tempdir()
		local tool = runtime(root .. "/tool", "", "  tool 1.2  ")
		eq(K.version_of({ tool, "-v" }), "tool 1.2")
		eq(K.version_of({ runtime(root .. "/silent", "", "") }), nil)
		eq(K.version_of({ root .. "/missing", "-v" }), nil)
	end)
end)

-- ---------------------------------------------------------------------------------------------- LuteBench

suite("LuteBench", function(case)
	-- `bench` against a Lute reference, with stand-ins for neoc and Lute that print the harness's lines.
	local function runBench(ctx, neocOut: string, luteOut: string, o)
		o = o or {}
		local module = newModule(
			ctx,
			MODULE("m") .. "[bench]\nmax_ratio = 1.5\nwarn_ratio = 1.1\ntrials = 2\n" .. (o.bench or "") .. (o.reference or LUTE_REFERENCE(o.extra)),
			(function()
				local files = { ["bench/bench.lua"] = "-- neoc side\n", ["bench/bench.lute.luau"] = "-- lute side\n" }
				for name, text in o.files or {} do
					files[name] = text
				end
				return files
			end)()
		)
		local self = { module = module }
		local cfg = module.config()
		self.neocCalls, self.luteCalls = module.root .. "/neoc.calls", module.root .. "/lute.calls"
		local neoc = runtime(module.root .. "/neoc", neocOut, "neoc 0.0.0", self.neocCalls)
		local lute = runtime(module.root .. "/lute", luteOut, o.luteVersion or "1.0.0", self.luteCalls)
		if o.neocScript then
			writeFile(neoc, o.neocScript) -- a different program in the same executable file
		end
		if o.luteScript then
			writeFile(lute, o.luteScript) -- a different program in the same executable file
		end
		K.environ.LUTE = lute
		if o.github then
			K.environ.GITHUB_ACTIONS = "true"
			K.environ.GITHUB_STEP_SUMMARY = module.root .. "/summary.md"
		end
		linux(ctx, module.root)
		ctx:patch(K, "NEOC", neoc)
		ctx:patch(K, "LUAJIT", runtime(module.root .. "/luajit", finished(""), "LuaJIT 2.1", module.root .. "/luajit.calls"))
		ctx:patch(K, "CACHE", module.root .. "/cache")
		ctx:patch(K, "KIT", HERE)
		ctx:patch(K, "kit", function()
			return STUB
		end)
		ctx:patch(K, "build_module", function()
			return {}
		end)
		local args = { unconstrained = not o.constrained, trials = 2, cpu = nil, memory = 1073741824, no_bench = false, coverage = false }
		-- `spec` runs the real bench, then the module's cucumber spec (cargo, here a recorded stand-in)
		self.cargoCalls = {}
		local realRun = K.subprocess_run
		ctx:patch(K, "subprocess_run", function(command, kwargs)
			if command[1] ~= "cargo" then
				return realRun(command, kwargs)
			end
			table.insert(self.cargoCalls, { command, kwargs })
			return { returncode = 0, stdout = "", stderr = "" }
		end)
		local captured = ctx:capture()
		local code
		if o.spec then
			code = K.spec(cfg, args)
		else
			code = K.bench(cfg, args)
		end
		local report = json.loads(readFile(cfg.out .. "/bench.json"))
		self.cfg = cfg
		return code, report, captured.out(), captured.err(), self
	end

	local function entry(report, operation)
		return report.operations[operation or "op"]["lute-json"]
	end

	case("a module as fast as lute passes", function(ctx)
		local code, report, tableText = runBench(ctx, lines({ { "op", 0.002, "same" } }), lines({ { "op", 0.002, "same" } }))
		eq(code, 0)
		eq(entry(report).result, "pass")
		eq(report.environment.lute, "1.0.0")
		eq(report.not_measured, {})
		contains(tableText, "| op | lute-json |")
		contains(tableText, "Lute 1.0.0")
		lacks(tableText, "NOT MEASURED")
	end)

	case("a module slower than the warning ratio warns and passes", function(ctx)
		local code, report, _, err = runBench(ctx, lines({ { "op", 0.0013, "same" } }), lines({ { "op", 0.001, "same" } }))
		eq(code, 0)
		eq(entry(report).warned, true)
		contains(err, "warning: op against lute-json: 1.300× its time")
	end)

	case("warnings are annotations and the table goes to the step summary in github actions", function(ctx)
		local code, _, out, _, self = runBench(ctx, lines({ { "op", 0.0013, "same" } }), lines({ { "op", 0.001, "same" } }), { github = true })
		eq(code, 0)
		contains(out, "::warning title=neoc module kit bench::op against lute-json")
		contains(readFile(self.module.root .. "/summary.md"), "| op | lute-json |")
	end)

	case("a module slower than max ratio fails", function(ctx)
		local code, report = runBench(ctx, lines({ { "op", 0.002, "same" } }), lines({ { "op", 0.001, "same" } }))
		eq(code, 1)
		eq(entry(report).result, "FAIL: slower than 1.5×")
	end)

	case("a result that differs from lutes fails", function(ctx)
		local code, report = runBench(ctx, lines({ { "op", 0.001, "mine" } }), lines({ { "op", 0.001, "lutes" } }))
		eq(code, 1)
		eq(entry(report).result, "FAIL: results differ")
	end)

	case("an ungated operation is reported but never fails", function(ctx)
		local code, report = runBench(ctx, lines({ { "op", 0.002, "same" } }), lines({ { "op", 0.001, "same" } }), { extra = "gate = []" })
		eq(code, 0)
		eq(entry(report).result, "not gated: slower than 1.5×")
	end)

	case("a gated operation that raises on lute fails", function(ctx)
		local code, report, tableText = runBench(ctx, lines({ { "op", 0.001, "same" } }), finished("error op attempt to call a nil value"))
		eq(code, 1)
		local e = entry(report)
		eq(e.result, "FAIL: raised `attempt to call a nil value`")
		eq({ e.gated, e.error }, { true, "attempt to call a nil value" })
		contains(tableText, "FAIL: raised")
	end)

	case("an ungated operation that raises on lute does not fail", function(ctx)
		local code, report = runBench(ctx, lines({ { "op", 0.001, "same" } }), finished("error op boom"), { extra = "gate = []" })
		eq(code, 0)
		eq(entry(report).result, "not gated: raised `boom`")
	end)

	case("an operation lute reports as unsupported is not gated", function(ctx)
		local code, report = runBench(ctx, lines({ { "op", 0.002, "same" } }), finished("unsupported op"))
		eq(code, 0)
		local e = entry(report)
		eq({ e.result, e.gated, e.provided }, { "n/a: not provided", false, false })
	end)

	case("an operation missing from the lute script is not provided and the others still run", function(ctx)
		local code, report, tableText = runBench(
			ctx,
			lines({ { "op", 0.002, "same" }, { "other", 0.002, "same" } }),
			lines({ { "other", 0.002, "same" } })
		)
		eq(code, 0)
		eq(entry(report).result, "n/a: not provided")
		eq(entry(report).gated, false)
		eq(entry(report, "other").result, "pass")
		contains(tableText, "| op | lute-json |")
		eq(entry(report).ratio, nil)
	end)

	case("lute references that are not measured are reported as such and never as a pass", function(ctx)
		K.environ.KIT_LUTE_NOT_MEASURED = "Lute's arm64 binary is unoptimised"
		local code, report, tableText, err, self = runBench(ctx, lines({ { "op", 0.002, "same" } }), "never run", { github = true })
		eq(code, 0)
		local e = entry(report)
		eq({ e.measured, e.gated }, { false, false })
		ok(K.startswith(e.result, "NOT MEASURED: Lute's arm64 binary is unoptimised"))
		eq(e.ratio, nil)
		eq(report.not_measured, { ["lute-json"] = "Lute's arm64 binary is unoptimised" })
		eq(report.environment.lute, json.null)
		ok(K.startswith(tableText, "> **NOT MEASURED: lute-json.** Lute's arm64 binary is unoptimised."))
		contains(tableText, "| op | lute-json | 2000.0 | – | – | NOT MEASURED |")
		nomatch(tableText, [[\| (pass|WARN|FAIL)]])
		contains(err, "reference lute-json NOT MEASURED")
		contains(tableText, "::warning title=neoc module kit bench::reference lute-json NOT MEASURED")
		ok(K.startswith(readFile(self.module.root .. "/summary.md"), "> **NOT MEASURED"))
		ok(not P.exists(self.luteCalls)) -- the Lute side never ran
	end)

	-- A stand-in Lute script that raises after a wait: Lute v1.0.0 prints the error and exits 0
	-- (.issues/lute/an-uncaught-error-after-a-wait-exits-0.md), and never reaches the harness's last line.
	local function crashed(stdout: string?, stderr: string?, code: number?): string
		local out = if stdout and stdout ~= "" then `cat <<'EOF' | sed "s/{NONCE}/$nonce/"\n{stdout}\nEOF\n` else ""
		return `#!/bin/sh\ncase "$1" in --version|-v) echo "1.0.0"; exit 0;; esac\n{ECHO_NONCE}{out}`
			.. `echo "{stderr or "uncaught error after a wait"}" >&2\nexit {code or 0}\n`
	end

	-- `bench` against a Lute stand-in that crashed after a wait (a missing fixture read after yielding).
	local function benchWithCrashedLute(ctx, stdout: string?, stderr: string?, code: number?)
		local module = newModule(
			ctx,
			MODULE("m") .. "[bench]\nmax_ratio = 1.5\ntrials = 2\n" .. LUTE_REFERENCE(),
			{ ["bench/bench.lua"] = "-- neoc side\n", ["bench/bench.lute.luau"] = "-- lute side\n" }
		)
		local cfg = module.config()
		local neoc = runtime(module.root .. "/neoc", lines({ { "op", 0.002, "same" } }), "neoc 0.0.0")
		local lute = module.root .. "/lute"
		writeFile(lute, crashed(stdout, stderr, code))
		K.chmod(lute, "755")
		K.environ.LUTE = lute
		linux(ctx, module.root)
		ctx:patch(K, "NEOC", neoc)
		ctx:patch(K, "CACHE", module.root .. "/cache")
		ctx:patch(K, "KIT", HERE)
		ctx:patch(K, "kit", function()
			return STUB
		end)
		ctx:patch(K, "build_module", function()
			return {}
		end)
		ctx:capture()
		return raisesExit(K.bench, cfg, { unconstrained = true, trials = 2, cpu = nil, memory = 1073741824 }), cfg
	end

	case("a lute script that raises after a wait and exits 0 fails the bench", function(ctx)
		-- without a completion signal the crash left no rows, read as "not provided", and the gate passed
		local message, cfg = benchWithCrashedLute(ctx)
		contains(message, "the lute-json side")
		contains(message, "exited with 0 but did not finish")
		contains(message, "uncaught error after a wait")
		ok(not P.exists(cfg.out .. "/bench.json"))
	end)

	case("a lute script that crashes after timing some operations fails the bench", function(ctx)
		local full = lines({ { "op", 0.002, "same" } })
		local message = benchWithCrashedLute(ctx, K.removesuffix(full, `\n{DONE} {NONCE}`))
		contains(message, "did not finish")
	end)

	case("a side that wrote to stderr has not finished even with the last line", function(ctx)
		local message = benchWithCrashedLute(ctx, lines({ { "op", 0.002, "same" } }))
		contains(message, "did not finish")
		contains(message, "uncaught error after a wait")
	end)

	case("a side that exits nonzero is refused with its status", function(ctx)
		local message = benchWithCrashedLute(ctx, nil, nil, 3)
		contains(message, "the lute-json side of the bench script exited with 3")
	end)

	-- A stand-in side in a folder of its own: it prints `body`, where NONCE is the `nonce=` argument it is given.
	local function side(ctx, name: string, body: string): string
		local path = ctx:tempdir() .. "/" .. name
		writeFile(path, `#!/bin/sh\n{ECHO_NONCE}cat <<'EOF' | sed "s/{NONCE}/$nonce/"\n{body}\nEOF\n`)
		K.chmod(path, "755")
		return path
	end

	case("a side that prints the completion record and nothing to stderr has finished", function(ctx)
		local s = side(ctx, "side", `time op 0.1\ncheck op done\n{DONE} {NONCE}`)
		-- the output before the record is what the side measured; the record itself is not part of it
		eq(K.run_side("neoc", { s }), "time op 0.1\ncheck op done\n")
	end)

	case("the kit hands every run its own nonce after the other arguments", function(ctx)
		local s = side(ctx, "side", "")
		local seen = {}
		local count = 0
		for _ = 1, 3 do
			writeFile(s, `#!/bin/sh\n{ECHO_NONCE}echo "$@"\necho "{DONE} $nonce"\n`)
			local printed = K.strip(K.run_side("neoc", { s, "runtime=neoc", "only=op" }))
			if not seen[printed] then
				seen[printed] = true
				count += 1
			end
			ok(regex.compile([[^runtime=neoc only=op nonce=[0-9a-f]{16}$]]):fullmatch(printed) ~= nil, printed)
		end
		eq(count, 3) -- a fresh nonce for each run
	end)

	case("a line that says done is not the completion record", function(ctx)
		for _, body in {
			"time op 0.1\ncheck op done",
			"time op 0.1\ndone",
			`time op 0.1\n{DONE}`,
			`time op 0.1\n{DONE} not-the-nonce`,
			`time op 0.1\n{DONE} {NONCE} `,
			`time op 0.1\n x{DONE} {NONCE}`,
			`time op 0.1\n{DONE} {NONCE}x`,
		} do
			contains(raisesExit(K.run_side, "neoc", { side(ctx, "side", body) }), "exited with 0 but did not finish", body)
		end
	end)

	case("a side that prints a fake record without the right nonce has not finished", function(ctx)
		local forged = side(ctx, "forged", `time op 0.1\ncheck op same\n{DONE} 0000000000000000\n{DONE}\ndone`)
		local message = raisesExit(K.run_side, "neoc", { forged })
		contains(message, "the neoc side of the bench script exited with 0 but did not finish")
		contains(message, `{DONE} <nonce>`)
	end)

	case("a plain done line before the completion record is just output", function(ctx)
		local s = side(ctx, "early", `done\ntime op 0.1\ncheck op same\ndone\n{DONE} {NONCE}\ncleanup`)
		local printed = K.run_side("neoc", { s })
		eq(printed, "done\ntime op 0.1\ncheck op same\ndone\n")
		eq(K.parse(printed), { time = { op = 0.1 }, check = { op = "same" }, unsupported = {}, error = {} })
	end)

	case("output after the completion record is incidental", function(ctx)
		-- a benchmark that logs its cleanup after the harness has finished still finished
		local cleaned = side(ctx, "cleaned", `time op 0.1\ncheck op same\n{DONE} {NONCE}\ncleaned up 3 files`)
		for _, command in { { cleaned }, { cleaned, "runtime=lute" } } do
			eq(K.run_side("side", command), "time op 0.1\ncheck op same\n")
		end
	end)

	case("a luajit or neoc side that warns on stderr has still finished", function(ctx)
		local warns = ctx:tempdir() .. "/warns"
		writeFile(warns, `#!/bin/sh\n{ECHO_NONCE}echo 'time op 0.1'\necho "{DONE} $nonce"\necho 'warning: deprecated' >&2\n`)
		K.chmod(warns, "755")
		for _, word in { "runtime=luajit", "runtime=neoc" } do
			eq(K.run_side("side", { warns, word }), "time op 0.1\n")
		end
		-- the same stderr on a Lute side is where Lute prints the trace of the uncaught error it exits 0 after
		local message = raisesExit(K.run_side, "side", { warns, "runtime=lute" })
		contains(message, "did not finish")
		contains(message, "warning: deprecated")
	end)

	local function neocStandIn(): string
		-- A neoc that is the real one, so the harness runs for real.
		return `#!/bin/sh\ncase "$1" in --version|-v) echo "neoc 0.0.0"; exit 0;; esac\nexec "{realNeoc()}" "$@"\n`
	end

	case("a reference with no supported operations runs the real harness and every operation is not provided", function(ctx)
		if not realNeoc() then
			return skip("LuteBench: a reference with no supported operations", "no neoc: set KIT_NEOC")
		end
		-- a reference that omits every unsupported operation hands the harness an empty list: it still prints `done`
		local reference = `#!/bin/sh\ncase "$1" in --version|-v) echo "1.0.0"; exit 0;; esac\nshift\nexec "{realNeoc()}" run --no-prompt --allow @lute/process,@neoc/time "$@"\n`
		local script = 'local harness = require("./harness")\nlocal process = require("@lute/process")\nharness.run({}, process.args)\n'
		local code, report, tableText = runBench(ctx, lines({ { "op", 0.002, "same" } }), "", { luteScript = reference, files = { ["bench/bench.lute.luau"] = script } })
		eq(code, 0)
		local e = entry(report)
		eq({ e.result, e.gated, e.provided }, { "n/a: not provided", false, false })
		contains(tableText, "| op | lute-json |")
	end)

	case("a neoc side with an empty operation list fails the bench and writes its reports", function(ctx)
		if not realNeoc() then
			return skip("LuteBench: a neoc side with an empty operation list", "no neoc: set KIT_NEOC")
		end
		-- the operations measured come from the neoc side: an empty list there would skip every comparison and pass
		local code, report, tableText, err, self = runBench(ctx, "", lines({ { "op", 0.002, "same" } }), { neocScript = neocStandIn(), files = { ["bench/bench.lua"] = 'require("harness").run({})\n' } })
		eq(code, 1)
		eq(report.operations, {})
		contains(err, "the neoc side of the bench script timed no operation")
		ok(K.startswith(tableText, "> **NOTHING MEASURED.**"))
		eq(readFile(self.cfg.out .. "/bench.md") .. "\n", tableText) -- `bench` prints what it wrote
	end)

	case("a neoc side whose operations all raise or are unsupported fails the bench and writes its reports", function(ctx)
		for _, item in { { finished("unsupported op"), nil }, { finished("error op boom"), "neoc op failed: boom" } } do
			local code, report, tableText, err = runBench(ctx, item[1], lines({ { "op", 0.002, "same" } }))
			eq(code, 1, item[1])
			eq(report.operations, {}, item[1])
			contains(err, "timed no operation")
			contains(tableText, "NOTHING MEASURED")
			if item[2] then
				contains(err, item[2])
			end
		end
	end)

	case("spec runs the functional tests and then fails when the neoc side timed no operation", function(ctx)
		local cases = {
			{ "an empty operation list", "", neocStandIn, { ["bench/bench.lua"] = 'require("harness").run({})\n' } },
			{ "every operation raising", finished("error op boom"), nil, {} },
		}
		for _, item in cases do
			local name, neocOut, script, files = item[1], item[2], item[3], item[4]
			if script and not realNeoc() then
				skip("LuteBench: spec runs the functional tests (" .. name .. ")", "no neoc: set KIT_NEOC")
				continue
			end
			local code, report, _, err, self = runBench(ctx, neocOut, lines({ { "op", 0.002, "same" } }), { spec = true, files = files, neocScript = script and script() or nil })
			ok(code ~= 0, name)
			eq(report.operations, {}, name)
			-- the functional tests ran, without the performance scenarios
			eq(#self.cargoCalls, 1, name)
			local command, kwargs = self.cargoCalls[1][1], self.cargoCalls[1][2]
			eq({ command[1], command[2] }, { "cargo", "test" }, name)
			eq(kwargs.env.SPEC_BENCH_REPORT, nil, name)
			contains(err, "the performance scenarios (@kit) are not run, because the neoc side timed no operation", name)
			contains(err, "the bench failed a gate or an operation raised", name)
		end
	end)

	case("a reference that prints done while preparing a fixture is still compared fully", function(ctx)
		-- a plain `done` line ahead of the records once ended the parse early: the operation read `n/a: not provided`
		-- and the gate passed whatever the timing was
		local slower = "done\nfixture ready\n" .. lines({ { "op", 0.001, "same" } })
		local code, report = runBench(ctx, lines({ { "op", 0.002, "same" } }), slower)
		eq(code, 1)
		eq(entry(report).result, "FAIL: slower than 1.5×")
		code, report = runBench(ctx, lines({ { "op", 0.001, "same" } }), slower)
		eq({ code, entry(report).result }, { 0, "pass" })
	end)

	case("a reference that prints a fake completion record fails the bench", function(ctx)
		local forged = `time op 0.001\ncheck op same\n{DONE} 0000000000000000\n{DONE}\ndone`
		contains(raisesExit(runBench, ctx, lines({ { "op", 0.002, "same" } }), forged), "the lute-json side of the bench script exited with 0 but did not finish")
	end)

	case("cleanup output after done does not change a sides measurements", function(ctx)
		local trailing = "\ntime spent cleaning up\ncheck op other\n"
		local code, report = runBench(ctx, lines({ { "op", 0.002, "same" } }) .. trailing, lines({ { "op", 0.002, "same" } })) -- only neoc's trailing check would differ
		eq(code, 0)
		eq(entry(report).result, "pass")
	end)

	case("a luajit reference that warns on stderr and prints the completion record passes the bench", function(ctx)
		local warns = `#!/bin/sh\n{ECHO_NONCE}echo "warning: deprecated" >&2\necho "time op 0.002"\necho "check op same"\necho "{DONE} $nonce"\necho "closed"\n`
		local module = newModule(
			ctx,
			MODULE("m") .. "[bench]\nmax_ratio = 1.5\ntrials = 2\n" .. '[[reference]]\nname = "cjson"\nkind = "openresty"\n',
			{ ["bench/bench.lua"] = "-- neoc side\n" }
		)
		local neoc = runtime(module.root .. "/neoc", lines({ { "op", 0.002, "same" } }), "neoc 0.0.0")
		local luajit = module.root .. "/luajit"
		writeFile(luajit, warns)
		K.chmod(luajit, "755")
		linux(ctx, module.root)
		ctx:patch(K, "NEOC", neoc)
		ctx:patch(K, "LUAJIT", luajit)
		ctx:patch(K, "CACHE", module.root .. "/cache")
		ctx:patch(K, "KIT", HERE)
		ctx:patch(K, "kit", function()
			return STUB
		end)
		ctx:patch(K, "build_module", function()
			return {}
		end)
		ctx:capture()
		eq(K.bench(module.config(), { unconstrained = true, trials = 2, cpu = nil, memory = 1073741824 }), 0)
		local report = json.loads(readFile(module.config().out .. "/bench.json"))
		eq(report.operations.op.cjson.result, "pass")
	end)

	case("a wrong lute version refuses the bench", function(ctx)
		raisesDrift(runBench, ctx, lines({ { "op", 0.001, "same" } }), lines({ { "op", 0.001, "same" } }), { luteVersion = "0.9.0" })
	end)

	case("a failing neoc operation fails the bench", function(ctx)
		local code, _, _, err = runBench(ctx, "error op boom\n" .. lines({ { "other", 0.001, "same" } }), lines({ { "other", 0.001, "same" } }))
		eq(code, 1)
		contains(err, "neoc op failed: boom")
	end)

	case("a neoc timing that is not finite is a failure and never reaches bench.json", function(ctx)
		for _, spec in { false, true } do
			local code, report, _, err, self = runBench(ctx, finished("time op 1e999\ncheck op same"), lines({ { "op", 0.002, "same" } }), { spec = spec })
			ok(code ~= 0)
			contains(err, "neoc op failed: timing is not a positive, finite number")
			eq(report.operations.op.neoc.times, nil)
			contains(report.operations.op.neoc.error, "not a positive, finite number")
			lacks(readFile(self.cfg.out .. "/bench.json"), "Infinity")
			lacks(readFile(self.cfg.out .. "/bench.json"), "NaN")
			if spec then
				eq(#self.cargoCalls, 1) -- the functional tests still ran
			end
		end
	end)

	case("a constrained run is pinned and capped and says so", function(ctx)
		local code, report, tableText = runBench(ctx, lines({ { "op", 0.002, "same" } }), lines({ { "op", 0.002, "same" } }), { constrained = true })
		eq(code, 0)
		eq({ report.environment.pinned_cpu, report.environment.data_limit }, { 2, 1073741824 })
		contains(tableText, "pinned to CPU 2, data ≤ 1024 MiB")
		contains(tableText, "warning over 1.1")
	end)

	case("an unconstrained run says so", function(ctx)
		local _, _, tableText = runBench(ctx, lines({ { "op", 0.002, "same" } }), lines({ { "op", 0.002, "same" } }))
		contains(tableText, "UNCONSTRAINED")
	end)

	case("a script in a folder runs with the harness beside it and its runtime named", function(ctx)
		local code, report, _, _, self = runBench(ctx, lines({ { "op", 0.002, "same" } }), lines({ { "op", 0.002, "same" } }), {
			bench = 'script = "cases/bench.lua"\n',
			files = { ["bench/cases/bench.lua"] = "-- neoc\n", ["bench/cases/bench.lute.luau"] = "-- lute\n" },
		})
		eq(code, 0)
		eq(entry(report).result, "pass")
		local luteCall = K.splitlines(readFile(self.luteCalls))[1]
		matches(luteCall, [[run cases/bench\.lute\.luau runtime=lute nonce=[0-9a-f]{16}$]])
		contains(readFile(self.neocCalls), "cases/bench.lua runtime=neoc")
		local stagedFolder = self.module.root .. "/cache/run"
		ok(P.is_file(stagedFolder .. "/cases/harness.lua"))
		ok(P.is_file(stagedFolder .. "/harness.lua"))
	end)

	case("an openresty reference is benched on luajit told its runtime", function(ctx)
		local code, report, _, _, self = runBench(ctx, lines({ { "op", 0.002, "same" } }), finished(""), {
			reference = '[[reference]]\nname = "cjson"\nkind = "openresty"\n\n',
		})
		-- the stand-in LuaJIT finishes without timing the operation, so it does not provide it: n/a, and not gated
		eq(code, 0)
		eq(report.operations.op.cjson.result, "n/a: not provided")
		contains(readFile(self.module.root .. "/luajit.calls"), "bench.lua runtime=luajit")
	end)
end)

-- ---------------------------------------------------------------------------------------------------- SpecRun

suite("SpecRun", function(case)
	-- `spec`: what it builds and benches, and what it hands the module's cucumber spec.
	local function setUp(ctx)
		local self = {}
		self.module = newModule(ctx, MODULE("m") .. LUTE_REFERENCE())
		self.cfg = self.module.config()
		K.mkdir_p(self.cfg.out)
		self.calls = {}
		ctx:patch(K, "NEOC", "neoc")
		ctx:patch(K, "CACHE", self.module.root .. "/cache")
		ctx:patch(K, "COVERAGE_PROFILES", self.module.root .. "/profiles")
		self.checkPins = ctx:patch(K, "check_pins", spy(nil))
		self.buildModule = ctx:patch(K, "build_module", spy({}))
		self.logged = {}
		ctx:patch(K, "log", function(message)
			table.insert(self.logged, message)
		end)
		ctx:patch(K, "run", function() end)
		ctx:patch(K, "llvm_tool", function(name)
			return name
		end)
		self.coverageReport = ctx:patch(K, "coverage_report", spy(0))
		ctx:patch(K, "build_instrumented", function()
			return self.module.root .. "/instrumented.so"
		end)
		self.cargo = 0
		return self
	end

	local function report(self, pairsOf)
		K.write_text(self.cfg.out .. "/bench.json", json.dumps({ operations = { op = { neoc = {}, ["lute-json"] = pairsOf } } }))
	end

	local function runSpec(ctx, self, benchCode: number?, reportPairs, flags)
		local args = { no_bench = false, coverage = false }
		for key, value in flags or {} do
			args[key] = value
		end
		ctx:patch(K, "bench", function()
			report(self, reportPairs or { ratio = 1.0 })
			return benchCode or 0
		end)
		ctx:patch(K, "subprocess_run", function(command, kwargs)
			table.insert(self.calls, { command, kwargs })
			if command[1] == "cargo" then
				local profiles = K.COVERAGE_PROFILES
				if kwargs and kwargs.env and kwargs.env.LLVM_PROFILE_FILE and P.is_dir(profiles) then
					K.write_text(profiles .. "/1-1.profraw", "")
				end
				return { returncode = self.cargo, stdout = "", stderr = "" }
			end
			return { returncode = 0, stdout = if table.find(command, "export") then json.dumps({ data = {} }) else "shown", stderr = "" }
		end)
		return K.spec(self.cfg, args)
	end

	local function cargoEnv(self)
		for _, call in self.calls do
			if call[1][1] == "cargo" then
				return call[2].env
			end
		end
		return nil
	end

	case("the spec is given the bench report when every gated pair has a ratio", function(ctx)
		local self = setUp(ctx)
		eq(runSpec(ctx, self), 0)
		local env = cargoEnv(self)
		eq(env.SPEC_BENCH_REPORT, self.cfg.out .. "/bench.json")
		eq({ env.SPEC_MODULE, env.SPEC_CONFIG }, { "m", self.cfg.path })
	end)

	case("a pair with no ratio withholds the performance scenarios and says why", function(ctx)
		local self = setUp(ctx)
		eq(runSpec(ctx, self, 0, { result = "n/a: not provided", gated = false }), 0)
		eq(cargoEnv(self).SPEC_BENCH_REPORT, nil)
		contains(table.concat(self.logged, "\n"), "op against lute-json")
	end)

	case("an inherited bench report never reaches the spec", function(ctx)
		local self = setUp(ctx)
		K.environ.SPEC_BENCH_REPORT = "/elsewhere/bench.json"
		eq(runSpec(ctx, self, 0, { result = "n/a: not provided", gated = false }), 0)
		eq(cargoEnv(self).SPEC_BENCH_REPORT, nil)
		table.clear(self.calls)
		eq(runSpec(ctx, self, 0, nil, { no_bench = true }), 0)
		eq(cargoEnv(self).SPEC_BENCH_REPORT, nil)
		table.clear(self.calls)
		eq(runSpec(ctx, self), 0) -- this run's own report replaces it
		eq(cargoEnv(self).SPEC_BENCH_REPORT, self.cfg.out .. "/bench.json")
	end)

	case("a failed bench fails the spec even when the cucumber spec passes", function(ctx)
		local self = setUp(ctx)
		eq(runSpec(ctx, self, 1), 1)
		contains(table.concat(self.logged, "\n"), "the bench failed a gate")
	end)

	case("a failed cucumber spec fails it", function(ctx)
		local self = setUp(ctx)
		self.cargo = 101
		eq(runSpec(ctx, self), 101)
	end)

	case("without the bench the module is built and there is no report", function(ctx)
		local self = setUp(ctx)
		eq(runSpec(ctx, self, 0, nil, { no_bench = true }), 0)
		eq(#self.buildModule.calls, 1)
		eq(cargoEnv(self).SPEC_BENCH_REPORT, nil)
	end)

	case("coverage without the bench checks the pins only and runs the instrumented library", function(ctx)
		local self = setUp(ctx)
		eq(runSpec(ctx, self, 0, nil, { no_bench = true, coverage = true }), 0)
		eq(#self.checkPins.calls, 1)
		eq(#self.buildModule.calls, 0)
		local env = cargoEnv(self)
		eq(env.SPEC_LIBRARY, self.module.root .. "/instrumented.so")
		ok(K.endswith(env.LLVM_PROFILE_FILE, "%p-%m.profraw"))
		eq(#self.coverageReport.calls, 1)
		ok(self.cfg.checked)
	end)

	case("coverage that misses lines fails the spec", function(ctx)
		local self = setUp(ctx)
		ctx:patch(K, "coverage_report", function()
			return 1
		end)
		eq(runSpec(ctx, self, 0, nil, { no_bench = true, coverage = true }), 1)
	end)

	case("coverage with the bench builds and benches first", function(ctx)
		local self = setUp(ctx)
		eq(runSpec(ctx, self, 0, nil, { coverage = true }), 0)
		ok(cargoEnv(self).SPEC_BENCH_REPORT ~= nil)
	end)

	case("coverage with no profile written is a refusal", function(ctx)
		local self = setUp(ctx)
		ctx:patch(K, "rmtree", function() end)
		ctx:patch(K, "glob", function()
			return {}
		end)
		contains(raisesExit(runSpec, ctx, self, 0, nil, { no_bench = true, coverage = true }), "no coverage profile was written")
	end)
end)

-- --------------------------------------------------------------------------------------------------- Commands

suite("Commands", function(case)
	-- `command` and `passthrough` send each command to its function.
	local function setUp(ctx)
		local self = {}
		self.module = newModule(ctx, MODULE("m") .. LUTE_REFERENCE() .. '[[reference]]\nname = "cjson"\nkind = "openresty"\n')
		self.config = self.module.dir .. "/kit.toml"
		return self
	end

	local function dispatch(ctx, self, argv, targets)
		local captured = ctx:capture()
		local started = {}
		for name, value in targets or {} do
			started[name] = ctx:patch(K, name, spy(value))
		end
		local code = K.command(self.config, argv)
		return code, started, captured.out()
	end

	case("each command reaches its function", function(ctx)
		local self = setUp(ctx)
		local code, started = dispatch(ctx, self, { "units", "--", "--save-baseline=x" }, { units = 3 })
		eq({ code, started.units.calls[1][2] }, { 3, { "--save-baseline=x" } })
		eq((dispatch(ctx, self, { "lint" }, { lint = 4 })), 4)
		code, started = dispatch(ctx, self, { "coverage-units", "--", "--html" }, { coverage_units = 5 })
		eq({ code, started.coverage_units.calls[1][2] }, { 5, { "--html" } })
		code, started = dispatch(ctx, self, { "doctor", "--strict" }, { doctor = 6 })
		eq({ code, started.doctor.calls[1][2] }, { 6, true })
		eq((dispatch(ctx, self, { "bench", "--trials", "3" }, { bench = 7 })), 7)
		code, started = dispatch(ctx, self, { "spec", "--no-bench", "--coverage" }, { spec = 8 })
		local args = started.spec.calls[1][2]
		eq({ code, args.no_bench, args.coverage }, { 8, true, true })
		code, started = dispatch(ctx, self, { "profile", "op", "--side", "neoc", "--iterations", "5" }, { profile = 9 })
		eq({ code, started.profile.calls[1][2].operation }, { 9, "op" })
		local out
		code, _, out = dispatch(ctx, self, { "build" }, { build = { neoc = {} } })
		eq({ code, json.loads(out) }, { 0, { neoc = {} } })
	end)

	case("the passthrough commands name the tool", function(ctx)
		local self = setUp(ctx)
		for _, tool in { "neoc", "lute", "luajit", "resty" } do
			local _, started = dispatch(ctx, self, { tool, "a", "b" }, { passthrough = 0 })
			eq({ started.passthrough.calls[1][2], started.passthrough.calls[1][3] }, { tool, { "a", "b" } })
		end
	end)

	case("sh is a shell", function(ctx)
		local self = setUp(ctx)
		local execvp = ctx:patch(K, "execvp", spy(nil))
		K.command(self.config, { "sh", "-c", "true" })
		eq(execvp.calls[1], { "bash", { "bash", "-c", "true" } })
	end)

	-- runs passthrough with execvp stood in for: the program and arguments it would have run
	local function passthrough(ctx, self, tool: string, rest, referenceName)
		local cfg = K.Config(self.config)
		K.environ.KIT_REFERENCE = referenceName
		local exec = ctx:patch(K, "execvp", spy(nil))
		K.passthrough(cfg, tool, rest or { "x" })
		return exec.calls[1]
	end

	case("neoc runs after the module is built and no lua cpath is set", function(ctx)
		local self = setUp(ctx)
		local built = ctx:patch(K, "build_module", spy({}))
		K.environ.LUA_CPATH = nil
		eq(passthrough(ctx, self, "neoc"), { K.NEOC, { K.NEOC, "x" } })
		eq(#built.calls, 1)
		eq(K.environ.LUA_CPATH, nil) -- neoc finds a native library only through an alias or a path (decision 033)
	end)

	case("lute runs the pinned binary even when it is the unoptimised one because it only runs a script", function(ctx)
		local self = setUp(ctx)
		local lute = program(self.module.root .. "/lute", "1.0.0")
		K.environ.LUTE = lute
		ctx:patch(K, "LUTE_UNOPTIMISED", { [K.sha256_hex(readFile(lute))] = "linux-aarch64" })
		table.clear(K._LUTE_VERSIONS)
		eq(passthrough(ctx, self, "lute", { "run", "s.luau" }), { P.resolve(lute), { P.resolve(lute), "run", "s.luau" } })
	end)

	case("lute without a lute reference still needs a named binary", function(ctx)
		local module = newModule(ctx, MODULE("m"))
		K.environ.LUTE = nil
		contains(raisesDrift(K.passthrough, K.Config(module.dir .. "/kit.toml"), "lute", {}), "reference lute")
	end)

	case("luajit and resty run with a reference loadable", function(ctx)
		local self = setUp(ctx)
		local built = ctx:patch(K, "build_reference", spy({ LUA_PATH = "p" }))
		eq(passthrough(ctx, self, "luajit"), { K.LUAJIT, { K.LUAJIT, "x" } })
		eq(built.calls[#built.calls][2].name, "lute-json") -- the first reference, by default
		eq(passthrough(ctx, self, "resty", nil, "cjson"), { K.RESTY, { K.RESTY, "x" } })
		eq(built.calls[#built.calls][2].name, "cjson")
		eq(K.environ.LUA_PATH, "p")
	end)
end)

-- -------------------------------------------------------------------------------------------------- Resolver

suite("Resolver", function(case)
	-- The reserved namespaces and the built-in names are neoc's, and the kit asks neoc: these tests tie the two.
	local function reservedByNeoc()
		local mounts = regex.compile([=[pub const MOUNTS: &\[&str\] = &\[([^\]]*)\];]=]):search(neocSource("crates/neoc-vm-lute/src/lib.rs") or "")
		local aliasPattern = regex.compile([[pub const ALIAS: &str = "(\w+)";]])
		local alias = aliasPattern:search(neocSource("crates/neoc-vm-core/src/lute.rs") or "")
		local own = aliasPattern:search(neocSource("crates/neoc-vm-core/src/modules.rs") or "")
		ok(mounts and alias and own, "the resolver's reserved names are no longer declared as this test reads them")
		contains(
			neocSource("crates/neoc-vm-core/src/luau_require.rs") or "",
			"alias.to_ascii_lowercase()",
			"the resolver no longer lowercases an alias: doctor's case-insensitive check must follow"
		)
		local names = { [alias[1]] = true, [own[1]] = true }
		for _, name in regex.compile([["(\w+)"]]):findall(mounts[1]) do
			names[name] = true
		end
		return names
	end

	case("the reserved namespaces are those the resolver mounts", function()
		if not neocSource("crates/neoc-vm-lute/src/lib.rs") then
			return skip("Resolver: the reserved namespaces are those the resolver mounts", "not a NeoC checkout")
		end
		local mounted = reservedByNeoc()
		eq(mounted, { std = true, batteries = true, lute = true, neoc = true })
		local reserved = {}
		for _, name in K.RESERVED_NAMESPACES do
			reserved[name] = true
		end
		eq(reserved, mounted)
	end)

	local function project(ctx, alias: string): string
		local root = ctx:tempdir()
		writeFile(root .. "/.luaurc", json.dumps({ aliases = { [alias] = "./mine" } }))
		writeFile(root .. "/mine/json.luau", "return 'mine'\n")
		writeFile(root .. "/main.luau", `print(tostring(require('@{alias}/json')))\n`)
		return root
	end

	local function required(ctx, alias: string): string
		local root = project(ctx, alias)
		local done = K.subprocess_run({ realNeoc(), "run", "--no-prompt", "main.luau" }, { cwd = root, capture_output = true })
		return K.strip(done.stdout)
	end

	case("neoc ignores a project alias in every reserved namespace and any case and takes others", function(ctx)
		if not realNeoc() then
			return skip("Resolver: neoc ignores a project alias", "no neoc: set KIT_NEOC")
		end
		for _, alias in { "std", "STD", "Std", "lute", "LUTE", "Lute", "neoc", "NEOC", "Neoc" } do
			ok(K.reserved(alias) ~= nil, alias)
			ok(required(ctx, alias) ~= "mine", `neoc let a project's {K.repr(alias)} alias win`)
		end
		-- `@batteries` is Lute's library's own alias: a script reaches it only through its own configuration, as under
		-- Lute (story 030, step 13), so the project's alias is taken; the kit still reserves the name for modules
		for _, alias in { "batteries", "BATTERIES" } do
			ok(K.reserved(alias) ~= nil, alias)
			eq(required(ctx, alias), "mine", alias)
		end
		for _, alias in { "stdlib", "lutes", "acme_std", "neocs" } do
			eq(required(ctx, alias), "mine", alias)
		end
	end)

	case("the kit asks neoc which names are built in modules", function(ctx)
		if not realNeoc() then
			return skip("Resolver: the kit asks neoc which names are built in modules", "no neoc: set KIT_NEOC")
		end
		ctx:patch(K, "NEOC", realNeoc())
		K.environ.NEOC_ALLOW = "@lute/process"
		eq(K.builtin_grant("@lute/process"), "grantable")
		eq(K.builtin_grant("@lute/fs"), "grantable")
		eq(K.builtin_grant("@neoc/fs"), "grantable")
		eq(K.builtin_grant("@std/json"), "library")
		-- a script cannot require `@batteries` (Lute's library's own alias), so it is no module a script is granted
		for _, grant in { "@lute/nope", "@simd_json", "@neoc/nope", "@neoc", "@lute", "@batteries/glob" } do
			eq(K.builtin_grant(grant), "unknown", grant)
		end
	end)

	case("a parent neoc json that grants the built in does not change the answer", function(ctx)
		if not realNeoc() then
			return skip("Resolver: a parent neoc json", "no neoc: set KIT_NEOC")
		end
		-- TMPDIR inside a project whose neoc.json allows @lute/fs: neoc's upward lookup would find that grant
		ctx:patch(K, "NEOC", realNeoc())
		local projectRoot = ctx:tempdir()
		writeFile(projectRoot .. "/neoc.json", '{ "allow": ["@lute/fs"] }')
		K.mkdir_p(projectRoot .. "/tmp")
		ctx:patch(K, "tempdir", projectRoot .. "/tmp")
		eq(K.builtin_grant("@lute/fs"), "grantable")
		eq(K.builtin_grant("@neoc/fs"), "grantable")
	end)

	case("every built in lute module neoc registers is grantable", function(ctx)
		if not realNeoc() then
			return skip("Resolver: every built in lute module neoc registers is grantable", "no neoc: set KIT_NEOC")
		end
		ctx:patch(K, "NEOC", realNeoc())
		local found = false
		for _, entry in K.listdir(P.join(CHECKOUT, "crates/neoc-vm-lute-native")) do
			if entry.type == "dir" and P.is_file(P.join(CHECKOUT, "crates/neoc-vm-lute-native", entry.name, "Cargo.toml")) then
				found = true
				if entry.name ~= "net" then -- `@lute/net` is a folder with a module of its own and `client`, `server`: asked below
					eq(K.builtin_grant(`@lute/{entry.name}`), "grantable", entry.name)
				end
			end
		end
		if found then
			eq(K.builtin_grant("@lute/net"), "grantable")
		end
	end)

	local function harnessRoot(ctx, script: string): string
		local root = ctx:tempdir()
		K.copy_file(HERE .. "/harness.lua", root .. "/harness.lua")
		writeFile(root .. "/" .. script, "")
		return root
	end

	local function neocRun(root: string, args)
		local command = { realNeoc(), "run", "--no-prompt" }
		K.extend(command, args)
		return K.subprocess_run(command, { cwd = root, capture_output = true })
	end

	case("neoc with lute process granted still runs the neoc branch of the harness", function(ctx)
		if not realNeoc() then
			return skip("Resolver: neoc with lute process granted", "no neoc: set KIT_NEOC")
		end
		-- the finding: the harness took the Lute branch under neoc whenever @lute/process was granted and no option
		-- was given; it now names its runtime from the kit's option, and from nothing it has loaded
		local root = harnessRoot(ctx, "b.lua")
		for _, required in { "harness", "./harness" } do -- by name, as bench.lua does, and by path
			writeFile(
				root .. "/b.lua",
				`local harness = require("{required}")\n`
					.. 'harness.run { { name = "op", fn = function(x) return x end, input = 1 } }\n'
					.. 'print("runtime " .. harness.runtime)\n'
			)
			for _, allow in { "@neoc/time", "@lute/process,@neoc/time" } do
				for _, options in { {}, { "runtime=neoc" } } do
					local args = { "--allow", allow, "b.lua" }
					K.extend(args, options)
					local done = neocRun(root, args)
					local case_ = `{required} {allow} {table.concat(options, " ")}`
					eq(done.returncode, 0, case_ .. done.stderr)
					contains(done.stdout, "runtime neoc", case_)
					matches(done.stdout, [[time op \d]])
					contains(done.stdout, "check op 1")
				end
			end
		end
	end)

	case("the harness under neoc with runtime lute reads the arguments a lute script passes", function(ctx)
		if not realNeoc() then
			return skip("Resolver: the harness under neoc with runtime lute", "no neoc: set KIT_NEOC")
		end
		local root = harnessRoot(ctx, "l.luau")
		writeFile(
			root .. "/l.luau",
			'local harness = require("./harness")\nlocal process = require("@lute/process")\n'
				.. 'harness.run({ { name = "op", fn = function(x) return x end, input = 2 } }, process.args)\n'
				.. 'print("runtime " .. harness.runtime)\n'
		)
		local done = neocRun(root, { "--allow", "@lute/process", "l.luau", "runtime=lute", "iterations=3" })
		eq(done.returncode, 0, done.stderr)
		contains(done.stdout, "runtime lute")
		contains(done.stdout, "check op 2")
	end)

	case("the harness prints its completion record last with the nonce and not when it raised", function(ctx)
		if not realNeoc() then
			return skip("Resolver: the harness prints its completion record", "no neoc: set KIT_NEOC")
		end
		local root = harnessRoot(ctx, "b.lua")
		writeFile(
			root .. "/b.lua",
			'require("harness").run {\n'
				.. '  { name = "op", fn = function(x) return x end, input = 1 },\n'
				.. '  { name = "missing" },\n'
				.. '  { name = "bad", fn = function() error("boom") end },\n}\n'
		)
		local function run(...)
			local args = { "--allow", "@neoc/time", "b.lua", "runtime=neoc", ... }
			return neocRun(root, args)
		end
		local function lastLine(done)
			local out = K.splitlines(done.stdout)
			return out[#out]
		end
		local done = run("nonce=abc123")
		eq(done.returncode, 0, done.stderr)
		eq(lastLine(done), "neoc-kit-harness: done abc123")
		contains(done.stdout, "unsupported missing") -- an operation a side does not offer, and it finished
		local count = 0
		for _ in string.gmatch(done.stdout, "done") do
			count += 1
		end
		eq(count, 1)
		eq(lastLine(run("only=op", "nonce=abc123")), "neoc-kit-harness: done abc123")
		-- run by hand, with no nonce, the record has none
		eq(lastLine(run()), "neoc-kit-harness: done")
		local refused = run("only=nope", "nonce=abc123")
		ok(refused.returncode ~= 0)
		lacks(refused.stdout, "done")
	end)

	case("the harness given no operations finishes unless one was asked for by name", function(ctx)
		if not realNeoc() then
			return skip("Resolver: the harness given no operations", "no neoc: set KIT_NEOC")
		end
		local root = harnessRoot(ctx, "b.lua")
		writeFile(root .. "/b.lua", 'require("harness").run {}\n')
		local function run(...)
			local args = { "--allow", "@neoc/time", "b.lua", "runtime=neoc", ... }
			return neocRun(root, args)
		end
		local done = run()
		eq({ done.returncode, done.stdout, done.stderr }, { 0, "neoc-kit-harness: done\n", "" })
		local refused = run("only=op")
		ok(refused.returncode ~= 0)
		contains(refused.stderr, "no operation named op")
		lacks(refused.stdout, "done")
	end)

	case("a neoc without std time names the fix", function(ctx)
		if not realNeoc() then
			return skip("Resolver: a neoc without std time", "no neoc: set KIT_NEOC")
		end
		local root = harnessRoot(ctx, "b.lua")
		writeFile(root .. "/b.lua", 'require("./harness").run { { name = "op", fn = function() end } }\n')
		local done = neocRun(root, { "b.lua" })
		ok(done.returncode ~= 0)
		contains(done.stderr, "runtime=neoc needs @neoc/time")
	end)

	case("an unknown runtime is an error", function(ctx)
		if not realNeoc() then
			return skip("Resolver: an unknown runtime is an error", "no neoc: set KIT_NEOC")
		end
		local root = harnessRoot(ctx, "b.lua")
		writeFile(root .. "/b.lua", 'require("harness").run { { name = "op", fn = function() end } }\n')
		local done = neocRun(root, { "--allow", "@neoc/time", "b.lua", "runtime=go" })
		ok(done.returncode ~= 0)
		contains(done.stderr, "unknown runtime go")
	end)

	case("a script that requires the harness by path passes the arguments neoc hides from modules", function(ctx)
		-- a module neoc runs by path has a global table of its own, which has no `_NEOC_ARGS`
		if not realNeoc() then
			return skip("Resolver: a script that requires the harness by path", "no neoc: set KIT_NEOC")
		end
		local root = harnessRoot(ctx, "b.lua")
		writeFile(root .. "/b.lua", 'require("./harness").run({ { name = "op", fn = function() end } }, _NEOC_ARGS)\n')
		local done = neocRun(root, { "--allow", "@neoc/time", "b.lua", "runtime=go" })
		contains(done.stderr, "unknown runtime go")
	end)
end)

-- --------------------------------------------------------------------------------------------- ReviewFixes

suite("ReviewFixes", function(case)
	case("a pull_request trigger with nothing after it is a trigger", function(ctx)
		local root = ctx:tempdir()
		writeFile(
			root .. "/.github/workflows/ci.yml",
			"on:\n  push:\n    branches: [main]\n  pull_request:\njobs:\n  test:\n    uses: flying-dice/neoc/.github/workflows/native-module-ci.yml@develop\n    with:\n      neoc: edge\n"
		)
		local k = { release = false, version = "edge", tag = function() return nil end }
		local found = {}
		K.check_workflow(root, k, "ci.yml", "native-module-ci.yml", found)
		eq(found, {})
		writeFile(root .. "/.github/workflows/ci.yml", "on:\n  push:\njobs:\n  test:\n    uses: flying-dice/neoc/.github/workflows/native-module-ci.yml@develop\n    with:\n      neoc: edge\n")
		found = {}
		K.check_workflow(root, k, "ci.yml", "native-module-ci.yml", found)
		eq(#found, 1)
		contains(found[1][2], "does not run on pull_request")
	end)

	case("a flow sequence or mapping may span lines, with quotes", function(ctx)
		local root = ctx:tempdir()
		writeFile(
			root .. "/.github/workflows/ci.yml",
			"on:\n  push:\n    branches: [main,\n      'release/**']\n  pull_request: {\n    branches: [\"a, b\",\n      c] }\njobs:\n  test:\n    uses: flying-dice/neoc/.github/workflows/native-module-ci.yml@develop\n    with: { neoc: edge,\n      spec-args: '--trials 3' }\n"
		)
		local k = { release = false, version = "edge", tag = function() return nil end }
		local found = {}
		K.check_workflow(root, k, "ci.yml", "native-module-ci.yml", found)
		eq(found, {})
		local yaml = require("./lib/yaml")
		local data = yaml.loads("a: [x,\n  'y: z', # c\n  w]\nb:\n  - [1,\n    2]\n")
		eq(data.a, { "x", "y: z", "w" })
		eq(data.b, { { 1, 2 } })
		raises(yaml.loads, "a: [x,\n  y\n")
	end)

	case("a variable left out of a child's environment is unset in it, captured or not", function(ctx)
		local name = "HOME"
		if K.environ[name] == nil then
			return skip("ReviewFixes: a variable left out", "no HOME to remove")
		end
		local env = K.env_with({})
		env[name] = nil
		local done = K.subprocess_run({ "sh", "-c", 'printf %s "${HOME-unset}"' }, { env = env, capture_output = true })
		eq(done.stdout, "unset")
		local root = ctx:tempdir()
		local script = root .. "/probe"
		writeFile(script, '#!/bin/sh\nprintf %s "${HOME-unset}" > "' .. root .. '/seen"\n')
		K.chmod(script, "755")
		K.subprocess_run({ script }, { env = env })
		eq(readFile(root .. "/seen"), "unset")
	end)

	case("a timing that is not positive and finite is refused before grading", function()
		local function run(time, theirs)
			local mk = function(t)
				return { time = json.object({ { "op", t } }), check = json.object({ { "op", "a" } }), error = {}, unsupported = {} }
			end
			return K.judge("op", { name = "r" }, { mk(time), mk(time) }, { mk(theirs), mk(theirs) }, true, 1.5, nil)
		end
		for _, pair in { { 0, 0 }, { -1, 1 }, { 1, 0 }, { 1, math.huge }, { 0 / 0, 1 } } do
			local entry, result, _, _, problem = run(pair[1], pair[2])
			eq(problem, "fail", tostring(pair[1]) .. "," .. tostring(pair[2]))
			contains(result, "not a positive, finite number")
			eq(entry.ratio, nil)
		end
		eq(select(5, run(1, 1)), nil)
	end)

	case("an empty reference table still selects one openresty reference", function(ctx)
		local module = newModule(ctx, MODULE("m"))
		K.write_text(module.dir .. "/kit.toml", MODULE("m") .. "[reference]\n")
		local cfg = module.config()
		eq(#cfg.references, 1)
		eq(cfg.references[1].kind, "openresty")
	end)

	case("a switch given a value is a usage error", function(ctx)
		local captured = ctx:capture()
		for _, word in { "--no-bench=false", "--coverage=0", "--unconstrained=no" } do
			local err = raises(K.parse_args, { "spec", word }, "c")
			eq(err.code, 2)
			contains(captured.err(), "ignored explicit argument")
		end
		eq(K.parse_args({ "spec", "--no-bench" }, "c").no_bench, true)
	end)

	case("a hung lute binary is a diagnostic after the deadline", function(ctx)
		local module = newModule(ctx, MODULE("m") .. LUTE_REFERENCE())
		local cfg = module.config()
		local lute = module.root .. "/lute"
		writeFile(lute, "#!/bin/sh\nsleep 30\n")
		K.chmod(lute, "755")
		K.environ.LUTE = lute
		ctx:patch(K, "LUTE_VERSION_TIMEOUT", 1)
		contains(raisesDrift(K.lute_binary, cfg, cfg.references[1]), "reports 'no version'")
	end)

	case("a hung neoc is a diagnostic after the deadline when asked about a grant", function(ctx)
		local root = ctx:tempdir()
		writeFile(root .. "/neoc", "#!/bin/sh\nsleep 30\n")
		K.chmod(root .. "/neoc", "755")
		ctx:patch(K, "NEOC", root .. "/neoc")
		ctx:patch(K, "GRANT_PROBE_TIMEOUT", 1)
		contains(raisesDrift(K.builtin_grant, "@lute/fs"), "timed out after 1 seconds")
	end)

	case("resolve takes the parent of a symbolic link's target, not of the link", function(ctx)
		local root = P.resolve(ctx:tempdir())
		K.mkdir_p(root .. "/real/sub")
		K.subprocess_run({ "ln", "-s", root .. "/real/sub", root .. "/link" }, { check = true })
		eq(P.resolve(root .. "/link/.."), root .. "/real")
		eq(P.resolve(root .. "/link/../sub/../link"), root .. "/real/link")
		eq(P.resolve(root .. "/missing/../real"), root .. "/real")
	end)

	case("a search does not enter a symbolic link to a folder but matches a linked file", function(ctx)
		local root = P.resolve(ctx:tempdir())
		writeFile(root .. "/real/a.rs", "")
		writeFile(root .. "/src/b.rs", "")
		K.subprocess_run({ "ln", "-s", root .. "/real", root .. "/src/linked" }, { check = true })
		K.subprocess_run({ "ln", "-s", root .. "/real/a.rs", root .. "/src/c.rs" }, { check = true })
		eq(K.rglob(root .. "/src", ".rs"), { root .. "/src/b.rs", root .. "/src/c.rs" })
	end)
end)

-- ------------------------------------------------------------------------------------------------------ run

local registered = test._registered()
local result = runner.run(registered)
reporter.simple(result)
if #skipped > 0 then
	print(`Skipped inside cases that pass ({#skipped}):`)
	for _, line in skipped do
		print("  " .. line)
	end
end
process.exit(if result.failed ~= 0 then 1 else 0)
