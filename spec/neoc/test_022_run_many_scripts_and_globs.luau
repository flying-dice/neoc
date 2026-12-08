--!nocheck
-- Story 022: Run a script by naming it (several scripts and globs in one `run` are retired by decision 037).

local STORY = { "neoc", "022" }

local ARGS = 'print("ran", table.concat(_NEOC_ARGS or {}, "|"))'

return function(spec)
	-- `neoc main.luau a b`, whose first argument is neither a subcommand nor a flag and names a script (an existing file, or a
	-- name ending in `.luau` or `.lua`), runs the file as `neoc run main.luau a b` does, as Lute's command line takes
	-- `lute main.luau a b`: every argument after the file is the script's own, flags and further paths included. A
	-- subcommand or a flag named first keeps its meaning, and any other first word (`neoc bogus`, a removed command such as
	-- `build`) stays an unknown subcommand with status 2, as story 024 requires.
	spec.test("a script named first runs as neoc run does", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", ARGS)
		local bare = sandbox:neoc({ "main.luau", "a", "--allow", "other.luau" })
		local run = sandbox:run({ "main.luau", "a", "--allow", "other.luau" })
		spec.ok(bare.code == 0 and run.code == 0, tostring(bare) .. "\n" .. tostring(run))
		spec.ok(
			bare.stdout == "ran\ta|--allow|other.luau\n" and run.stdout == "ran\ta|--allow|other.luau\n",
			tostring(bare) .. "\n" .. tostring(run)
		)
		local unknown = sandbox:neoc({ "bogus" })
		spec.eq(unknown.code, 2, unknown)
	end)

	-- `neoc run` takes one script (a file, a folder or an archive): a second path after it is the script's argument, and a
	-- pattern (`tests/*.luau`) is a path like any other, not expanded by neoc.
	spec.test("a second path after the script is the scripts argument", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("a.luau", ARGS)
		sandbox:write("b.luau", 'print("b ran")')
		local res = sandbox:run({ "a.luau", "b.luau", "t/*.luau" })
		spec.ok(res.code == 0 and res.stdout == "ran\tb.luau|t/*.luau\n", res) -- b.luau did not run
		sandbox:write("t/x.luau", 'print("x ran")')
		local pattern = sandbox:run({ "t/*.luau" }) -- no shell: the pattern reaches neoc as typed, and names no file
		spec.ok(pattern.code ~= 0 and not spec.contains(pattern.stdout, "x ran"), pattern)
	end)
end
