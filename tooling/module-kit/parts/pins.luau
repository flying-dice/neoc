--!nonstrict
-- The module's Cargo.lock against this kit: one NeoC version, one mlua, one mlua-ir, one cucumber, the kit's gungraun.

return function(K)
	local P = K.path
	local regex = K.regex
	local toml = K.toml

	--- The Cargo.lock that builds the module: its workspace's.
	function K.lockfile(project: string): string
		local located = K.subprocess_run(
			{ "cargo", "locate-project", "--workspace", "--message-format", "plain", "--manifest-path", P.join(project, "Cargo.toml") },
			{ capture_output = true }
		)
		local root = if located.returncode == 0 then P.dirname(K.strip(located.stdout)) else project
		local lock = P.join(root, "Cargo.lock")
		if not P.is_file(lock) then
			K.system_exit(`{lock} not found: the kit builds with --locked; run \`cargo generate-lockfile\` and commit it`)
		end
		return lock
	end

	local function describeSources(packages, fallback: string)
		local sources = {}
		for _, package in packages do
			table.insert(sources, package.source or fallback)
		end
		return table.concat(sources, ", ")
	end

	local LOCK_SOURCE = regex.compile([[git\+[^?#]+(?:\?(tag|rev|branch)=([^#]+))?#([0-9a-f]+)$]])

	local function lstripV(text: string): string
		return (string.gsub(text, "^v+", ""))
	end

	--- One NeoC crate (neoc-module, neoc-module-spec) in the lock against this kit's NeoC version.
	function K.check_neoc_pin(k, lock: string, locked, name: string, problems, notes, required: boolean)
		local packages = locked[name]
		if not packages or #packages == 0 then
			if required then
				table.insert(
					problems,
					`{lock} has no {name}. A neoc module depends on it for \`neoc_module::module!()\` (or \`abi!()\`): add {k:advice(name)} to [dependencies].`
				)
			end
			return
		end
		if #packages > 1 then
			table.insert(
				problems,
				`{name} is locked {#packages} times ({describeSources(packages, "a path")}): pin it once, at one NeoC version: {k:advice(name)}, then \`cargo update -p {name}\`.`
			)
			return
		end
		if packages[1].source == nil then
			table.insert(notes, `{name} comes from a path, so its NeoC version is not checked (the library's ABI is).`)
			return
		end
		local source = packages[1].source
		local match = LOCK_SOURCE:match(source)
		local kind, ref, commit = nil, nil, ""
		if match then
			kind, ref, commit = match[1], match[2], match[3]
		end
		local pinned = if kind then `{kind} {ref}` else source
		if k.release and (commit ~= k.commit or (kind == "tag" and ref ~= k:tag())) then
			local other = if kind == "tag" then ` or run {K.IMAGE}:{lstripV(ref)} if you meant {ref}.` else ""
			table.insert(
				problems,
				`{name} is pinned to NeoC {pinned} (commit {string.sub(commit, 1, 12)}), but this kit is NeoC {k.version} (commit {string.sub(k.commit, 1, 12)}). Pin one NeoC version everywhere: {k:advice(name)} in Cargo.toml, then \`cargo update -p {name}\`{if other ~= "" then ";" .. other else "."}`
			)
		elseif not k.release and kind == "tag" then
			table.insert(
				problems,
				`{name} is pinned to the NeoC release {ref}, but this kit is {k.version}, not a release. Use the kit of that release, {K.IMAGE}:{lstripV(ref)} (and the NeoC workflows @{ref} with \`neoc: {lstripV(ref)}\`), or pin {k:advice(name)} to follow {k.version}.`
			)
		elseif not k.release and k.commit ~= "" and commit ~= k.commit then
			table.insert(
				notes,
				`{name} is locked at NeoC commit {string.sub(commit, 1, 12)}; this {k.version} kit is {string.sub(k.commit, 1, 12)}. The library's ABI check decides; to follow {k.version}, pin {k:advice(name)} and run \`cargo update -p {name}\`.`
			)
		end
	end

	-- What neoc-module re-exports: a module that depends on these itself pins them twice.
	K.REEXPORTED = { ["mlua"] = "neoc_module::mlua", ["mlua-ir"] = "neoc_module::mlua_ir", ["mlua-ir-gen"] = "neoc_module::testing" }

	local DEPENDENCY_KEYS = { "dependencies", "dev-dependencies", "build-dependencies" }

	--- The names a module's Cargo.toml depends on, in any dependency table (renames read through `package`).
	function K.direct_dependencies(project: string)
		local text = K.read_text(P.join(project, "Cargo.toml"))
		if text == nil then
			return {}
		end
		local ok, manifest = pcall(toml.loads, text)
		if not ok then
			return {}
		end
		local tables = {}
		for _, key in DEPENDENCY_KEYS do
			table.insert(tables, manifest[key] or {})
		end
		for _, target in manifest.target or {} do
			for _, key in DEPENDENCY_KEYS do
				table.insert(tables, target[key] or {})
			end
		end
		local names = {}
		for _, dependencies in tables do
			for key, spec in dependencies do
				names[if type(spec) == "table" then (spec.package or key) else key] = true
			end
		end
		return names
	end

	--- The module's Cargo.lock against this kit: one NeoC version for the kit, neoc-module, neoc-module-spec and mlua;
	--- one mlua-ir (the one neoc-module brings) and one cucumber (the one neoc-module-spec uses); the kit's
	--- gungraun-runner for gungraun (required for `units`, checked whenever locked). Raises with the fix on a mismatch;
	--- notes what it cannot decide.
	function K.check_pins(cfg, units: boolean?)
		local k = K.kit()
		local lock = K.lockfile(cfg.project)
		local locked = {}
		local text = K.read_text(lock)
		if text == nil then
			error({ kind = "OSError", message = `cannot read {lock}` })
		end
		for _, package in toml.loads(text).package or {} do
			locked[package.name] = locked[package.name] or {}
			table.insert(locked[package.name], package)
		end
		local problems, notes = {}, {}
		K.check_neoc_pin(k, lock, locked, "neoc-module", problems, notes, true)
		K.check_neoc_pin(k, lock, locked, "neoc-module-spec", problems, notes, false)
		local mlua = k.parts["mlua"]
		local versions = {}
		for _, package in locked["mlua"] or {} do
			table.insert(versions, package.version)
		end
		if mlua and #versions > 0 and not table.find(versions, mlua) then
			table.insert(
				problems,
				`mlua is locked at {table.concat(versions, ", ")}, but this kit's neoc loads modules built with mlua {mlua} (\`neoc module abi\`: {k.abi}). mlua comes with neoc-module: pin neoc-module to this kit's NeoC ({k:advice()}), drop any mlua of your own, then \`cargo update -p neoc-module\`.`
			)
		end
		local irs = locked["mlua-ir"] or {}
		if #irs > 1 then
			local sources = {}
			for _, package in irs do
				local source = package.source or "a path"
				table.insert(sources, string.sub(string.match(source, "([^#]*)$"), 1, 12))
			end
			table.insert(
				problems,
				`mlua-ir is locked {#irs} times ({table.concat(sources, ", ")}), but a module builds with the one neoc-module brings, NeoC's own: remove mlua-ir and mlua-ir-gen from Cargo.toml, use \`neoc_module::mlua_ir\` (its macros find themselves through neoc-module), then \`cargo update -p neoc-module\`.`
			)
		end
		local cucumbers = {}
		for _, package in locked["cucumber"] or {} do
			table.insert(cucumbers, package.version)
		end
		if locked["neoc-module-spec"] and #cucumbers > 1 then
			local wanted = nil
			for _, dependency in locked["neoc-module-spec"][1].dependencies or {} do
				if K.startswith(dependency, "cucumber ") then
					wanted = K.words(dependency)[2]
					break
				end
			end
			wanted = wanted or cucumbers[1] or "?"
			local short = string.match(wanted, "^(.*)%.[^.]*$") or wanted
			table.insert(
				problems,
				`cucumber is locked at {table.concat(cucumbers, ", ")}, but the spec's World is neoc-module-spec's, built with cucumber {wanted}: set cucumber = "{short}" in [dev-dependencies] and run \`cargo update -p cucumber\`.`
			)
		end
		local direct = {}
		if locked["neoc-module"] then
			for name in K.direct_dependencies(cfg.project) do
				if K.REEXPORTED[name] then
					table.insert(direct, name)
				end
			end
			table.sort(direct)
		end
		if #direct > 0 then
			local listed = {}
			for _, name in direct do
				table.insert(listed, `{name}: {K.REEXPORTED[name]}`)
			end
			table.insert(
				notes,
				`neoc-module re-exports what Cargo.toml also depends on directly ({table.concat(listed, ", ")}): drop the direct dependencies, so one neoc-module pin keeps them at NeoC's versions.`
			)
		end
		versions = {}
		for _, package in locked["gungraun"] or {} do
			table.insert(versions, package.version)
		end
		if units or #versions > 0 then
			if #versions == 0 then
				table.insert(
					problems,
					`{lock} has no gungraun: the unit benches need gungraun = "={k.gungraun}" in [dev-dependencies], the version of this kit's gungraun-runner.`
				)
			elseif k.gungraun ~= "" and not table.find(versions, k.gungraun) then
				table.insert(
					problems,
					`gungraun is locked at {table.concat(versions, ", ")}, but this kit's gungraun-runner is {k.gungraun}; they must be the same version. Set gungraun = "={k.gungraun}" in [dev-dependencies] and run \`cargo update -p gungraun\`.`
				)
			end
		end
		for _, note in notes do
			K.log(`kit: note: {note}`)
		end
		if #problems > 0 then
			K.drift(`neoc-module-kit: the module does not match this kit ({k:describe()}):\n  - {table.concat(problems, "\n  - ")}`)
		end
	end
end
