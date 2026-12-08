-- The slow suites: everything that is kept out of `scripts/check-neoc.luau` because it costs minutes, not seconds. Run it
-- (`scripts/lute.sh run scripts/check-slow.luau`) before a PR that changes what these suites guard, and when you want the full sweep; it is not
-- part of the pre-PR gate, a review or a fix round (iteration speed is a requirement).
--
-- One mechanism for every slow suite: a test that is too slow for the gate is `#[ignore = "slow: ..."]`, and this
-- script runs those tests and no other ignored one. It finds them by that reason: the function after each
-- `ignore = "slow:` under `crates/` (any spacing, plain or inside a `cfg_attr`, tracked by git or not), in the test
-- binary its file compiles into, and runs each by binary id and full test path. Add a new slow test with
-- `#[ignore = "slow: run with scripts/check-slow.luau"]` within three lines above its `fn`; nothing here changes.
--
-- It fails closed. It checks its selection against `cargo nextest list --run-ignored only`: every ignored test must be
-- one of the `slow:` tests found above or on NOT_SLOW below (a test ignored for another reason, with its reason), and
-- every `slow:` test must be one nextest ignores. Anything else (another spelling of the attribute, an attribute too
-- far from its `fn`, a new test ignored without a reason) stops the script with a message. `--list`
-- does only that check and prints the selection (a dry run: no slow suite runs).
--
-- What runs today: @neoc/template's 60 000-macro ring (a wall-clock bound in a debug build).
--
-- The first failure stops the run. Needs the pinned Rust toolchain and cargo-nextest; not
-- luau-lsp (no step builds an app or type-checks a script).

local process = require("@lute/process")
local tooling = require("./tooling")

-- Ignored for another reason than slow, as `cargo nextest list --message-format oneline` prints them.
local NOT_SLOW: { string } = {}

local PATTERN = 'ignore[[:space:]]*=[[:space:]]*"slow:'

local function lastSegment(path: string): string
	return string.match(path, "([^:]*)$") or path
end

