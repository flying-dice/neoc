-- Line coverage of the Lute compatibility code against fd-build's two gates (each 100% of lines):
--   white box: the unit tests beside the code (cargo test of the scoped crates);
--   black box: the built `neoc` through the real host, driven by the Lute scoreboard (scripts/lute-tests.luau) and the
--              cucumber features (cargo test -p neoc --test features, which takes the binary from $NEOC, and runs
--              neoc's own features/ and the features/ folder of each runtime crate).
-- Prints, for each, the per-file line coverage of the scoped source only and the lines that are missed. Not counted:
-- unit-test files (`*_tests.rs`), a file's inline test module (the `mod` that follows its top-level `#[cfg(test)]`),
-- and each marked line, by gate:
--   `// coverage-excluded: <reason>`  neither gate: what no test can reach (a platform's branch, an abort);
--   `// coverage-unit-only: <reason>` the black box only: what the built binary cannot be put in from outside (an OS
--                                      call that fails), which a unit test reaches through a seam and must assert;
--   `// coverage-unit-only except <os>[, <os>]: <reason>`  the same, but on the systems named (linux, macos, windows)
--                                      the black box reaches the line (a container's seccomp filter or user id) and it
--                                      counts there.
-- The reason names the system condition, and a unit-only reason names its unit test by its full name: "Unit test:
-- `<path::to::test>`" (the run fails unless `cargo test -p <package> --lib -- --list` lists exactly that name, on a
-- system that compiles the line and leaves it out of the black box; elsewhere the name is listed as not checked here).
-- The list is written by a gate run and kept under <out-dir>/unit-tests, so `summary` builds nothing.
-- A marker at the end of a line marks that line; on lines of its own (the reason may run on over further comment lines)
-- it marks the first code line after it. Each marked line is listed with its reason and test, and each crate's markers
-- are counted for each system (`excluded`; `unit-only`: out of the black box there; `black-box`: unit-only elsewhere,
-- counted there) in a table and in <out-dir>/markers.tsv, one line per crate and system, to sum across crates. After a
-- black-box run, each line whose `except` marker names this system must be hit in its black box, or the run fails (a
-- marker that names only other systems is listed as not checked: no CI lane produces black-box coverage yet, so it is
-- checked where a reviewer runs the gate, in a Linux container for `except linux`). Each gate writes its lcov and its
-- table under the out-dir.
--
--   scripts/lute.sh run scripts/lute-coverage.luau [out-dir] [white|black|both|summary] [package]
--
-- Default out-dir target/lute-coverage (relative to the repository root); with no second argument (or `both`) both
-- gates run (a cold build takes a long while). `summary` only prints the tables of the lcov files an earlier run left,
-- and runs no Cargo: the crate's folder and its unit tests come from what the gate run saved beside them.
-- The out-dir is the script's own: it must be new or empty, and the script marks it (`.lute-coverage`) and from then on
-- replaces only the files it writes there. A folder that holds anything else, and no mark, is refused (exit 2), so a
-- mistyped out-dir (`crates/neoc`) loses nothing.
-- With a package (`neoc-vm-lute-process`), one crate's gates, scoped to its src/: white box is its unit tests alone
-- (`cargo llvm-cov -p <package> --lib`); black box is the instrumented neoc driven by that crate's own features/ only
-- (no scoreboard, none of the other features), so each crate's stories are seen to reach each of its lines.
-- Exit status: 0 when every gate run (or, for `summary`, every table printed) covers every line and none of its tests or
-- scoreboard files failed; 1 otherwise, after the reports are written (a report that holds no line of the scope fails
-- too: it measured something else). Needs cargo-llvm-cov and llvm-tools (the pinned
-- Lute that runs the scoreboard is fetched by scripts/lute.sh):
--   cargo install cargo-llvm-cov --locked && rustup component add llvm-tools-preview
-- The instrumented build lives in llvm-cov-target under the target folder ($CARGO_TARGET_DIR, else target/; several
-- GB): delete it when done.

local fs = require("@std/fs")
local json = require("@std/json")
local process = require("@lute/process")
local tooling = require("./tooling")

type Marker = { crate: string, at: string, kind: string, on: string, reason: string, test: string }

--- An early exit from deep in the run, with the status the shell's `set -e` would have exited with.
local function die(code: number): never
	error({ exit = code })
end

--- Writes a report file; a write that fails ends the run (a lost report must not read as a passed gate).
local function saveReport(path: string, text: string)
	if not pcall(fs.writeStringToFile, path, text) then
		tooling.eprint(`lute-coverage.sh: could not write ${path}`)
		die(1)
	end
end

local function main(): number
	-- the repository root: the folder above this script, as `cd "$(dirname "$0")/.."` reached it
	-- (Windows hosts: the script path and the working folder carry backslashes and a drive, so every path here is
	-- held with forward slashes, as Cargo writes them in a package id, `path+file:///F:/repo/...`)
	local script = tooling.slashes(process.args[1])
	local dir = string.match(script, "^(.*)/[^/]*$") or "."
	local scriptDir = if tooling.isAbsolute(dir) then dir else `{tooling.slashes(process.cwd())}/{dir}`
	local root = tooling.normalize(`{scriptDir}/..`)

	local out = process.args[2]
	if out == nil or out == "" then
		out = "target/lute-coverage"
	end
	local only = process.args[3]
	if only == nil or only == "" then
		only = "both"
	end
	local package = process.args[4] or ""
	if only ~= "both" and only ~= "white" and only ~= "black" and only ~= "summary" then
		tooling.eprint(
			`usage: scripts/lute.sh run scripts/lute-coverage.luau [out-dir] [white|black|both|summary] [package]  (unknown mode '{only}')`
		)
		return 2
	end
	out = tooling.slashes(out)
	local outPath = if tooling.isAbsolute(out) then out else `{root}/{out}`

	-- This system, as a marker's `except` list names it.
	local uname = tooling.trim(tooling.run({ "uname", "-s" }).stdout)
	local os = "other"
	if uname == "Linux" then
		os = "linux"
	elseif uname == "Darwin" then
		os = "macos"
	elseif string.match(uname, "^MINGW") or string.match(uname, "^MSYS") or string.match(uname, "^CYGWIN") then
		os = "windows"
	end

	-- The out-dir is the script's own (see above), and holds one scope's reports: a crate's, or the Lute-wide run's
	-- ("lute"). Its reports have shared names (white.lcov, black.lcov), so the scope is written into the mark when a gate
	-- run claims the folder (after its package is known to exist: a mistyped name claims nothing), and a run of another
	-- scope there, `summary` included, is refused before anything is read or written. `summary` claims nothing. A folder
	-- must be new or empty to be claimed (one that cannot be listed is refused: its emptiness cannot be shown); a mark
	-- with no scope line, from before this rule, is refused (give a new folder). Runs that share an out-dir are not
	-- supported at the same time (they share its lists and reports): run one gate after another.
	local want = if package ~= "" then package else "lute"
	local mark = `{outPath}/.lute-coverage`
	local crate = ""
	if package ~= "" and only ~= "summary" then
		-- the crate's folder. Cargo resolves the spec the caller gave (`name`, `name@version`, a URL: anything `-p` takes) to one
		-- exact package ID (`cargo pkgid`); that ID is matched, exactly, among the workspace members of `cargo metadata` and the
		-- member's absolute manifest path must lie below the root, compared as paths (a drive, backslashes and a space in the
		-- checkout's name are fine; cargo's percent-encoded URI is never compared with a path). A registry dependency is no
		-- member and has no source to measure. Each spec spelling is a scope of its own: `neoc-vm-lute-system` and
		-- `neoc-vm-lute-system@0.3.0` name one crate but keep separate out-dirs, as their `-p` runs are separate commands.
		local resolved = tooling.run({ "cargo", "pkgid", "-p", package }, { cwd = root })
		local id = tooling.trim(resolved.stdout)
		if not resolved.ok or id == "" then
			tooling.eprint(`lute-coverage.sh: no package {package} in this workspace (cargo pkgid failed: {tooling.trim(resolved.stderr)})`)
			return 2
		end
		local listed = tooling.run({ "cargo", "metadata", "--no-deps", "--format-version", "1" }, { cwd = root })
		local parsed, metadata = pcall(json.deserialize, listed.stdout)
		if not listed.ok or not parsed or typeof(metadata) ~= "table" then
			tooling.eprint(`lute-coverage.sh: no package {package} in this workspace (cargo metadata failed: {tooling.trim(listed.stderr)})`)
			return 2
		end
		local found = tooling.workspaceCrate(metadata, root, id)
		if found == nil then
			tooling.eprint(`lute-coverage.sh: no package {package} in this workspace`)
			return 2
		end
		crate = found
	end
	if not fs.exists(mark) and not (pcall(fs.type, mark)) then
		if only == "summary" then
			tooling.eprint(`lute-coverage.sh: no gate run has written into {out} (it has no .lute-coverage mark): run a gate first`)
			return 1
		end
		if fs.exists(outPath) then
			local ok, entries = pcall(fs.listDirectory, outPath)
			if not ok or #entries > 0 then
				tooling.eprint(`lute-coverage.sh: refusing to write into {out}: it holds files this script did not make (it has no`)
				tooling.eprint(".lute-coverage mark); give a new or empty folder")
				return 2
			end
		end
		tooling.run({ "mkdir", "-p", outPath })
		local claimed = pcall(function()
			local handle = fs.open(mark, "x+")
			fs.write(handle, `made by scripts/lute-coverage.sh, which replaces the files it writes here\nscope: {want}\n`)
			fs.close(handle)
		end)
		if not claimed and not fs.exists(mark) then
			tooling.eprint(`lute-coverage.sh: could not write the mark {mark}`)
			return 2
		end
	end
	local had = ""
	local markText = if tooling.isFile(mark) then tooling.read(mark) else nil
	if markText ~= nil then
		local scopes = {}
		for _, line in tooling.lines(markText) do
			local value = string.match(line, "^scope: (.*)$")
			if value then
				table.insert(scopes, value)
			end
		end
		had = table.concat(scopes, "\n")
	end
	if markText == nil or had == "" then
		tooling.eprint(`lute-coverage.sh: {out} has no readable scope in its .lute-coverage mark (made before one out-dir held one`)
		tooling.eprint("scope?); give a new or empty folder")
		return 2
	end
	if had ~= want then
		tooling.eprint(`lute-coverage.sh: {out} holds the reports of {had}, not {want}: give each scope its own out-dir`)
		return 2
	end
	-- where the instrumented builds go: llvm-cov-target under the target folder, as cargo-llvm-cov puts them (a relative
	-- CARGO_TARGET_DIR is cargo's relative to here, the workspace root; made absolute, as the feature runner starts neoc
	-- from each scenario's own folder)
	local base = tooling.slashes(process.env.CARGO_TARGET_DIR or "")
	if base == "" then
		base = "target"
	end
	if not tooling.isAbsolute(base) then
		base = `{root}/{base}`
	end

	-- package.tsv: the crate's folder, as a gate run found it, for `summary` (which runs no Cargo)
	local scope: string
	local packages: { string }
	if package ~= "" and only == "summary" then
		local found = {}
		for _, line in tooling.lines(tooling.read(`{outPath}/package.tsv`) or "") do
			local name, folder = string.match(line, "^([^\t]*)\t([^\t]*)")
			if name == package then
				table.insert(found, folder)
			end
		end
		crate = table.concat(found, "\n")
		if crate == "" then
			tooling.eprint(`no saved folder for {package} in {out}/package.tsv: run a gate for it first`)
			return 1
		end
		scope = `{crate}/src/`
		packages = { package }
	elseif package ~= "" then
		local indexPath = `{outPath}/package.tsv`
		local saved = false
		if not tooling.isDir(indexPath) then
			local tmp = `{indexPath}.{math.random(100000, 999999)}`
			local wrote = pcall(fs.writeStringToFile, tmp, `{package}\t{crate}\n`)
			if wrote then
				saved = tooling.run({ "mv", "-f", tmp, indexPath }).ok
				if not saved then
					tooling.run({ "rm", "-f", tmp })
				end
			end
		end
		if not saved then
			tooling.eprint(`lute-coverage.sh: could not save {package}'s folder in {out}/package.tsv; no gate is run`)
			return 2
		end
		scope = `{crate}/src/`
		packages = { package }
	else
		-- The Lute work's own source: the require resolver and Lute host in core, the lute crate, every native crate.
		scope = "lute"
		packages = {
			"neoc-vm-core",
			"neoc-vm-lute",
			"neoc-vm-lute-crypto",
			"neoc-vm-lute-fs",
			"neoc-vm-lute-io",
			"neoc-vm-lute-luau",
			"neoc-vm-lute-net",
			"neoc-vm-lute-process",
			"neoc-vm-lute-system",
			"neoc-vm-lute-task",
			"neoc-vm-lute-time",
			"neoc-vm-lute-vm",
		}
	end
	local lutewide = package == ""

	--- Is a source path (`crates/...`) in the scope this run measures? A crate's `<folder>/src/` anywhere in the path,
	--- or for the Lute-wide run:
	---   crates/neoc-vm-core/src/(luau_require|lute)\.rs | crates/neoc-vm-lute/src/lib\.rs | crates/neoc-vm-lute-native/[a-z]+/src/
	local function inScope(file: string): boolean
		if not lutewide then
			return tooling.contains(file, scope)
		end
		return tooling.contains(file, "crates/neoc-vm-core/src/luau_require.rs")
			or tooling.contains(file, "crates/neoc-vm-core/src/lute.rs")
			or tooling.contains(file, "crates/neoc-vm-lute/src/lib.rs")
			or string.find(file, "crates/neoc%-vm%-lute%-native/%l+/src/") ~= nil
	end

	-- What a marker on a line makes of it on this system ($os): "" (no marker), "excluded" (neither gate), "unit-only" (out
	-- of the black box here) or "black-box-here" (an `except` marker that names this system: counted in both gates here);
	-- the `except` list is the second result; markerReason is the reason, after the marker.
	local COVERAGE = "// coverage-"
	--- Where each `// coverage-` that starts a valid marker begins (valid: `excluded:`, `unit-only:` or
	--- `unit-only except <systems>:`), and where its reason starts (after the colon and the spaces).
	local function markerSpans(line: string): { { start: number, reasonAt: number } }
		local spans = {}
		local from = 1
		while true do
			local at = string.find(line, COVERAGE, from, true)
			if at == nil then
				break
			end
			local rest = string.sub(line, at + #COVERAGE)
			local length = 0
			if tooling.startsWith(rest, "excluded:") then
				length = #"excluded:"
			elseif tooling.startsWith(rest, "unit-only:") then
				length = #"unit-only:"
			else
				local head = string.match(rest, "^unit%-only except [a-z, ]+:")
				if head then
					length = #head
				end
			end
			if length > 0 then
				local after = string.sub(rest, length + 1)
				local spaces = #string.match(after, "^ *") :: string
				table.insert(spans, { start = at, reasonAt = at + #COVERAGE + length + spaces })
			end
			from = at + 1
		end
		return spans
	end

	local function markerKind(line: string): (string, string)
		if #markerSpans(line) == 0 then
			return "", ""
		end
		-- the text after the last `// coverage-` (awk's greedy `^.*// coverage-`)
		local last = 0
		local from = 1
		while true do
			local at = string.find(line, COVERAGE, from, true)
			if at == nil then
				break
			end
			last = at
			from = at + 1
		end
		local text = string.sub(line, last + #COVERAGE)
		if tooling.startsWith(text, "excluded:") then
			return "excluded", ""
		end
		if tooling.startsWith(text, "unit-only:") then
			return "unit-only", ""
		end
		local on = text
		if tooling.startsWith(on, "unit-only except ") then
			on = string.sub(on, #"unit-only except " + 1)
		end
		on = string.match(on, "^([^:]*)") :: string
		on = string.gsub(on, " ", "")
		local listed = `,{on},`
		return if tooling.contains(listed, `,{os},`) then "black-box-here" else "unit-only", on
	end

	local function markerReason(line: string): string
		local spans = markerSpans(line)
		-- the greedy `^.*// coverage-<marker>: *` ends at the last marker
		return string.sub(line, spans[#spans].reasonAt)
	end

	--- Whether a line, after leading blanks, is a `//` comment.
	local function isComment(line: string): boolean
		return string.match(line, "^[ \t]*//") ~= nil
	end

	local function isBlank(line: string): boolean
		return string.match(line, "^[ \t]*$") ~= nil
	end

	--- The lines of the scoped files of an lcov file, as `file lines missed percent` rows (the gate, white or black, says
	--- which marked lines are not counted), then each file's missed lines.
	local function summarize(lcov: string, gate: string): { string }
		local lines: { [string]: number } = {}
		local missed: { [string]: number } = {}
		local miss: { [string]: string } = {}
		local keep = false
		local file = ""
		local cutoff = 1000000000
		local excluded: { [string]: boolean } = {}
		for _, record in tooling.lines(tooling.read(lcov) or "") do
			if tooling.startsWith(record, "SF:") then
				local path = string.sub(record, 4)
				file = tooling.crateRelative(path)
				keep = inScope(file) and not tooling.endsWith(file, "_tests.rs")
				cutoff = 1000000000
				excluded = {}
				if keep then
					-- the inline test module starts at the top-level `#[cfg(test)]` (and any attributes after it) right before
					-- a `mod {`; a `mod name;` there is a test file of its own, not counted (above)
					local n, at = 0, 0
					local pending = false
					for _, line in tooling.split(tooling.read(path) or "", "\n") do
						n += 1
						local kind = markerKind(line)
						if kind == "excluded" or (gate == "black" and kind == "unit-only") then
							if isComment(line) then
								pending = true
							else
								excluded[tostring(n)] = true
							end
						elseif pending and not isComment(line) and not isBlank(line) then
							excluded[tostring(n)] = true
							pending = false
						end
						if cutoff < 1000000000 then
							continue
						end
						if string.match(line, "^#%[cfg%(test%)%]") then
							if at == 0 then
								at = n
							end
							continue
						end
						if at > 0 and string.match(line, "^#%[") then
							continue
						end
						if
							at > 0
							and (
								string.match(line, "^mod [%a_][%w_]* *{")
								or string.match(line, "^pub mod [%a_][%w_]* *{")
								or string.match(line, "^pub%(%l+%) mod [%a_][%w_]* *{")
							)
						then
							cutoff = at
							continue
						end
						at = 0
					end
				end
			elseif keep and tooling.startsWith(record, "DA:") then
				local lineNo, hits = string.match(string.sub(record, 4), "^([^,]*),([^,]*)")
				local skip = (tonumber(lineNo) or 0) >= cutoff or excluded[lineNo :: string] == true
				if not skip then
					if tonumber(hits) == 0 then
						missed[file] = (missed[file] or 0) + 1
						miss[file] = (miss[file] or "") .. " " .. lineNo
					end
					lines[file] = (lines[file] or 0) + 1
				end
			end
		end
		local rows: { string } = {}
		for f, count in lines do
			local m = missed[f] or 0
			table.insert(rows, string.format("%-62s %5d %5d %7.2f%%", f, count, m, 100 * (count - m) / count))
		end
		table.sort(rows)
		local names = tooling.keys(lines)
		for _, f in names do
			if (missed[f] or 0) > 0 then
				table.insert(rows, `  missed {f}:{miss[f]}`)
			end
		end
		return rows
	end

	--- The source files of the scoped crates: `find crates -path '*/src/*.rs'`, in scope, sorted.
	local function scopedSources(includeTests: boolean): { string }
		-- the file system's own traversal, never `find`: on Windows `find` can be System32's, which is no `find`
		local everything = tooling.walk(`{root}/crates`)
		local files = {}
		for _, rel in everything do
			local file = `crates/{rel}`
			if
				string.find(file, "/src/", 1, true)
				and tooling.endsWith(file, ".rs")
				and (includeTests or not tooling.endsWith(file, "_tests.rs"))
				and inScope(file)
			then
				table.insert(files, file)
			end
		end
		-- a scope with no source file is an enumeration that failed (or a scope that moved), never a gate with nothing to check
		if #files == 0 then
			tooling.eprint(`lute-coverage.sh: no source file of the scope found under {root}/crates ({#everything} files listed)`)
			die(1)
		end
		table.sort(files)
		return files
	end

	-- Each marked line of the scoped source: its crate (the folder above `src/`), file:line, kind on this system, the
	-- systems whose black box reaches it (an `except` list), its reason, and the unit test the reason names ("Unit test:
	-- `<path>`"; the reason is given without it).
	local function markerRows(): { Marker }
		local rows: { Marker } = {}
		for _, file in scopedSources(false) do
			local pending = ""
			local pendingKind, pendingOn = "", ""
			local function row(n: number, kind: string, on: string, reasonIn: string)
				local reason = reasonIn
				local test = ""
				local from, to = string.find(reason, "[Uu]nit test: *`[^`]+`")
				if from then
					test = string.sub(reason, from, to)
					test = string.gsub(test, "^[Uu]nit test: *`", "")
					test = string.gsub(test, "`$", "")
					reason = string.sub(reason, 1, from - 1) .. string.sub(reason, to + 1)
				end
				reason = string.gsub(reason, "[ .]+$", "")
				local crateName = string.match(file, "^(.-)/src/") or file
				table.insert(rows, {
					crate = crateName,
					at = `{file}:{n}`,
					kind = kind,
					on = if on == "" then "-" else on,
					reason = reason,
					test = if test == "" then "-" else test,
				})
			end
			local n = 0
			for _, line in tooling.split(tooling.read(`{root}/{file}`) or "", "\n") do
				n += 1
				local kind, on = markerKind(line)
				if kind ~= "" then
					if isComment(line) then
						pending = markerReason(line)
						pendingKind, pendingOn = kind, on
					else
						row(n, kind, on, markerReason(line))
					end
					continue
				end
				if pending ~= "" and isComment(line) then
					local r = string.gsub(line, "^[ \t]*//[ ]*", "")
					pending = `{pending} {r}`
				elseif pending ~= "" and not isBlank(line) then
					row(n, pendingKind, pendingOn, pending)
					pending = ""
				end
			end
		end
		return rows
	end

	-- The file that holds a crate's unit tests, by their full names (`spawn::tests::name`), one per line: the inventory the
	-- markers' named tests are checked against.
	local function inventoryOf(crateName: string): string
		return `{outPath}/unit-tests/{string.gsub(crateName, "/", "_")}.txt`
	end

	-- A gate that fails (a test or a scoreboard file) or misses lines makes the run exit 1, once every report is written.
	local failed = false
	local gates: { string } = {}
	-- the markers, read once (the source does not change during the run), and the unit tests they may name
	local markers = markerRows()

	-- Lists each crate's unit tests, as the test harness names them (`cargo test -p <package> --lib -- --list`), into its
	-- inventoryOf file, for every crate whose markers name a test. Run before the gates, in the caller's own build (not
	-- the instrumented one, whose variables the black box exports), and kept beside the reports: `summary` reads them and
	-- builds nothing.
	local function listUnitTests()
		tooling.run({ "mkdir", "-p", `{outPath}/unit-tests` })
		-- every scoped crate's old list goes first, so a crate whose markers no longer name a test keeps no stale list
		-- for a later `summary` to accept names from
		local scoped: { [string]: boolean } = {}
		for _, file in scopedSources(true) do
			scoped[string.match(file, "^(.-)/src/") or file] = true
		end
		for _, crateName in tooling.keys(scoped) do
			tooling.run({ "rm", "-f", inventoryOf(crateName) })
		end
		local named: { [string]: boolean } = {}
		for _, m in markers do
			if m.kind ~= "excluded" then
				named[m.crate] = true
			end
		end
		for _, crateName in tooling.keys(named) do
			local pkg = ""
			local inPackage = false
			for _, line in tooling.lines(tooling.read(`{root}/{crateName}/Cargo.toml`) or "") do
				if string.match(line, "^%[package%]") then
					inPackage = true
				elseif string.match(line, "^%[") then
					inPackage = false
				elseif inPackage and string.match(line, "^name *=") then
					pkg = string.match(line, '^[^"]*"([^"]*)"') or ""
					break
				end
			end
			print(`==> unit tests of {pkg} (the tests markers may name)`)
			local listed = tooling.run({ "cargo", "test", "-q", "-p", pkg, "--lib", "--", "--list" }, { cwd = root })
			local names = {}
			for _, line in tooling.lines(listed.stdout) do
				local name = string.match(line, "^(.*): test$")
				if name then
					table.insert(names, name)
				end
			end
			local wrote = pcall(fs.writeStringToFile, inventoryOf(crateName), if #names > 0 then table.concat(names, "\n") .. "\n" else "")
			if not listed.ok or not wrote then
				print(`(the unit tests of {pkg} could not be listed)`)
				failed = true
			end
		end
	end

	-- The lines this system compiles: each file:line with a line record in this run's reports (the gates run, or the
	-- reports `summary` reads), one per line, in $out/compiled.txt.
	local compiled: { [string]: boolean } = {}
	local function compiledLines()
		compiled = {}
		for _, gate in gates do
			local text = tooling.read(`{outPath}/{gate}.lcov`)
			if text == nil or text == "" then
				continue
			end
			local file = ""
			for _, record in tooling.lines(text) do
				if tooling.startsWith(record, "SF:") then
					file = tooling.crateRelative(string.sub(record, 4))
				elseif tooling.startsWith(record, "DA:") then
					compiled[`{file}:{string.match(string.sub(record, 4), "^([^,]*)")}`] = true
				end
			end
		end
		local keys = tooling.keys(compiled)
		saveReport(`{outPath}/compiled.txt`, if #keys > 0 then table.concat(keys, "\n") .. "\n" else "")
	end

	-- Lists each marked line with its kind, reason and unit test, then counts each crate's markers, for each system, into
	-- $out/markers.tsv (crate, os, excluded, unit-only: out of the black box there, black-box: unit-only elsewhere and in the
	-- black box there), one line per crate and system, so that the counts of several crates' runs add up.
	-- A unit-only line must name its unit test, and the name is checked, by its full name, against the crate's unit tests
	-- on a system that needs the test: one that compiles the line (it has a line record in this run's reports) and leaves
	-- it out of the black box (no `except` for this system). There the test must reach the line, so it must be compiled
	-- there too, and a stale name fails. Elsewhere the name is listed as not checked here: the line is not compiled here (a
	-- `cfg` for another system, whose tests are not compiled here either), or the black box reaches it here.
	local function reportMarkers()
		compiledLines()
		print(`==> lines not counted on {os}, with their reasons (excluded: neither gate; unit-only: the black box;`)
		print(`    black-box-here: an \`except {os}\` marker, unit-only elsewhere and counted in both gates here)`)
		for _, m in markers do
			if m.crate == "" then
				continue
			end
			local label = m.kind
			if m.on ~= "-" then
				label = `{m.kind} (black box on {m.on})`
			end
			print(`  {label} {m.at}: {m.reason}`)
			if m.kind == "excluded" then
				continue
			end
			if m.test == "-" then
				print("      unit test: none named")
				failed = true
			elseif m.kind == "black-box-here" then
				print(`      unit test: {m.test} (not checked here: the black box reaches the line on {os})`)
			elseif not compiled[m.at] then
				print(`      unit test: {m.test} (not checked here: {os} does not compile the line)`)
			elseif not tooling.isFile(inventoryOf(m.crate)) then
				print(`      unit test: {m.test} (not checked: no list of {m.crate}'s unit tests in {out}/unit-tests; a gate run writes it)`)
				failed = true
			else
				local listed = false
				for _, name in tooling.lines(tooling.read(inventoryOf(m.crate)) or "") do
					if name == m.test then
						listed = true
					end
				end
				if listed then
					print(`      unit test: {m.test}`)
				else
					print(`      unit test: {m.test} (not a unit test of {m.crate} on {os}: cargo test --lib -- --list names no such test)`)
					failed = true
				end
			end
		end
		local SYSTEMS = { "linux", "macos", "windows" }
		local excludedCount: { [string]: number } = {}
		local unitCount: { [string]: number } = {}
		local blackCount: { [string]: number } = {}
		local crates: { [string]: boolean } = {}
		for _, m in markers do
			crates[m.crate] = true
			for _, s in SYSTEMS do
				local key = `{m.crate}\t{s}`
				if m.kind == "excluded" then
					excludedCount[key] = (excludedCount[key] or 0) + 1
				elseif tooling.contains(`,{m.on},`, `,{s},`) then
					blackCount[key] = (blackCount[key] or 0) + 1
				else
					unitCount[key] = (unitCount[key] or 0) + 1
				end
			end
		end
		local tsv = { "crate\tos\texcluded\tunit-only\tblack-box" }
		local body = {}
		if #markers > 0 then
			for c in crates do
				for _, s in SYSTEMS do
					local key = `{c}\t{s}`
					table.insert(body, string.format("%s\t%s\t%d\t%d\t%d", c, s, excludedCount[key] or 0, unitCount[key] or 0, blackCount[key] or 0))
				end
			end
			table.sort(body)
		end
		for _, line in body do
			table.insert(tsv, line)
		end
		saveReport(`{outPath}/markers.tsv`, table.concat(tsv, "\n") .. "\n")
		print(`==> markers by crate and system (also in {out}/markers.tsv; unit-only: out of the black box on that system;`)
		print("    black-box: an `except` marker that names it, in both gates there)")
		print(string.format("%-44s %-8s %9s %10s %10s", "crate", "os", "excluded", "unit-only", "black-box"))
		local totalExcluded: { [string]: number } = { linux = 0, macos = 0, windows = 0 }
		local totalUnit: { [string]: number } = { linux = 0, macos = 0, windows = 0 }
		local totalBlack: { [string]: number } = { linux = 0, macos = 0, windows = 0 }
		for _, line in body do
			local c, s, e, u, b = string.match(line, "^([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)$")
			print(string.format("%-44s %-8s %9d %10d %10d", c, s, tonumber(e), tonumber(u), tonumber(b)))
			totalExcluded[s :: string] += tonumber(e) :: number
			totalUnit[s :: string] += tonumber(u) :: number
			totalBlack[s :: string] += tonumber(b) :: number
		end
		for _, s in SYSTEMS do
			print(string.format("%-44s %-8s %9d %10d %10d", "total", s, totalExcluded[s], totalUnit[s], totalBlack[s]))
		end
	end

	-- The `except` check: each line whose marker names this system must be hit in this system's black box. The black-box
	-- gate counts those lines already; this names each one and fails on a marker that names a line the black box here does
	-- not reach, or one with no code on it (an empty or closing line, which no gate would count). A marker that names
	-- another system is listed as not checked here: only that system's black box can check it.
	local function checkExceptMarkers()
		local lcov = `{outPath}/black.lcov`
		local rows: { Marker } = {}
		local elsewhere = 0
		for _, m in markers do
			if m.kind == "black-box-here" then
				table.insert(rows, m)
			end
			if m.on ~= "-" and m.kind ~= "black-box-here" then
				elsewhere += 1
			end
		end
		print(`==> \`except {os}\` markers: each line must be hit in the {os} black box`)
		local text = tooling.read(lcov)
		if #rows == 0 then
			print(`  none name {os}`)
		elseif text == nil or text == "" then
			print(`  not checked: no black-box report at {out}/black.lcov (run the black gate)`)
		else
			local seen: { [string]: boolean } = {}
			local hits: { [string]: number } = {}
			local file = ""
			for _, record in tooling.lines(text) do
				if tooling.startsWith(record, "SF:") then
					file = tooling.crateRelative(string.sub(record, 4))
				elseif tooling.startsWith(record, "DA:") then
					local lineNo, count = string.match(string.sub(record, 4), "^([^,]*),([^,]*)")
					local key = `{file}:{lineNo}`
					seen[key] = true
					if (tonumber(count) or 0) > (hits[key] or 0) then
						hits[key] = tonumber(count) :: number
					end
				end
			end
			local bad = false
			for _, m in rows do
				if not seen[m.at] then
					print(`  NOT CHECKED {m.at}: no code on the marked line (move the marker onto the line it excuses)`)
					bad = true
				elseif (hits[m.at] or 0) == 0 then
					print(`  NOT HIT {m.at}: the {os} black box does not reach it (drop {os} from the marker, or add the scenario)`)
					bad = true
				else
					print(`  hit {m.at} ({hits[m.at]} times)`)
				end
			end
			if bad then
				failed = true
			end
		end
		if elsewhere > 0 then
			print(`  not checked here: {elsewhere} marked lines name only other systems; their black box checks them (no CI lane`)
			print("  produces black-box coverage yet: a reviewer runs the gate there, a Linux container for `except linux`)")
		end
	end

	--- Runs a command in the repository root; one that fails ends the run with its status (`set -e`).
	local function must(argv: { string }, env: { [string]: string }?, quiet: boolean?)
		local result = tooling.run(argv, { cwd = root, env = env, stdio = if quiet then "default" else "inherit" })
		if quiet and result.stderr ~= "" then
			tooling.eprint((string.gsub(result.stderr, "\n$", "")))
		end
		if result.exitcode ~= 0 then
			die(result.exitcode)
		end
	end

	if only ~= "summary" then
		-- each crate's list replaced file by file (a list that cannot be written again is left empty, and its names fail)
		listUnitTests()
	end

	if only == "both" or only == "white" then
		print("==> white box: unit tests of the scoped crates")
		table.insert(gates, "white")
		tooling.run({ "rm", "-f", `{outPath}/white.lcov` })
		must({ "cargo", "llvm-cov", "clean", "--workspace" })
		local args = { "cargo", "llvm-cov", "--no-report", "--no-fail-fast" }
		for _, p in packages do
			table.insert(args, "-p")
			table.insert(args, p)
		end
		-- one crate's gate is its unit tests alone; the Lute-wide gate keeps every test of the scoped crates
		if package ~= "" then
			table.insert(args, "--lib")
		end
		if tooling.run(args, { cwd = root, stdio = "inherit" }).exitcode ~= 0 then
			print("(some unit tests failed; coverage is still collected)")
			failed = true
		end
		must({ "cargo", "llvm-cov", "report", "--lcov", "--output-path", `{outPath}/white.lcov` }, nil, true)
	end

	if only == "both" or only == "black" then
		if package ~= "" then
			print(`==> black box: instrumented neoc, driven by {crate}/features`)
			if not tooling.isDir(`{root}/{crate}/features`) then
				tooling.eprint(`{crate} has no features/ folder`)
				return 1
			end
		else
			print("==> black box: instrumented neoc, the Lute scoreboard and the features")
		end
		table.insert(gates, "black")
		tooling.run({ "rm", "-f", `{outPath}/black.lcov` })
		-- the workspace's own objects too: a unit-test binary the white box left would count its lines here, unrun
		must({ "cargo", "llvm-cov", "clean", "--workspace" })
		local target = `{base}/llvm-cov-target`
		local env: { [string]: string } = { CARGO_LLVM_COV_TARGET_DIR = target, CARGO_LLVM_COV_BUILD_DIR = target }
		-- `eval "$(cargo llvm-cov show-env --sh)"`: the variables that instrument what is built next
		local shown = tooling.run({ "cargo", "llvm-cov", "show-env", "--sh" }, { cwd = root, env = env })
		for _, line in tooling.lines(shown.stdout) do
			local name, value = string.match(line, "^export ([%w_]+)=(.*)$")
			if name then
				-- undo the shell's quoting: '...' and "..." spans, `\x` escapes, `'\''` as a quote
				local plain = {}
				local i = 1
				local quote = ""
				while i <= #value do
					local c = string.sub(value, i, i)
					if quote == "" and (c == "'" or c == '"') then
						quote = c
					elseif quote ~= "" and c == quote then
						quote = ""
					elseif c == "\\" and quote ~= "'" then
						i += 1
						table.insert(plain, string.sub(value, i, i))
					else
						table.insert(plain, c)
					end
					i += 1
				end
				env[name] = table.concat(plain)
			end
		end
		env.CARGO_TARGET_DIR = target
		must({ "cargo", "build", "-p", "neoc" }, env)
		local neoc = `{target}/debug/neoc{if os == "windows" then ".exe" else ""}`
		local gateEnv = table.clone(env)
		gateEnv.NEOC = neoc
		if package ~= "" then
			-- the crate's features alone (an absolute --input replaces the folders the runner finds), and the suite alone
			-- (`--child-run-only`: not the runner's self-checks, which run scenarios of neoc's own)
			local ran = tooling.run(
				{ "cargo", "test", "-p", "neoc", "--test", "features", "--", "--child-run-only", "--input", `{root}/{crate}/features/*.feature` },
				{ cwd = root, env = gateEnv, stdio = "inherit" }
			)
			if ran.exitcode ~= 0 then
				print("(some features failed; coverage is still collected)")
				failed = true
			end
		else
			local board = tooling.run(
				{ "sh", "scripts/lute.sh", "run", "scripts/lute-tests.luau", "--neoc", neoc },
				{ cwd = root, env = env, stdio = "inherit" }
			)
			if board.exitcode ~= 0 then
				print("(scoreboard reported failures; coverage is still collected)")
				failed = true
			end
			local ran = tooling.run(
				{ "cargo", "test", "-p", "neoc", "--test", "features" },
				{ cwd = root, env = gateEnv, stdio = "inherit" }
			)
			if ran.exitcode ~= 0 then
				print("(some features failed; coverage is still collected)")
				failed = true
			end
		end
		-- every instrumented process wrote a profile; the report merges them (in a shell without the build's variables)
		env.CARGO_TARGET_DIR = base
		must({
			"env",
			"-u",
			"CARGO_LLVM_COV",
			"-u",
			"CARGO_LLVM_COV_SHOW_ENV",
			"-u",
			"CARGO_LLVM_COV_TARGET_DIR",
			"-u",
			"CARGO_LLVM_COV_BUILD_DIR",
			"-u",
			"RUSTC_WRAPPER",
			`CARGO_TARGET_DIR={base}`,
			"cargo",
			"llvm-cov",
			"report",
			"--lcov",
			"--output-path",
			`{outPath}/black.lcov`,
		}, env, true)
	end

	if only == "summary" then
		for _, gate in { "white", "black" } do
			if tooling.isFile(`{outPath}/{gate}.lcov`) then
				table.insert(gates, gate)
			end
		end
		if #gates == 0 then
			tooling.eprint(
				`no coverage report to summarise: neither {out}/white.lcov nor {out}/black.lcov exists (run a gate first)`
			)
			return 1
		end
	end
	local subject = if crate ~= "" then crate else "the Lute source"
	for _, gate in gates do
		if not tooling.isFile(`{outPath}/{gate}.lcov`) then
			print(`==> {gate} box: no report at {out}/{gate}.lcov`)
			failed = true
			continue
		end
		print(`==> {gate} box: line coverage of {subject}`)
		print("file  lines  missed  line%")
		local rows = summarize(`{outPath}/{gate}.lcov`, gate)
		for _, row in rows do
			print(row)
		end
		saveReport(`{outPath}/{gate}.txt`, if #rows > 0 then table.concat(rows, "\n") .. "\n" else "")
		if #rows == 0 then
			print(`(the {gate} box report holds no line of {subject}: it measured something else)`)
			failed = true
		else
			local missing = false
			for _, row in rows do
				if tooling.startsWith(row, "  missed ") then
					missing = true
				end
			end
			if missing then
				print(`(the {gate} box gate misses lines)`)
				failed = true
			end
		end
	end
	if #gates > 0 then
		reportMarkers()
	end
	if table.find(gates, "black") then
		checkExceptMarkers()
	end
	print(`reports kept in {out}; delete {base}/llvm-cov-target when done`)
	return if failed then 1 else 0
end

local ok, result = xpcall(main, function(err)
	if typeof(err) == "table" and err.exit ~= nil then
		return err
	end
	return debug.traceback(tostring(err))
end)
if not ok then
	if typeof(result) == "table" then
		process.exit(result.exit)
	end
	tooling.eprint(tostring(result))
	process.exit(1)
end
process.exit(result :: number)
