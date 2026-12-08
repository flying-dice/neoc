--!nonstrict
-- The command line: doctor, the argument parser (what argparse did), `command` and `main`.

return function(K)
	local json = K.json

	K.DOC = [[neoc module kit: test, bench and profile a neoc native module against Lute (or OpenResty) references.

Run from a module repository mounted at /work (kit.toml defaults to bench/kit.toml; --config PATH or
KIT_CONFIG picks another, before the command):

  neoc-kit spec    [--no-bench] [--coverage] [bench options]   the module's spec against the built library
                   (benches first); --coverage runs it against an instrumented library: 100% of src/ lines or fail
  neoc-kit bench   [--trials N] [--cpu N] [--memory SIZE] [--unconstrained]   neoc against every reference
  neoc-kit units   [-- gungraun args, e.g. --save-baseline=NAME | --baseline=NAME]
  neoc-kit coverage-units [-- cargo llvm-cov args]   the module's Rust unit tests, Luau embedded: 100% of src/ lines
  neoc-kit lint                    rustfmt's default style and clippy -D warnings, on every target
  neoc-kit profile OPERATION [--side neoc|REFERENCE|all] [--iterations N] [--perf]
                   [--save-baseline NAME | --baseline NAME]
  neoc-kit build
  neoc-kit doctor [--strict]       the module's names (never a reserved one), this kit's NeoC, the module's pins
                                   checked against it, and the DRY rules (warned; --strict, as CI runs it, fails on
                                   them). Builds nothing
  neoc-kit neoc ARGS...            the image's neoc (require the built module through an alias)
  neoc-kit lute ARGS...            the pinned Lute (LUTE, or lute in kit.toml)
  neoc-kit luajit|resty ARGS...    with a reference loadable (KIT_REFERENCE, default the first)
  neoc-kit sh

bench pins every run to one CPU and caps its data memory unless --unconstrained.
Reports go to <kit.toml folder>/out/.

One NeoC version: the kit is published per NeoC version (ghcr.io/flying-dice/neoc-module-kit:<version>, :edge)
and carries that NeoC's neoc. Every command first names it, then refuses a module whose Cargo.lock
pins neoc-module or neoc-module-spec to another NeoC release or mlua to another version, locks a second
mlua-ir (one besides neoc-module's) or a second cucumber (one besides neoc-module-spec's), a library the
kit's neoc would not load (`neoc module check`), and (units) a gungraun other than the kit's gungraun-runner.

References are never built. kind = "lute" runs a Luau script (script = ..., default bench.lute.luau beside
the bench script) on the pinned Lute release binary, doing the same work through Lute's own library (@std,
@batteries, @lute/*): the binary comes from the LUTE environment variable, else `lute = "path"` in the
reference or [bench] of kit.toml, and must be Lute 1.0.0 (KIT_LUTE_VERSION names another pin), not Lute's published
arm64 binary, which is unoptimised (a benchmark against it would flatter neoc). Where no optimised Lute exists,
KIT_LUTE_NOT_MEASURED=<reason> reports every `lute` reference as NOT MEASURED, never as a pass. Every side is told its
runtime (runtime=neoc|luajit|lute). kind = "openresty" loads a library OpenResty ships (cjson, ...); kind = "lua" uses
a pinned git revision of plain Lua sources as published; neither is the default of a neoc module (`lute` is
recommended there), and the kind defaults to openresty only so existing kit.toml files keep working.
]]

	--- The module's names, the kit, the module and its pins, without building anything; then the DRY rules: warnings,
	--- or with `strict` (as NeoC's reusable workflows run it) a refusal. A reserved name or an alias in a grant is always
	--- a refusal.
	function K.doctor(cfg, strict: boolean?)
		local k = K.kit()
		K.print(json.dumps(
			json.object({
				{ "kit", k:report() },
				{ "module", cfg.name },
				{ "project", cfg.project },
				{ "config", cfg.path },
			}),
			2
		))
		local names = K.check_names(cfg)
		if #names > 0 then
			local listed = {}
			for _, finding in names do
				table.insert(listed, `[{finding[1]}] {finding[2]}`)
			end
			K.drift(
				`neoc-module-kit: {#names} name(s) refused (decision 033; tooling/module-kit/README.md, "Reserved names"):\n  - {table.concat(listed, "\n  - ")}`
			)
		end
		K.print("names: none reserved, every alias file read, every @ grant a built-in module")
		K.check_pins(cfg)
		K.print("pins match this kit")
		local findings = K.check_template(cfg)
		if #findings == 0 then
			K.print("DRY: every rule holds; what modules share comes from NeoC")
			return 0
		end
		local listed = {}
		for _, finding in findings do
			table.insert(listed, `[{finding[1]}] {finding[2]}`)
		end
		local joined = table.concat(listed, "\n  - ")
		if strict then
			K.drift(`neoc-module-kit: {#findings} DRY rule finding(s) (tooling/module-kit/README.md, "DRY rules"):\n  - {joined}`)
		end
		K.log(`kit: warning: {#findings} DRY rule finding(s); \`doctor --strict\`, which CI runs, fails on them:\n  - {joined}`)
		return 0
	end

	-- ------------------------------------------------------------------------------------------------ arguments

	local USAGE = "usage: neoc-kit [-h] [--config CONFIG]\n                {bench,spec,profile,build,doctor,units,lint,coverage-units} ...\n"

	--- Ends the run as argparse does for a usage error: usage and the message on stderr, status 2.
	local function usageError(message: string)
		K.err_write(USAGE .. `neoc-kit: error: {message}\n`)
		error({ kind = "SystemExit", code = 2 })
	end

	local function helpExit()
		K.out_write(
			USAGE
				.. "\n"
				.. K.DOC
				.. "\npositional arguments:\n  {bench,spec,profile,build,doctor,units,lint,coverage-units}\n    bench               rotated timing against every reference\n    spec                the cucumber spec against the built library (benches first)\n    profile             instruction counts, annotated hot spots, flamegraph\n    build               build the module and every reference\n    doctor              this kit's NeoC, the module's pins and the DRY rules; builds nothing\n    units               the module's gungraun unit benches (arguments after -- go to gungraun)\n    lint                rustfmt's default style and clippy -D warnings, on every target\n    coverage-units      the module's unit tests under cargo llvm-cov; fail under 100% of src/ lines\n\noptions:\n  -h, --help            show this help message and exit\n  --config CONFIG       the module's kit.toml (default bench/kit.toml)\n"
		)
		error({ kind = "SystemExit", code = 0 })
	end

	local BENCH_OPTIONS = {
		["--trials"] = { name = "trials", kind = "int" },
		["--cpu"] = { name = "cpu", kind = "int" },
		["--memory"] = { name = "memory", kind = "size" },
		["--unconstrained"] = { name = "unconstrained", kind = "flag" },
	}
	local OPTIONS = {
		bench = BENCH_OPTIONS,
		spec = {
			["--no-bench"] = { name = "no_bench", kind = "flag" },
			["--coverage"] = { name = "coverage", kind = "flag" },
			["--trials"] = BENCH_OPTIONS["--trials"],
			["--cpu"] = BENCH_OPTIONS["--cpu"],
			["--memory"] = BENCH_OPTIONS["--memory"],
			["--unconstrained"] = BENCH_OPTIONS["--unconstrained"],
		},
		profile = {
			["--side"] = { name = "side", kind = "string" },
			["--iterations"] = { name = "iterations", kind = "int" },
			["--perf"] = { name = "perf", kind = "flag" },
			["--save-baseline"] = { name = "save_baseline", kind = "string" },
			["--baseline"] = { name = "baseline", kind = "string" },
		},
		build = {},
		doctor = { ["--strict"] = { name = "strict", kind = "flag" } },
		units = {},
		lint = {},
		["coverage-units"] = {},
	}

	--- What argparse parsed `argv` into: a table with `command`, `config` and the command's options (defaults
	--- as the Python kit set them). Usage errors end the run with status 2.
	function K.parse_args(argv, config: string)
		local args = { config = config }
		local i = 1
		while argv[i] ~= nil and string.sub(argv[i], 1, 1) == "-" do
			local word = argv[i]
			if word == "-h" or word == "--help" then
				helpExit()
			elseif word == "--config" then
				if argv[i + 1] == nil then
					usageError("argument --config: expected one argument")
				end
				args.config = argv[i + 1]
				i += 2
			elseif K.startswith(word, "--config=") then
				args.config = string.sub(word, 10)
				i += 1
			else
				usageError("unrecognized arguments: " .. table.concat({ table.unpack(argv, i) }, " "))
			end
		end
		local command = argv[i]
		if command == nil then
			usageError("the following arguments are required: command")
		end
		local options = OPTIONS[command]
		if options == nil then
			usageError(`argument command: invalid choice: {K.repr(command)} (choose from 'bench', 'spec', 'profile', 'build', 'doctor', 'units', 'lint', 'coverage-units')`)
		end
		args.command = command
		if command == "bench" or command == "spec" then
			args.memory = K.size("1g")
		elseif command == "profile" then
			args.side = "all"
			args.iterations = 50
		end
		i += 1
		local unrecognized = {}
		local positional = {}
		while argv[i] ~= nil do
			local word = argv[i]
			local name, inline = string.match(word, "^(%-%-[^=]+)=(.*)$")
			name = name or word
			local option = options[name]
			if word == "-h" or word == "--help" then
				helpExit()
			elseif option == nil then
				if string.sub(word, 1, 1) == "-" and #word > 1 then
					table.insert(unrecognized, word)
				else
					table.insert(positional, word)
				end
				i += 1
			elseif option.kind == "flag" then
				if inline ~= nil then
					usageError(`argument {name}: ignored explicit argument {K.repr(inline)}`)
				end
				args[option.name] = true
				i += 1
			else
				local value = inline
				if value == nil then
					value = argv[i + 1]
					i += 1
					if value == nil then
						usageError(`argument {name}: expected one argument`)
					end
				end
				i += 1
				if option.kind == "int" then
					local number = tonumber(value)
					if number == nil or number ~= math.floor(number) or not string.match(value, "^%s*[+-]?%d+%s*$") then
						usageError(`argument {name}: invalid int value: {K.repr(value)}`)
					end
					args[option.name] = number
				elseif option.kind == "size" then
					local ok, size = pcall(K.size, value)
					if not ok then
						usageError(`argument {name}: {K.message(size)}`)
					end
					args[option.name] = size
				else
					args[option.name] = value
				end
			end
		end
		if command == "profile" then
			if #positional == 0 then
				usageError("the following arguments are required: operation")
			end
			args.operation = positional[1]
			table.remove(positional, 1)
		end
		for _, word in positional do
			table.insert(unrecognized, word)
		end
		if #unrecognized > 0 then
			usageError("unrecognized arguments: " .. table.concat(unrecognized, " "))
		end
		return args
	end

	local function withoutDashes(argv)
		local rest = {}
		for index = 2, #argv do
			if argv[index] ~= "--" then
				table.insert(rest, argv[index])
			end
		end
		return rest
	end

	function K.command(config: string, argv)
		local first = argv[1]
		if first == "units" then
			return K.units(K.Config(config), withoutDashes(argv))
		end
		if first == "lint" then
			return K.lint(K.Config(config))
		end
		if first == "coverage-units" then
			return K.coverage_units(K.Config(config), withoutDashes(argv))
		end
		if first == "neoc" or first == "lute" or first == "luajit" or first == "resty" or first == "sh" then
			local rest = {}
			for index = 2, #argv do
				table.insert(rest, argv[index])
			end
			if first == "sh" then
				local command = { "bash" }
				K.extend(command, rest)
				return K.execvp("bash", command)
			end
			return K.passthrough(K.Config(config), first, rest)
		end
		local args = K.parse_args(argv, config)
		local cfg = K.Config(args.config)
		if args.command == "doctor" then
			return K.doctor(cfg, args.strict == true)
		elseif args.command == "bench" then
			return K.bench(cfg, args)
		elseif args.command == "spec" then
			return K.spec(cfg, args)
		elseif args.command == "profile" then
			return K.profile(cfg, args)
		end
		local envs = K.build(cfg)
		local built = {}
		for _, side in K.side_order(cfg, envs) do
			table.insert(built, { side, envs[side] })
		end
		K.print(json.dumps(json.object(built), 2))
		return 0
	end

	--- The kit's entry point: `argv` is the command line without the program; returns the exit status.
	function K.main(argv)
		local config = K.getenv("KIT_CONFIG") or "bench/kit.toml"
		if #argv > 1 and argv[1] == "--config" then
			config = argv[2]
			argv = { table.unpack(argv, 3) }
		elseif argv[1] ~= nil and K.startswith(argv[1], "--config=") then
			config = string.sub(argv[1], 10)
			argv = { table.unpack(argv, 2) }
		end
		K.log(K.kit():describe())
		local ok, result = pcall(K.command, config, argv)
		if ok then
			return result
		end
		if K.is_drift(result) then
			K.log(K.message(result))
			return 2
		end
		error(result, 0)
	end
end