local function main(): number
	local root = tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/..`)
	local mode = "run"
	local arg = process.args[2]
	if arg == nil or arg == "" then
		mode = "run"
	elseif arg == "--list" then
		mode = "list"
	else
		tooling.eprint("usage: scripts/lute.sh run scripts/check-slow.luau [--list]")
		return 2
	end

	local function fail(message: string): number
		tooling.eprint(`check-slow: {message}`)
		return 1
	end

	--- The nextest binary id of the test target a source file compiles into: `crates/<dir>/tests/<name>.rs` (a module
	--- crate's `<dir>` is `neoc-vm-lib/<module>`; or `tests/<name>/main.rs`) is `<package>::<name>`, a file under
	--- `src/bin/<name>` is `<package>::bin/<name>`, and any other file under `src/` is the library, `<package>`. Nil
	--- for any other place (a module shared by test targets).
	local function binaryId(file: string): string?
		local rel = string.sub(file, #"crates/" + 1)
		local dir: string
		local module = string.match(rel, "^neoc%-vm%-lib/([^/]*)/.*")
		if module then
			dir = `neoc-vm-lib/{module}`
			rel = string.sub(rel, #dir + 2)
		else
			dir = string.match(rel, "^([^/]*)") :: string
			rel = string.sub(rel, #dir + 2)
		end
		local manifest = tooling.read(`{root}/crates/{dir}/Cargo.toml`) or ""
		local package: string? = nil
		for _, line in tooling.lines(manifest) do
			package = string.match(line, '^name%s*=%s*"([^"]+)"')
			if package then
				break
			end
		end
		if package == nil then
			return nil
		end
		if tooling.startsWith(rel, "tests/") and tooling.endsWith(rel, "/main.rs") and #rel >= #"tests//main.rs" then
			local inner = string.sub(rel, #"tests/" + 1)
			return `{package}::{string.sub(inner, 1, #inner - #"/main.rs")}`
		elseif tooling.startsWith(rel, "tests/") and tooling.contains(string.sub(rel, #"tests/" + 1), "/") then
			return nil
		elseif tooling.startsWith(rel, "tests/") and tooling.endsWith(rel, ".rs") then
			local inner = string.sub(rel, #"tests/" + 1)
			return `{package}::{string.sub(inner, 1, #inner - #".rs")}`
		elseif tooling.startsWith(rel, "src/bin/") then
			local inner = string.match(string.sub(rel, #"src/bin/" + 1), "^([^/]*)") :: string
			if tooling.endsWith(inner, ".rs") then
				inner = string.sub(inner, 1, #inner - #".rs")
			end
			return `{package}::bin/{inner}`
		elseif tooling.startsWith(rel, "src/") then
			return package
		end
		return nil
	end

	--- The name a line declares, if it is a `fn` line: `[pub ][async ]fn <name>`.
	local function fnName(line: string): string?
		local rest = string.gsub(line, "^%s+", "")
		if tooling.startsWith(rest, "pub ") then
			rest = string.sub(rest, 5)
		end
		if tooling.startsWith(rest, "async ") then
			rest = string.sub(rest, 7)
		end
		return string.match(rest, "^fn ([%w_]+)")
	end

	-- The `slow:` tests as `<binary id> <fn>`: the `fn` within three lines after each `ignore = "slow:`, in the test
	-- binary of its file. The count check catches an attribute too far from its `fn` (no name), a window that reaches the next
	-- test (two names) and two slow tests of the same name in one binary (one entry).
	local found = tooling.run({ "grep", "-rEn", "--include=*.rs", PATTERN, "crates" }, { cwd = root })
	local matchesByFile: { [string]: { number } } = {}
	local attributes = 0
	for _, line in tooling.lines(found.stdout) do
		local file, n = string.match(line, "^(.-):(%d+):")
		if file then
			matchesByFile[file] = matchesByFile[file] or {}
			table.insert(matchesByFile[file], tonumber(n) :: number)
			attributes += 1
		end
	end
	local entries: { string } = {}
	for _, file in tooling.keys(matchesByFile) do
		local binary = binaryId(file)
		if binary == nil then
			return fail(`{file} has a slow: test, but this script cannot name its test binary (see binary_id)`)
		end
		local text = tooling.read(`{root}/{file}`) or ""
		local lines = tooling.split(text, "\n")
		-- grep -A3: the matching line and the three after it, each line once
		local window: { [number]: boolean } = {}
		for _, n in matchesByFile[file] do
			for k = n, n + 3 do
				window[k] = true
			end
		end
		for n = 1, #lines do
			if window[n] then
				local name = fnName(lines[n])
				if name then
					table.insert(entries, `{binary} {name}`)
				end
			end
		end
	end
	local unique: { [string]: boolean } = {}
	for _, e in entries do
		unique[e] = true
	end
	local slow = tooling.keys(unique)
	local count = #slow
	if count == 0 then
		return fail("found no slow: test under crates/")
	end
	if count ~= attributes then
		return fail(
			`found {attributes} slow: attributes but {count} test names; keep each attribute within three lines above its fn, and give each slow test in a binary its own name`
		)
	end

	-- Every ignored test is a slow: test or on NOT_SLOW, and every slow: test is ignored. An ignored test is a slow: one
	-- when its binary id and the last segment of its path are a slow: entry; it is then selected by binary id and full
	-- path, so an ignored test of the same name in another binary is not run as slow. Two ignored tests of one binary
	-- that end in the same slow: name stop the script instead of guessing which one it is.
	local listed = tooling.run(
		{ "cargo", "nextest", "list", "--workspace", "--run-ignored", "only", "--message-format", "oneline" },
		{ cwd = root }
	)
	if listed.stderr ~= "" then
		tooling.eprint((string.gsub(listed.stderr, "\n$", "")))
	end
	if not listed.ok then
		return fail("cargo nextest list failed")
	end
	local selected: { string } = {}
	local unexpected: { string } = {}
	local seen: { [string]: boolean } = {}
	for _, line in tooling.lines(listed.stdout) do
		if line == "" then
			continue
		end
		local binary = string.match(line, "^([^ ]*)") :: string
		local path = string.sub(line, #binary + 2)
		local key = `{binary} {lastSegment(path)}`
		if unique[key] then
			if seen[key] then
				return fail(`two ignored tests in {binary} end in {lastSegment(path)}; give the slow: one a name of its own`)
			end
			seen[key] = true
			table.insert(selected, line)
		elseif not table.find(NOT_SLOW, line) then
			table.insert(unexpected, line)
		end
	end
	if #unexpected > 0 then
		return fail(
			`ignored tests that are neither slow: (as this script reads the attribute) nor on NOT_SLOW: {table.concat(unexpected, " ")}. Spell the attribute #[ignore = "slow: ..."] within three lines above the fn, or add the test to NOT_SLOW with its reason`
		)
	end
	local missing: { string } = {}
	for _, key in slow do
		if not seen[key] then
			table.insert(missing, key)
		end
	end
	if #missing > 0 then
		return fail(`slow: tests that nextest does not list as ignored: {table.concat(missing, " ")}`)
	end

	local clauses = {}
	for _, line in selected do
		local first, second = string.match(line, "^(%S+)%s+(%S+)")
		table.insert(clauses, `binary_id(={first}) & test(={second})`)
	end
	local filter = ""
	for n, clause in clauses do
		filter ..= `{if n > 1 then " | " else ""}({clause})`
	end
	if mode == "list" then
		print(`slow tests ({count}):`)
		for _, line in selected do
			print(line)
		end
		print(`filter: {filter}`)
		return 0
	end

	print(`\n==> slow tests ({count}): cargo nextest run --workspace --run-ignored only -E '{filter}'`)
	local ran = tooling.run(
		{ "cargo", "nextest", "run", "--workspace", "--run-ignored", "only", "--no-fail-fast", "-E", filter },
		{ cwd = root, stdio = "inherit" }
	)
	if ran.exitcode ~= 0 then
		return ran.exitcode
	end

	print("\nslow suites passed")
	return 0
end

tooling.guard(main)
