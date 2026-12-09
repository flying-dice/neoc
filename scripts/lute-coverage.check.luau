-- Checks scripts/lute-coverage.luau on fixtures, with no Cargo and no Rust build (CI's lint job runs it):
--   - the marker-name rule: a unit-only line's named test is checked, by its full name, against the crate's unit tests
--     where the line is compiled (it has a `DA:` record, even one with no hits) and left out of the black box; it is
--     not checked where the line has no record, or where the marker's `except` list names this system; a valid name
--     passes;
--   - the out-dir rule: a folder that holds files the script did not make is refused, and nothing in it is touched;
--   - `summary` of one crate runs no Cargo: it reads the crate's folder and its unit tests from the gate run's files.
-- Each case copies the script into a fixture workspace of its own (a crate `crates/neoc-vm-lute-native/fixture`, where
-- the Lute-wide scope reaches it, with one marked line; the reports and lists a gate run would leave) and runs it
-- there in `summary` mode (the out-dir case in `both`), with `cargo` off PATH.
--
--   scripts/lute.sh run scripts/lute-coverage.check.luau [script]   (default: the lute-coverage.luau beside this file)
--
-- Exit status: 0 when every case gives what it should; 1 otherwise, after every case has run.

local fs = require("@std/fs")
local process = require("@lute/process")
local tooling = require("./tooling")

local function main(): number
	local here = tooling.realpath(string.match(process.args[1], "^(.*)/[^/]*$") or ".")
	local script = process.args[2] or `{here}/lute-coverage.luau`
	local uname = tooling.trim(tooling.run({ "uname", "-s" }).stdout)
	local os = "other"
	if uname == "Linux" then
		os = "linux"
	elseif uname == "Darwin" then
		os = "macos"
	elseif string.match(uname, "^MINGW") or string.match(uname, "^MSYS") or string.match(uname, "^CYGWIN") then
		os = "windows"
	end
	local tmp = tooling.mktemp("lute-coverage-check")
	local runtime = process.execPath()

	-- a PATH with the tools the script uses and no cargo (so a case that would run Cargo fails, offline or not)
	local tools = `{tmp}/bin`
	tooling.run({ "mkdir", "-p", tools })
	for _, tool in { "sh", "env", "find", "uname", "mkdir", "cat", "rm", "mv", "chmod", "ls", "realpath" } do
		local found = tooling.sh(`command -v {tool}`)
		local at = tooling.trim(found.stdout)
		if found.ok and at ~= "" then
			tooling.run({ "ln", "-sf", at, `{tools}/{tool}` })
		end
	end
	local failures = 0
	local root = ""
	local output = ""
	local status = 0
	local isRoot = tooling.trim(tooling.run({ "id", "-u" }).stdout) == "0"

	local function fail(text: string)
		print(text)
		failures += 1
	end

	local function indented(text: string): string
		local out = {}
		for _, line in tooling.lines(text) do
			table.insert(out, `        {line}`)
		end
		return table.concat(out, "\n")
	end

	-- A fixture workspace for one case, in `root`: the script, a crate whose line 3 carries `marker`, the out-dir a gate
	-- run leaves (its mark, the crate's folder, a list of unit tests holding `tests::the_real_test`) and a black-box report
	-- whose record for line 3 is `record` (`DA:3,<hits>`, or empty for none).
	local function fixture(name: string, marker: string, record: string)
		root = `{tmp}/{name}`
		tooling.run({ "mkdir", "-p", `{root}/scripts`, `{root}/crates/neoc-vm-lute-native/fixture/src`, `{root}/out/unit-tests` })
		tooling.run({ "cp", script, `{root}/scripts/lute-coverage.luau` })
		tooling.run({ "cp", `{here}/tooling.luau`, `{root}/scripts/tooling.luau` })
		tooling.writeFile(
			`{root}/crates/neoc-vm-lute-native/fixture/src/lib.rs`,
			`//! A fixture crate.\npub fn checked() -> bool \{\n    true {marker}\n}\n`
		)
		tooling.writeFile(
			`{root}/out/.lute-coverage`,
			"made by scripts/lute-coverage.sh, which replaces the files it writes here\nscope: fixture\n"
		)
		tooling.writeFile(`{root}/out/package.tsv`, "fixture\tcrates/neoc-vm-lute-native/fixture\n")
		tooling.writeFile(
			`{root}/out/unit-tests/crates_neoc-vm-lute-native_fixture.txt`,
			"tests::the_real_test\ntests::another_test\n"
		)
		local lcov = `SF:{root}/crates/neoc-vm-lute-native/fixture/src/lib.rs\nDA:2,1\n`
		if record ~= "" then
			lcov ..= `{record}\n`
		end
		lcov ..= "DA:4,1\nend_of_record\n"
		tooling.writeFile(`{root}/out/black.lcov`, lcov)
	end

	--- Runs the fixture's script with `path` as PATH; sets status and output (both streams).
	local function execute(path: string, ...: string)
		local argv = { runtime, "run", "scripts/lute-coverage.luau", ... }
		local run = tooling.run(argv, { cwd = root, env = { PATH = path } })
		status = run.exitcode
		output = run.stdout .. run.stderr
	end

	--- Runs the fixture's script in `summary` mode for the crate, with cargo off PATH.
	local function summarise()
		execute(tools, "out", "summary", "fixture")
	end

	-- expect <case> <status> <text the output holds>
	local function expect(name: string, wantStatus: number, text: string)
		if status ~= wantStatus or not tooling.contains(output, text) then
			fail(`FAIL  {name}: wanted status {wantStatus} and "{text}"; got status {status}:\n{indented(output)}`)
		else
			print(`ok    {name}`)
		end
	end

	local function hasLine(text: string, line: string): boolean
		for _, l in tooling.lines(text) do
			if l == line then
				return true
			end
		end
		return false
	end

	fixture("valid-name", "// coverage-unit-only: a fixture condition. Unit test: `tests::the_real_test`", "DA:3,0")
	summarise()
	expect("a valid name passes", 0, "unit test: tests::the_real_test")
	if hasLine(output, "      unit test: tests::the_real_test") then
		print("ok    a valid name is checked, with no note")
	else
		fail(`FAIL  a valid name was not checked plainly:\n{indented(output)}`)
	end

	fixture("stale-name-no-hits", "// coverage-unit-only: a fixture condition. Unit test: `tests::a_renamed_test`", "DA:3,0")
	summarise()
	expect(
		"a stale name fails where the line has a record with no hits",
		1,
		`unit test: tests::a_renamed_test (not a unit test of crates/neoc-vm-lute-native/fixture on {os}`
	)

	fixture("stale-name-no-record", "// coverage-unit-only: a fixture condition. Unit test: `tests::a_renamed_test`", "")
	summarise()
	expect(
		"a name is not checked where the line has no record",
		0,
		`unit test: tests::a_renamed_test (not checked here: {os} does not compile the line)`
	)

	fixture(
		"stale-name-except-here",
		`// coverage-unit-only except {os}: a fixture condition. Unit test: \`tests::a_renamed_test\``,
		"DA:3,1"
	)
	summarise()
	expect(
		"a name is not checked where the marker's except list names this system",
		0,
		`unit test: tests::a_renamed_test (not checked here: the black box reaches the line on {os})`
	)

	fixture("no-name", "// coverage-unit-only: a fixture condition with no test", "DA:3,0")
	summarise()
	expect("a unit-only line that names no test fails", 1, "unit test: none named")

	fixture("no-saved-folder", "// coverage-unit-only: a fixture condition. Unit test: `tests::the_real_test`", "DA:3,0")
	tooling.run({ "rm", `{root}/out/package.tsv` })
	summarise()
	expect("summary without the gate run's saved folder fails, and runs no Cargo", 1, "no saved folder for fixture")

	-- the out-dir rule: a folder holding a file the script did not make is refused, and the file survives (any mode: the
	-- refusal comes before anything is read or written; `both` is the mode that once deleted `<out>/tests`)
	fixture("foreign-out-dir", "// coverage-unit-only: a fixture condition. Unit test: `tests::the_real_test`", "DA:3,0")
	tooling.run({ "mkdir", "-p", `{root}/caller/tests` })
	tooling.writeFile(`{root}/caller/tests/keep.txt`, "keep\n")
	execute(tools, "caller", "both")
	expect("a folder the script did not make is refused", 2, "refusing to write into caller")
	if tooling.trim(tooling.read(`{root}/caller/tests/keep.txt`) or "") == "keep" and not fs.exists(`{root}/caller/.lute-coverage`) then
		print("ok    the refused folder is left as it was")
	else
		fail("FAIL  the refused folder was changed: caller/tests/keep.txt is gone or caller was marked")
	end

	-- a folder that cannot be listed cannot be shown to be empty, so it is refused too (root reads it anyway: skipped)
	if not isRoot then
		fixture("unlisted-out-dir", "", "DA:3,1")
		tooling.run({ "mkdir", "-p", `{root}/hidden` })
		tooling.writeFile(`{root}/hidden/package.tsv`, "keep\n")
		tooling.run({ "chmod", "300", `{root}/hidden` })
		execute(tools, "hidden", "both")
		tooling.run({ "chmod", "700", `{root}/hidden` })
		expect("a folder that cannot be listed is refused", 2, "refusing to write into hidden")
		if tooling.trim(tooling.read(`{root}/hidden/package.tsv`) or "") == "keep" and not fs.exists(`{root}/hidden/.lute-coverage`) then
			print("ok    the unlisted folder is left as it was")
		else
			fail("FAIL  the unlisted folder was changed")
		end
	end

	-- A gate run of one crate, with a stand-in cargo that only answers `pkgid` (every other command fails, so the gate
	-- itself fails: what is checked is what the run leaves in the out-dir for a later `summary`).
	local function gateOfFixture(name: string, outDir: string?, spec: string?)
		local fake = `{tmp}/fake-cargo-{name}`
		tooling.run({ "mkdir", "-p", fake })
		tooling.writeFile(
			`{fake}/cargo`,
			'#!/bin/sh\nif [ "$1" = pkgid ]; then case "$3" in fixture | fixture@0.1.0) echo "fixture 0.1.0"; exit 0 ;; esac; exit 101; fi\nif [ "$1" = metadata ]; then echo "{\\"workspace_members\\":[\\"fixture 0.1.0\\"],\\"packages\\":[{\\"name\\":\\"fixture\\",\\"id\\":\\"fixture 0.1.0\\",\\"manifest_path\\":\\"$PWD/crates/neoc-vm-lute-native/fixture/Cargo.toml\\"}]}"; exit 0; fi\nexit 1\n'
		)
		tooling.run({ "chmod", "+x", `{fake}/cargo` })
		execute(`{fake}:{tools}`, outDir or "out", "white", spec or "fixture")
	end

	-- one out-dir holds one scope's reports: a gate of another crate there is refused, and nothing in it is changed
	fixture("other-crate", "", "DA:3,1")
	tooling.writeFile(
		`{root}/out/.lute-coverage`,
		"made by scripts/lute-coverage.sh, which replaces the files it writes here\nscope: other\n"
	)
	tooling.writeFile(`{root}/out/package.tsv`, "other\tcrates/neoc-vm-lute-native/other\n")
	gateOfFixture("other-crate")
	expect("a gate of another crate in an out-dir made for one is refused", 2, "holds the reports of other, not fixture")
	if tooling.read(`{root}/out/package.tsv`) == "other\tcrates/neoc-vm-lute-native/other\n" then
		print("ok    the other crate's saved row is left as it was")
	else
		fail(`FAIL  package.tsv was changed by a refused gate:\n{indented(tooling.read(`{root}/out/package.tsv`) or "")}`)
	end
	summarise()
	expect("summary of a crate in an out-dir made for another is refused", 2, "holds the reports of other, not fixture")

	-- a mark with no scope line (an out-dir from before the rule, whose reports' scope cannot be shown) is refused
	fixture("legacy-mark", "", "DA:3,1")
	tooling.writeFile(`{root}/out/.lute-coverage`, "made by scripts/lute-coverage.sh, which replaces the files it writes here\n")
	gateOfFixture("legacy-mark")
	expect("an out-dir whose mark names no scope is refused", 2, "has no readable scope")

	-- a mark that cannot be read is not taken for a missing one (root reads it anyway: skipped)
	if not isRoot then
		fixture("unreadable-mark", "", "DA:3,1")
		tooling.run({ "chmod", "200", `{root}/out/.lute-coverage` })
		gateOfFixture("unreadable-mark")
		tooling.run({ "chmod", "600", `{root}/out/.lute-coverage` })
		expect("an out-dir whose mark cannot be read is refused", 2, "has no readable scope")
	end

	-- a gate whose crate folder cannot be saved for summary does not run (root writes anyway: skipped)
	if not isRoot then
		fixture("unwritable-index", "", "DA:3,1")
		tooling.run({ "chmod", "500", `{root}/out` })
		gateOfFixture("unwritable-index")
		tooling.run({ "chmod", "700", `{root}/out` })
		expect("a gate that cannot save its crate's folder stops", 2, "could not save fixture's folder")
	end

	-- a summary claims nothing: on a fresh folder it says no gate ran, and leaves no mark
	fixture("summary-claims-nothing", "", "DA:3,1")
	execute(tools, "fresh", "summary")
	expect("a summary of a fresh folder says no gate has written there", 1, "no gate run has written into fresh")
	if not fs.exists(`{root}/fresh/.lute-coverage`) then
		print("ok    the summary left no mark")
	else
		fail("FAIL  a summary claimed a fresh folder")
	end

	-- a valid gate claims a fresh folder, and a later run of its scope accepts the mark it wrote
	fixture("first-claim", "", "DA:3,1")
	gateOfFixture("first-claim-fake")
	gateOfFixture("first-claim-fake", "fresh")
	local claimed = tooling.read(`{root}/fresh/.lute-coverage`) or ""
	local saved = tooling.read(`{root}/fresh/package.tsv`) or ""
	if hasLine(claimed, "scope: fixture") and hasLine(saved, "fixture\tcrates/neoc-vm-lute-native/fixture") then
		print("ok    a valid gate claims a fresh folder for its scope and saves its folder")
	else
		fail(`FAIL  a valid gate did not claim a fresh folder:\n{indented(output)}`)
	end
	execute(tools, "fresh", "summary", "fixture")
	if
		not (
			tooling.contains(output, "holds the reports of")
			or tooling.contains(output, "no readable scope")
			or tooling.contains(output, "no gate run has written")
		)
	then
		print("ok    a later run of the same scope accepts the mark the gate wrote")
	else
		fail(`FAIL  the gate's own mark was refused:\n{indented(output)}`)
	end

	-- a spec Cargo accepts (`name@version`) is resolved by `cargo pkgid` to the exact ID of a member and is a scope of its own;
	-- a spec Cargo cannot resolve claims nothing
	fixture("versioned-spec", "", "DA:3,1")
	gateOfFixture("versioned-spec", "versioned", "fixture@0.1.0")
	if tooling.contains(output, "no package") then
		fail("FAIL  a name@version spec was not found: " .. output)
	else
		print("ok    a name@version spec finds the member (the gate then fails on the stand-in cargo, not on discovery)")
	end
	if tooling.contains(tooling.read(`{root}/versioned/.lute-coverage`) or "", "scope: fixture@0.1.0") then
		print("ok    the versioned spec claimed an out-dir of its own, scoped to the spec")
	else
		fail("FAIL  the versioned spec's out-dir is not scoped to the spec")
	end
	gateOfFixture("versioned-spec", "versioned", "fixture")
	expect("the bare name is another scope: it is refused in the out-dir made for the versioned spec", 2, "holds the reports of fixture@0.1.0, not fixture")
	gateOfFixture("versioned-spec", "other-version", "fixture@9.9.9")
	expect("a version that is no member's is refused", 2, "no package fixture@9.9.9 in this workspace")

	-- a registry dependency is not a workspace member: it claims nothing
	fixture("registry-package", "", "DA:3,1")
	tooling.run({ "mkdir", "-p", `{tmp}/fake-cargo-registry` })
	tooling.writeFile(
		`{tmp}/fake-cargo-registry/cargo`,
		'#!/bin/sh\nif [ "$1" = pkgid ]; then echo "registry serde 1.0.0"; exit 0; fi\nif [ "$1" = metadata ]; then echo "{\\"workspace_members\\":[],\\"packages\\":[{\\"name\\":\\"serde\\",\\"id\\":\\"registry serde 1.0.0\\",\\"manifest_path\\":\\"/home/u/.cargo/registry/serde/Cargo.toml\\"}]}"; exit 0; fi\nexit 1\n'
	)
	tooling.run({ "chmod", "+x", `{tmp}/fake-cargo-registry/cargo` })
	execute(`{tmp}/fake-cargo-registry:{tools}`, "fresh", "white", "serde")
	expect("a registry dependency's gate stops", 2, "no package serde in this workspace")
	if not fs.exists(`{root}/fresh/.lute-coverage`) then
		print("ok    the registry package left no mark")
	else
		fail("FAIL  a registry package claimed a folder")
	end

	-- a folder where package.tsv should be stops the gate (the index would be moved into it)
	fixture("index-is-a-folder", "", "DA:3,1")
	tooling.run({ "rm", `{root}/out/package.tsv` })
	tooling.run({ "mkdir", `{root}/out/package.tsv` })
	gateOfFixture("index-is-a-folder")
	expect("a gate whose package.tsv is a folder stops", 2, "could not save fixture's folder")

	-- a mistyped package claims nothing: cargo knows no such package, and no mark is made
	fixture("unknown-package", "", "DA:3,1")
	tooling.run({ "mkdir", "-p", `{tmp}/fake-cargo-none` })
	tooling.writeFile(`{tmp}/fake-cargo-none/cargo`, "#!/bin/sh\nexit 101\n")
	tooling.run({ "chmod", "+x", `{tmp}/fake-cargo-none/cargo` })
	execute(`{tmp}/fake-cargo-none:{tools}`, "fresh", "white", "no-such-crate")
	expect("a gate of a package cargo does not know stops", 2, "no package no-such-crate")
	if not fs.exists(`{root}/fresh/.lute-coverage`) then
		print("ok    the mistyped gate left no mark")
	else
		fail("FAIL  a mistyped package claimed a folder")
	end

	-- a crate whose markers no longer name a test keeps no list from an earlier run for `summary` to accept names from
	fixture("stale-list", "", "DA:3,1")
	gateOfFixture("stale-list")
	if not fs.exists(`{root}/out/unit-tests/crates_neoc-vm-lute-native_fixture.txt`) then
		print("ok    a gate run drops the old list of a scoped crate that names no test now")
	else
		fail("FAIL  a gate run left the old unit-test list of a crate with no unit-only marker")
	end

	tooling.rmrf(tmp)
	if failures > 0 then
		print(`{failures} case(s) failed`)
		return 1
	end
	print("every case passed")
	return 0
end

tooling.guard(main)
