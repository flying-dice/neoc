--!nonstrict
-- Building: the module's library (release, and instrumented for coverage), the references, the run folder, the
-- pinned Lute, and the coverage gate's report.

return function(K)
	local P = K.path
	local regex = K.regex
	local json = K.json

	function K.cargo_build(project: string, target: string, features, lib: string): string
		local command = {
			"cargo", "build", "--release", "--locked", "--lib",
			"--manifest-path", P.join(project, "Cargo.toml"), "--target-dir", target,
		}
		if features and #features > 0 then
			table.insert(command, "--features")
			table.insert(command, table.concat(features, ","))
		end
		K.run(command)
		return P.join(target, "release", `lib{lib}.so`)
	end

	--- A kind = "lua" reference's sources: a local path, or its pinned git revision, as published.
	function K.fetch(cfg, ref): string
		if ref.path ~= nil then
			return P.resolve(P.join(cfg.dir, ref.path))
		end
		local source = P.join(K.CACHE, "reference", ref.rev)
		if not P.exists(P.join(source, ".kit-ready")) then
			K.rmtree(source)
			K.mkdir_p(source)
			K.run({ "git", "init", "-q", source })
			K.run({ "git", "-C", source, "fetch", "-q", "--depth", "1", ref.git, ref.rev })
			K.run({ "git", "-C", source, "checkout", "-q", "FETCH_HEAD" })
			K.write_text(P.join(source, ".kit-ready"), "")
		end
		return source
	end

	function K.build_module(cfg)
		local module = cfg.module
		if not cfg.checked then
			K.check_pins(cfg) -- before the build: a pin that cannot work fails in seconds, not after it
		end
		local built = K.cargo_build(cfg.project, P.join(K.CACHE, "target", "module"), module.features or {}, module.lib or cfg.name)
		local folder = P.join(cfg.lib, "module")
		K.mkdir_p(folder)
		local library = P.join(folder, `neoc-{cfg.name}.so`)
		K.copy_file(built, library)
		-- and as cargo names it, which is the file the alias `@<name>` leads to: neoc finds a native library only through
		-- an alias or a path (decision 033), and grants it by its file's name without the `lib`, so this one is `<name>`
		K.copy_file(built, K.module_alias_target(cfg) .. ".so")
		if not cfg.checked then
			K.check_library(cfg, library)
			cfg.checked = true
		end
		return {}
	end

	--- Where the alias `@<name>` leads: the built library as cargo names it, without its extension (neoc adds it).
	function K.module_alias_target(cfg): string
		return P.resolve(P.join(cfg.lib, "module", `lib{cfg.name}`))
	end

	--- Would this kit's neoc load it? Reads the file: neoc_module_abi, luaopen_<name> and the ABI string.
	function K.check_library(cfg, library: string)
		local checked = K.subprocess_run({ K.NEOC, "module", "check", library, "--name", cfg.name }, { capture_output = true })
		if checked.returncode ~= 0 then
			local k = K.kit()
			local said = if checked.stderr ~= "" then checked.stderr else checked.stdout
			K.drift(
				`neoc-module-kit: this kit's neoc would not load {library}:\n  {K.strip(said)}\nThis kit ({k:describe()}) loads \`{k.abi}\`. Build the module against the same NeoC: {k:advice()} in Cargo.toml (mlua comes with it, as neoc_module::mlua: no mlua of your own), then \`cargo update -p neoc-module\`; or use the kit image of the NeoC your Cargo.lock pins.`
			)
		end
		K.log(`kit: {P.basename(library)} loads in this kit's neoc: {K.strip(checked.stdout)}`)
	end

	--- The release library with LLVM coverage instrumentation in the module's own crate only (not its dependencies,
	--- not the spec): every process that loads it writes a profile to LLVM_PROFILE_FILE when it exits.
	function K.build_instrumented(cfg): string
		local module = cfg.module
		local target = P.join(K.CACHE, "target", "coverage-features")
		local command = {
			"cargo", "rustc", "--release", "--locked", "--lib", "--manifest-path", P.join(cfg.project, "Cargo.toml"),
			"--target-dir", target,
		}
		if module.features and #module.features > 0 then
			table.insert(command, "--features")
			table.insert(command, table.concat(module.features, ","))
		end
		K.extend(command, { "--", "-C", "instrument-coverage" })
		K.run(command)
		local folder = P.join(cfg.lib, "coverage")
		K.mkdir_p(folder)
		local library = P.join(folder, `neoc-{cfg.name}.so`)
		K.copy_file(P.join(target, "release", `lib{module.lib or cfg.name}.so`), library)
		K.check_library(cfg, library)
		return library
	end

	--- llvm-profdata or llvm-cov from the toolchain's llvm-tools component, which matches its LLVM.
	function K.llvm_tool(name: string): string
		local sysroot = K.strip(K.subprocess_run({ "rustc", "--print", "sysroot" }, { capture_output = true, check = true }).stdout)
		local host = nil
		for _, line in K.splitlines(K.subprocess_run({ "rustc", "-vV" }, { capture_output = true, check = true }).stdout) do
			if K.startswith(line, "host:") then
				host = K.words(line)[2]
				break
			end
		end
		local tool = P.join(sysroot, "lib", "rustlib", host, "bin", name)
		if not P.is_file(tool) then
			K.system_exit(
				`{tool} not found: this kit image's toolchain lacks the llvm-tools component, which tooling/module-kit/Dockerfile installs; use a published kit image`
			)
		end
		return tool
	end

	-- What neither coverage gate counts: dependencies, the toolchain, and unit tests kept beside the code they test
	-- (src/<file>_tests.rs, included as `#[cfg(all(test, not(feature = "module")))] #[path = "<file>_tests.rs"] mod tests;`).
	K.COVERAGE_IGNORE = [[(registry|rustc)/|_tests\.rs$]]
	-- Where each neoc process of `spec --coverage` writes its profile.
	K.COVERAGE_PROFILES = "/tmp/neoc-kit-coverage"

	local MISSED = regex.compile([[^[\s|]*(\d+)\|\s*0\|]])

	--- The gate: 100% of the lines of the module's src/ (without *_tests.rs), as llvm-cov counts them. `summary` is
	--- llvm-cov's JSON export (-summary-only); `shown` its text view with instantiations, from which the lines that did
	--- not run are listed: llvm-cov misses a line when any instantiation of it misses it, which the merged view hides.
	--- Regions are reported, not gated (`?` after a call that fails only when memory runs out never takes its error
	--- path). Writes out/<name>.txt and .json, prints the report, returns 1 under 100%.
	function K.coverage_report(cfg, summary, shown: string, title: string, name: string): number
		local src = P.join(cfg.project, "src") .. "/"
		local function ours(path: string): boolean
			return K.startswith(path, src) and not K.endswith(path, "_tests.rs")
		end
		local files = {}
		local names = {}
		for _, file in summary.data[1].files do
			if ours(file.filename) then
				files[file.filename] = file.summary
				table.insert(names, file.filename)
			end
		end
		K.mkdir_p(cfg.out)
		K.write_text(P.join(cfg.out, `{name}.json`), json.dumps(summary, 2) .. "\n")
		if #names == 0 then
			K.system_exit(`{title}: llvm-cov reports no line of {src}: was the module built from there?`)
		end
		local missed = {}
		local current = if #names == 1 then names[1] else nil
		for _, line in K.splitlines(shown) do
			if K.startswith(line, "/") and K.endswith(line, ":") then
				current = string.sub(line, 1, -2)
				continue
			end
			local match = MISSED:match(line)
			if match and current and ours(current) then
				missed[current] = missed[current] or {}
				missed[current][tonumber(match[1])] = true
			end
		end
		local total, ran, regions, notcovered = 0, 0, 0, 0
		for _, path in names do
			local f = files[path]
			total += f.lines.count
			ran += f.lines.covered
			regions += f.regions.count
			notcovered += f.regions.notcovered
		end
		local regionsRan = regions - notcovered
		local rows, listed = {}, {}
		table.sort(names)
		for _, path in names do
			local f = files[path]
			local relative = P.relative_to(path, cfg.project) or path
			table.insert(
				rows,
				`  {relative}: {K.str(f.lines.covered)}/{K.str(f.lines.count)} lines ({string.format("%.1f", f.lines.percent)}%), {K.str(f.regions.count - f.regions.notcovered)}/{K.str(f.regions.count)} regions`
			)
			local source = K.splitlines(K.read_text(path) or "")
			local lineNumbers = {}
			for n in missed[path] or {} do
				table.insert(lineNumbers, n)
			end
			table.sort(lineNumbers)
			for _, n in lineNumbers do
				table.insert(listed, `  {relative}:{n}: {if n <= #source then K.strip(source[n]) else ""}`)
			end
		end
		local passed = ran == total
		local verdict = if passed then "pass" else "FAIL: under 100% of lines"
		local report = `{title}: {K.str(ran)}/{K.str(total)} lines of src/ ran ({string.format("%.2f", 100 * ran / math.max(total, 1))}%), regions {K.str(regionsRan)}/{K.str(regions)} (not gated): {verdict}\n{table.concat(rows, "\n")}`
		if not passed then
			report ..= "\n\nLines that did not run:\n" .. (if #listed > 0 then table.concat(listed, "\n") else "  (llvm-cov listed none: see the .json)")
		end
		report ..= "\n\n" .. K.kit():describe() .. "\n"
		K.write_text(P.join(cfg.out, `{name}.txt`), report)
		K.print(report)
		return if passed then 0 else 1
	end

	-- How long a probe of the Lute binary (`--version`) may take, in seconds, before it is taken for hung.
	K.LUTE_VERSION_TIMEOUT = 30

	K._LUTE_VERSIONS = {}
	K._LUTE_DIGESTS = {}

	--- Why this run does not measure `lute` references (KIT_LUTE_NOT_MEASURED names the reason), or nil. CI sets it
	--- where no optimised Lute exists (linux/arm64); the references are then reported as NOT MEASURED, never as a pass.
	function K.lute_not_measured(): string?
		local reason = K.strip(K.getenv("KIT_LUTE_NOT_MEASURED") or "")
		return if reason ~= "" then reason else nil
	end

	--- { reference name: reason } of the `lute` references this run does not measure.
	function K.not_measured(cfg)
		local reason = K.lute_not_measured()
		local skipped = {}
		if reason then
			local pairsList = {}
			for _, ref in cfg.references do
				if ref.kind == "lute" then
					table.insert(pairsList, { ref.name, reason })
				end
			end
			skipped = json.object(pairsList)
		end
		return skipped
	end

	--- The pinned Lute binary a `lute` reference runs on: the LUTE environment variable, else `lute = "path"` in the
	--- reference or [bench] (relative to kit.toml). Refuses a missing or non-executable file and any release but the
	--- pin, naming the fix; never looks on PATH, where an unpinned (or an unoptimised) Lute could be. For benchmarking
	--- (not `kit lute`, which only runs a script) it also refuses Lute's published arm64 binaries, which are unoptimised
	--- (LUTE_UNOPTIMISED).
	function K.lute_binary(cfg, ref, benchmarking: boolean?): string
		if benchmarking == nil then
			benchmarking = true
		end
		local fromEnv = K.getenv("LUTE")
		if fromEnv == "" then
			fromEnv = nil
		end
		local configured = fromEnv or ref.lute or cfg.bench.lute
		local base = P.basename(cfg.path)
		if not configured then
			K.drift(
				`neoc-module-kit: reference {ref.name} (kind = "lute") needs Lute {K.LUTE_VERSION}, and no Lute is named: set LUTE=/path/to/lute in the environment (the pinned release binary), or lute = "path" in the reference or [bench] of {base}`
			)
		end
		local binary = if fromEnv then configured else P.join(cfg.dir, configured)
		local where = if fromEnv then "LUTE" else `lute in {base}`
		if not P.is_file(binary) or not K.is_executable(binary) then
			K.drift(
				`neoc-module-kit: reference {ref.name}: {where} names {binary}, which is not an executable file: point it at the Lute {K.LUTE_VERSION} release binary`
			)
		end
		local key = P.resolve(binary)
		if K._LUTE_VERSIONS[key] == nil then
			local ok, done = pcall(K.subprocess_run, { key, "--version" }, { capture_output = true, timeout = K.LUTE_VERSION_TIMEOUT })
			if ok and done.returncode == 0 then
				K._LUTE_VERSIONS[key] = K.strip(if done.stdout ~= "" then done.stdout else done.stderr)
			else
				K._LUTE_VERSIONS[key] = ""
			end
		end
		local version = K._LUTE_VERSIONS[key]
		local words = K.words(version)
		if words[#words] ~= K.LUTE_VERSION then
			K.drift(
				`neoc-module-kit: reference {ref.name}: {binary} reports {if version ~= "" then K.repr(version) else K.repr("no version")}, not the pinned Lute {K.LUTE_VERSION} (\`lute --version\`): use the release binary the kit pins, so every module is measured against the same Lute`
			)
		end
		if benchmarking then
			if K._LUTE_DIGESTS[key] == nil then
				K._LUTE_DIGESTS[key] = K.sha256_hex(K.read_bytes(key))
			end
			local published = K.LUTE_UNOPTIMISED[K._LUTE_DIGESTS[key]]
			if published then
				K.drift(
					`neoc-module-kit: reference {ref.name}: {binary} is Lute {K.LUTE_VERSION}'s published {published} binary, which is unoptimised (its release job loses the Release build type, so it runs plain Luau 4-5x slower than a release build, and neoc would look fast against it): see .issues/lute/the-arm64-release-binary-is-unoptimised.md. Benchmark against a release build of Lute {K.LUTE_VERSION}: crates/neoc/benchmarks/lute/Dockerfile builds one, or build Lute from its tag as a release; or run on linux/x86_64, where the published binary is optimised`
				)
			end
		end
		return key
	end

	--- The Luau script a `lute` reference runs, relative to kit.toml, whether or not it exists: `script`, else the
	--- bench script's path with its name's extension replaced by `.lute.luau` (cases/bench.lua gives
	--- cases/bench.lute.luau).
	function K.lute_script_name(cfg, ref): string
		if ref.script ~= nil and ref.script ~= "" then
			return ref.script
		end
		local name = `{P.stem(cfg.script)}.lute.luau`
		local parent = P.dirname(cfg.script)
		return if parent == "." then name else P.join(parent, name)
	end

	--- The Luau script a `lute` reference runs (`lute_script_name`), which must exist.
	function K.lute_script(cfg, ref): string
		local script = K.lute_script_name(cfg, ref)
		if not P.is_file(P.join(cfg.dir, script)) then
			K.drift(
				`neoc-module-kit: reference {ref.name} (kind = "lute") runs {script}, which is not in {cfg.dir}: write it, doing the same work as the module's operations through Lute's own library (@std, @batteries, @lute/*), with harness.run as bench.lua does (require("./harness"), and harness.run(operations, process.args) from @lute/process, which is how Lute hands the script its arguments)`
			)
		end
		return script
	end

	--- The environment that lets LuaJIT require one reference (a `lute` reference needs none: it runs on the Lute
	--- binary alone). Nothing is compiled.
	function K.build_reference(cfg, ref)
		if ref.kind == "openresty" then
			return { LUA_CPATH = `{K.LUALIB}/?.so;;`, LUA_PATH = `./?.lua;{K.LUALIB}/?.lua;;` }
		end
		if ref.kind == "lua" then
			-- Plain Lua sources on LUA_PATH, after the run folder (harness, bench script).
			local source = K.fetch(cfg, ref)
			local patterns = ref.lua_path or { "?.lua", "?/init.lua" }
			local parts = { "./?.lua" }
			for _, pattern in patterns do
				table.insert(parts, P.join(source, pattern))
			end
			return { LUA_PATH = table.concat(parts, ";") .. ";;", LUA_CPATH = ";;" }
		end
		if ref.kind == "lute" then
			return {}
		end
		K.system_exit(`reference {ref.name}: unknown kind {K.repr(ref.kind)} ({table.concat(K.REFERENCE_KINDS, ", ")})`)
	end

	--- The sides of a run in their order: neoc, then each reference in kit.toml's order.
	function K.side_order(cfg, envs)
		local order = {}
		if envs.neoc ~= nil then
			table.insert(order, "neoc")
		end
		for _, ref in cfg.references do
			if envs[ref.name] ~= nil and ref.name ~= "neoc" then
				table.insert(order, ref.name)
			end
		end
		return order
	end

	--- Environments for each side: 'neoc' and every reference (or just those named, a set). A `lute` reference this
	--- run does not measure (`not_measured`) has none: it never runs.
	function K.build(cfg, only)
		local skipped = K.not_measured(cfg)
		local named = {}
		for _, name in json.keys(skipped) do
			if only and only[name] then
				table.insert(named, name)
			end
		end
		table.sort(named)
		if #named > 0 then
			K.system_exit(
				`{table.concat(named, ", ")}: NOT MEASURED in this run ({skipped[named[1]]}): there is nothing to profile there; profile neoc alone (--side neoc)`
			)
		end
		local chosen = {}
		for _, ref in cfg.references do
			if skipped[ref.name] == nil and (only == nil or only[ref.name]) then
				table.insert(chosen, ref)
			end
		end
		for _, ref in chosen do
			if ref.kind == "lute" then
				K.lute_binary(cfg, ref) -- before the build: a missing Lute fails in seconds, not after it
				K.lute_script(cfg, ref)
			end
		end
		local envs = { neoc = K.build_module(cfg) }
		for _, ref in chosen do
			envs[ref.name] = K.build_reference(cfg, ref)
		end
		return envs
	end

	--- A run folder: the module's bench files plus the harness, beside the bench script and each `lute` reference's
	--- script as well as at the root, so `require("./harness")` finds it wherever the script is and LuaJIT's
	--- `require("harness")` finds it at the root.
	function K.stage(cfg): string
		local folder = P.join(K.CACHE, "run")
		local skipped = K.not_measured(cfg) -- a reference this run does not measure never runs, so its script is not staged
		local scripts = { cfg.script }
		for _, ref in cfg.references do
			if ref.kind == "lute" and skipped[ref.name] == nil then
				table.insert(scripts, K.lute_script_name(cfg, ref))
			end
		end
		local scratch = P.resolve(folder)
		local besides = { [scratch] = true }
		for _, script in scripts do
			local beside = P.dirname(P.resolve(P.join(folder, script)))
			if scratch ~= beside and not P.is_relative_to(beside, scratch) then
				K.drift(
					`neoc-module-kit: the script {script} is outside the scratch folder {scratch} (the kit copies the harness beside each script, and never writes outside it): keep the script in the bench folder, {cfg.dir}`
				)
			end
			besides[beside] = true
		end
		K.rmtree(folder)
		K.copytree(cfg.dir, folder, "out")
		-- neoc requires the module through the alias of its name, `require("@<name>")`, as a user's script does. neoc's
		-- search for configuration stops at the folder it runs in, and reads the first of `.luaurc` and `.config.luau` it
		-- finds there, so the alias goes in the run folder's own configuration: written new when the bench folder has
		-- none, added to its `.luaurc` when that is plain JSON without the alias, and left as it is when that already names
		-- the module (the bench's own alias wins). A `.luaurc` the kit cannot rewrite without losing something (comments,
		-- trailing commas), or a `.config.luau`, is kept as it is: when it does not name the module, the kit says which alias
		-- to add, and the staged run itself decides (a configuration beside a script may name it).
		local target = K.module_alias_target(cfg)
		local luaurc, configLuau = P.join(folder, ".luaurc"), P.join(folder, ".config.luau")
		local addIt = `add "{cfg.name}": "{target}" to its aliases (the kit's build of the module), or run the bench without it`
		-- does the configuration at `path` already name the module? (read as the kit reads it, without running it)
		local function names(path: string, read): boolean
			local declared = read(path)
			for _, alias in declared do
				if string.lower(alias) == string.lower(cfg.name) then
					return true
				end
			end
			return false
		end
		if P.exists(luaurc) then
			if not names(luaurc, K.luaurc_aliases) then
				local ok, existing = pcall(json.loads, K.read_text(luaurc))
				if not ok or type(existing) ~= "table" or (existing.aliases ~= nil and type(existing.aliases) ~= "table") then
					K.log(
						`kit: the bench folder's .luaurc does not name the module and is not plain JSON the kit can add its alias to without losing what it holds (comments, trailing commas), so it is left as it is; if no configuration nearer a script names the module, {addIt}`
					)
				else
					existing.aliases = existing.aliases or {}
					existing.aliases[cfg.name] = target
					K.write_text(luaurc, json.dumps(existing) .. "\n")
				end
			end
		elseif P.exists(configLuau) then
			if not names(configLuau, K.config_luau_aliases) then
				K.log(
					`kit: the bench folder's .config.luau does not name the module, and the kit cannot add an alias to it (a .luaurc beside it would hide it), so it is left as it is; if no configuration nearer a script names the module, {addIt}`
				)
			end
		else
			K.write_text(luaurc, json.dumps({ aliases = { [cfg.name] = target } }) .. "\n")
		end
		for beside in besides do
			K.mkdir_p(beside)
			K.copy_file(P.join(K.KIT, "harness.lua"), P.join(beside, "harness.lua"))
		end
		return folder
	end

	--- The command and environment of each side, given harness options (key=value words). Every side is told its
	--- runtime explicitly (`runtime=neoc|luajit|lute`): the harness never guesses it from what the runtime has loaded.
	function K.commands(cfg, envs, options)
		local allow = { cfg.name, "@neoc/time" }
		K.extend(allow, cfg.bench.allow or {})
		local allowText = table.concat(allow, ",")
		local sides = {}
		for _, side in K.side_order(cfg, envs) do
			local env = envs[side]
			if side == "neoc" then
				-- every argument after the script is the script's (the kit's neoc is built from the same commit as this file)
				local command = { K.NEOC, "run", "--no-prompt", "--allow", allowText, cfg.script, "runtime=neoc" }
				K.extend(command, options)
				sides[side] = { command, env }
			else
				local ref = cfg:reference(side)
				local command
				if ref.kind == "lute" then
					command = { K.lute_binary(cfg, ref), "run", K.lute_script(cfg, ref), "runtime=lute" }
				else
					command = { K.LUAJIT, cfg.script, "runtime=luajit" }
				end
				K.extend(command, options)
				sides[side] = { command, env }
			end
		end
		return sides
	end

	-- The start of the harness's completion record (harness.lua prints it, with the run's nonce, once it has run every
	-- operation). Nothing but the harness prints it, so a script's own output cannot pass for it.
	K.DONE = "neoc-kit-harness: done"

	--- One side's run of the bench script: what it printed before its completion record, or the refusal with what it
	--- printed to stderr (a Lua error in bench.lua, a missing reference library, the memory limit).
	---
	--- A side has finished when its stdout holds its completion record: the exact line `neoc-kit-harness: done <nonce>`,
	--- which `harness.run` prints once it has run every requested operation. The kit makes up the nonce for this run and
	--- hands it to the script as `nonce=<nonce>` after its other arguments, so ordinary output, even a line that says
	--- `done` or the record without the nonce, is not mistaken for it. What a side prints after the record, such as a
	--- cleanup message, is incidental and dropped. An exit status alone cannot say a side finished: Lute v1.0.0 exits 0
	--- after an uncaught error that follows a wait, which would read as an operation the side does not provide. For the
	--- same reason a Lute side (`runtime=lute`) must also have written nothing to stderr, where that error's trace goes;
	--- a neoc or LuaJIT side may warn there and still have finished.
	function K.run_side(side: string, command, kwargs)
		local nonce = K.token_hex(8)
		local full = table.clone(command)
		table.insert(full, `nonce={nonce}`)
		local options = table.clone(kwargs or {})
		options.capture_output = true
		local done = K.subprocess_run(full, options)
		if done.returncode ~= 0 then
			K.system_exit(
				`neoc-kit: the {side} side of the bench script exited with {done.returncode}:\n{K.strip(if done.stderr ~= "" then done.stderr else done.stdout)}`
			)
		end
		local lines = K.splitlines(done.stdout)
		local record = `{K.DONE} {nonce}`
		local lute = table.find(command, "runtime=lute") ~= nil
		local index = table.find(lines, record)
		if index == nil or (lute and K.strip(done.stderr) ~= "") then
			K.system_exit(
				`neoc-kit: the {side} side of the bench script exited with 0 but did not finish (the harness prints a line, \`{K.DONE} <nonce>\`, when it has run every operation: a script that raises after a wait exits 0 on Lute v1.0.0):\n{K.strip(if done.stderr ~= "" then done.stderr else done.stdout)}`
			)
		end
		local out = {}
		for i = 1, index - 1 do
			table.insert(out, lines[i] .. "\n")
		end
		return table.concat(out)
	end

	--- The harness's lines: time, check, unsupported and error, per operation. `output` is what `run_side` returns,
	--- the lines before the completion record; any other line (a script's own output) is ignored. `time`, `check` and
	--- `error` keep the order the lines came in; `unsupported` is a set.
	function K.parse(output: string)
		local times, checks, errors = {}, {}, {}
		local unsupported = {}
		for _, line in K.splitlines(output) do
			local kind, rest = K.partition(line, " ")
			local name, value = K.partition(rest or "", " ")
			value = value or ""
			if kind == "time" then
				local number = tonumber(value)
				if number == nil then
					error({ kind = "ValueError", message = `could not convert string to float: {K.repr(value)}` })
				end
				table.insert(times, { name, number })
			elseif kind == "check" then
				table.insert(checks, { name, value })
			elseif kind == "unsupported" then
				unsupported[name] = true
			elseif kind == "error" then
				table.insert(errors, { name, value })
			end
		end
		return { time = json.object(times), check = json.object(checks), unsupported = unsupported, error = json.object(errors) }
	end

	function K.size(text: string): number
		local match = regex.compile([[(\d+)([kmg]?)]]):fullmatch(string.lower(text))
		if not match then
			error({ kind = "ArgumentTypeError", message = `not a size: {text}` })
		end
		local units = { [""] = 1, k = 1024, m = 1048576, g = 1073741824 }
		return tonumber(match[1]) * units[match[2] or ""]
	end

	--- A file's text, stripped, or nil.
	function K.read(path: string): string?
		local text = K.read_text(path)
		return if text == nil then nil else K.strip(text)
	end

	--- A command's output, stripped, or nil when it printed nothing or cannot be run.
	function K.version_of(command): string?
		local ok, done = pcall(K.subprocess_run, command, { capture_output = true })
		if not ok then
			return nil
		end
		local out = K.strip(done.stdout)
		return if out ~= "" then out else nil
	end

	local function orNull(value)
		if value == nil then
			return json.null
		end
		return value
	end

	function K.environment(limits, lute: string?)
		local lscpu = {}
		local listed = K.subprocess_run({ "lscpu" }, { capture_output = true })
		for _, line in K.splitlines(listed.stdout) do
			local key, value = K.partition(line, ":")
			if value ~= nil then
				lscpu[key] = value
			end
		end
		local vendor, model = K.strip(lscpu["Vendor ID"] or ""), K.strip(lscpu["Model name"] or "")
		local cpu = string.gsub(string.gsub(vendor .. " " .. model, "^[ %-]+", ""), "[ %-]+$", "")
		local machine = K.machine()
		local release = K.release()
		local neoc = K.strip(K.subprocess_run({ K.NEOC, "--version" }, { capture_output = true }).stdout)
		return json.object({
			{ "cpu", if cpu ~= "" then cpu else machine },
			{ "arch", machine },
			{ "kernel", release },
			{ "docker_desktop", string.find(release, "linuxkit", 1, true) ~= nil },
			{ "visible_cpus", #K.sched_getaffinity() },
			{ "cgroup_cpu_max", orNull(K.read("/sys/fs/cgroup/cpu.max")) },
			{ "cgroup_cpuset", orNull(K.read("/sys/fs/cgroup/cpuset.cpus.effective")) },
			{ "cgroup_memory_max", orNull(K.read("/sys/fs/cgroup/memory.max")) },
			{ "neoc", neoc },
			{ "luajit", orNull(K.version_of({ K.LUAJIT, "-v" })) },
			{ "lute", orNull(lute) },
			{ "pinned_cpu", orNull(limits.pinned_cpu) },
			{ "data_limit", orNull(limits.data_limit) },
		})
	end
end
