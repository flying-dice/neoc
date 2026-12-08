--!nocheck
-- Story 026: Run scripts as plain Luau text.

local STORY = { "neoc", "026" }

return function(spec)
	-- A script starting with a shebang line (`#!/usr/bin/env neoc`), or saved with a byte-order mark, runs, and an error on
	-- its line 3 still says line 3.
	for _, c in { { "shebang", "#!/usr/bin/env neoc\n" }, { "byte-order-mark", "\u{FEFF}" } } do
		spec.test(`a shebang or bom script runs and keeps its line numbers [{c[1]}]`, { story = STORY, ac = 1 }, function(t)
			local sandbox = t.sandbox()
			local prefix = c[2]
			local body = 'print("ran")\nlocal x = 1\nerror("on line three")\n'
			if string.sub(prefix, 1, 2) == "#!" then
				body = 'print("ran")\nerror("on line three")\n' -- the shebang is line 1: the error is on line 3
			end
			sandbox:write("main.luau", prefix .. body)
			local res = sandbox:run({ "main.luau" })
			spec.ok(spec.trim(res.stdout) == "ran" and res.code == 1, res)
			spec.ok(spec.contains(res.stderr, "main.luau:3: on line three") and not spec.contains(res.stderr, "[string"), res)
		end)
	end

	-- Luau type annotations, string interpolation and `continue` are accepted; annotations are not checked at run time.
	spec.test("luau types interpolation and continue are accepted and types unchecked", { story = STORY, ac = 2 }, function(t)
		local sandbox = t.sandbox()
		local res = sandbox:script(
			"type Point = { x: number, y: number }\n"
				.. "local function norm(p: Point): number return p.x + p.y end\n"
				.. "local n: number = 3\n"
				.. "print(`n is {n}, sum is {norm({ x = 1, y = 2 })}`)\n"
				.. "for i = 1, 5 do if i % 2 == 0 then continue end print(i) end\n"
				.. "local wrong: string = 5 :: any\nprint(wrong)"
		)
		spec.eq(res.code, 0, res)
		spec.eq(spec.lines(res.stdout), { "n is 3, sum is 3", "1", "3", "5", "5" }, res)
	end)

	-- A file that holds compiled bytecode is refused (the message says it is binary) and never run.
	spec.test("a file with compiled bytecode is refused and never run", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("blob.luau", "\x06\x05\x01print_not_run\x00\x01\x02")
		local res = sandbox:run({ "blob.luau" })
		spec.ok(res.code == 1 and spec.contains(res.stderr, "binary"), res)
	end)

	-- A path ending in `.neoc` is refused before anything runs, with a plain message that `neoc run` runs Lua scripts only.
	spec.test("a neoc path is refused before anything runs", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("old.neoc", 'print("never")')
		local res = sandbox:run({ "old.neoc" })
		spec.ok(res.code == 1 and res.stdout == "", res)
		spec.has(res.stderr, "`neoc run` runs Lua (`.lua`) scripts only")
	end)

	-- The old subcommands and flags of the retired language (`build`, `check`, `fmt`, `lsp`, `--lua`, `--neoc` and others) are
	-- command-line usage errors.
	local retired = {
		{ "build" }, { "check", "x.luau" }, { "fmt" }, { "lsp" }, { "run", "--lua", "x.luau" }, { "run", "--neoc", "x.luau" },
	}
	for _, args in retired do
		spec.test(`the retired languages commands and flags are usage errors [{table.concat(args, " ")}]`, { story = STORY, ac = 5 }, function(t)
			local sandbox = t.sandbox()
			sandbox:write("x.luau", 'print("never")')
			local res = sandbox:neoc(args)
			spec.ok(res.code == 2 and not spec.contains(res.stdout, "never"), res)
		end)
	end
end
