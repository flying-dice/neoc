--!nocheck
-- Story 002: Decide at a permission prompt.
--
-- Lute cannot hold a conversation with a terminal, so what a test would answer is typed ahead (`typed`, in order: a line
-- each, `false` is end-of-input) and the prompt it was shown is `r.prompt`, the terminal text before the first prompt mark.

local proc = require("../harness/proc")
local runner = require("../harness/runner")
local target = require("../harness/target")

local STORY = { "neoc", "002" }
local flat, PROMPT_END = runner.flat, runner.PROMPT_END

local FS_SCRIPT = 'local fs = require("@neoc/fs")\nprint("RA" .. "N")' -- the frame shows source text, so the marker is built
local CATCH_SCRIPT = 'local ok, err = pcall(require, "@neoc/fs")\nprint("first", ok)\n'
	.. 'local ok2 = pcall(require, "@neoc/fs")\nprint("second", ok2)'

local function ask(sandbox: any, answer: any, args: { string }?, cwd: string?)
	local all = { "run", "main.luau" }
	for _, a in args or {} do
		table.insert(all, a)
	end
	return sandbox:tty(all, { typed = { answer }, cwd = cwd })
end

return function(spec)
	spec.test("the prompt names the module the call site and goes to stderr", { story = STORY, ac = 1 }, function(t)
		local sandbox = t.sandbox()
		if target.isDocker() then
			t:skip("docker target: `docker run -t` gives the container one terminal for stdin, stdout and stderr, so 'stdout to a file, stdin and stderr a terminal' cannot be set up; the local target runs it")
		end
		sandbox:write("main.luau", 'print("start")\nlocal fs = require("@neoc/fs")\nprint("loaded")')
		-- stdout goes to a file, stdin and stderr stay the terminal: the prompt must still appear, and only there.
		local r = sandbox:tty({ "-c", 'exec "$0" run main.luau > out.txt', sandbox.neoc_bin }, { exe = "/bin/sh", typed = { "o" } })
		spec.has(r.prompt, "neoc wants to load @neoc/fs", r)
		spec.has(r.prompt, "main.luau:2", r)
		spec.has(r.prompt, 'local fs = require("@neoc/fs")', r)
		spec.eq(r.status, 0, r)
		spec.eq(sandbox:read("out.txt"), "start\nloaded\n") -- the script's stdout is clean
	end)

	for _, c in { { "n", "n" }, { "no", "no" }, { "", "enter" }, { false, "end-of-input" } } do
		spec.test(`no enter and end of input refuse [{c[2]}]`, { story = STORY, ac = 2 }, function(t)
			local sandbox = t.sandbox()
			sandbox:write("main.luau", FS_SCRIPT)
			local r = ask(sandbox, c[1])
			spec.eq(r.status, 1, r)
			spec.ok(spec.contains(flat(r.text), "permission denied") and not spec.contains(r.text, "RAN"), r)
			spec.has(flat(r.text), "--allow @neoc/fs", r)
			spec.ok(not sandbox:exists("neoc.json"))
		end)
	end

	spec.test("allow once holds for the run from any call site and the next run asks again", { story = STORY, ac = 3 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("other.luau", 'return require("@neoc/fs")')
		sandbox:write("main.luau", 'local a = require("@neoc/fs")\nlocal b = require("other")\nprint("both", a == b)')
		local r = ask(sandbox, "o")
		-- asked once only (the prompt is `before`)
		spec.ok(r.status == 0 and spec.contains(r.text, "both") and spec.count(r.text, PROMPT_END) == 1, r)
		spec.ok(not sandbox:exists("neoc.json"))
		local again = ask(sandbox, "o")
		spec.has(again.prompt, "neoc wants to load @neoc/fs", again)
	end)

	spec.test("allow always is remembered in neoc.json", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", FS_SCRIPT)
		local r = ask(sandbox, "a")
		spec.ok(r.status == 0 and spec.contains(r.text, "RAN"), r)
		spec.eq(spec.json.deserialize(sandbox:read("neoc.json")), { allow = { "@neoc/fs" } })
		local res = sandbox:run({ "main.luau" }) -- no terminal, no flag: it only runs if the file allows it
		spec.ok(res.code == 0 and spec.contains(res.stdout, "RAN"), res)
	end)

	spec.test("allow always that cannot write warns and allows for this run only", { story = STORY, ac = 4 }, function(t)
		local sandbox = t.sandbox()
		if proc.sh("id -u").stdout == "0\n" then
			t:skip("root can write a read-only folder")
		end
		sandbox:write("main.luau", FS_SCRIPT)
		proc.chmod("555", sandbox.work)
		local r = ask(sandbox, "a")
		proc.chmod("755", sandbox.work)
		spec.ok(r.status == 0 and spec.contains(r.text, "RAN"), r)
		local f = flat(r.text)
		spec.ok(spec.contains(r.text, "warning") and spec.contains(f, "cannot write") and spec.contains(f, "allowed for this run only"), r)
		spec.ok(not sandbox:exists("neoc.json"))
	end)

	for _, c in {
		{ "N", false }, { "NO", false }, { "O", true }, { "ONCE", true }, { "Once", true }, { "A", true }, { "ALWAYS", true }, { "always", true },
	} do
		spec.test(`answers are case-insensitive and words work [{c[1]}]`, { story = STORY, ac = 5 }, function(t)
			local sandbox = t.sandbox()
			sandbox:write("main.luau", FS_SCRIPT)
			local r = ask(sandbox, c[1])
			spec.eq(r.status == 0, c[2], r)
		end)
	end

	spec.test("any other answer asks again", { story = STORY, ac = 5 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", FS_SCRIPT)
		local r = sandbox:tty({ "run", "main.luau" }, { typed = { "maybe", "what", "o" } })
		spec.ok(spec.count(r.text, PROMPT_END) >= 3, r) -- a second prompt, and a third
		spec.ok(r.status == 0 and spec.contains(r.text, "RAN"), r)
	end)

	spec.test("a module is asked about once and a refusal holds for the run", { story = STORY, ac = 6 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", CATCH_SCRIPT)
		local r = ask(sandbox, "n") -- a second prompt would stall here until the timeout
		spec.ok(spec.count(r.text, PROMPT_END) == 1, r)
		spec.ok(spec.contains(r.text, "first\tfalse") and spec.contains(r.text, "second\tfalse") and r.status == 0, r)
	end)

	spec.test("eval asks in the same way with call site eval 1", { story = STORY, ac = 7 }, function(t)
		local sandbox = t.sandbox()
		local r = sandbox:tty({ "run", "-e", 'local fs = require("@neoc/fs") print("loaded")' }, { typed = { "o" } })
		spec.ok(spec.contains(r.prompt, "<eval>:1") and spec.contains(r.prompt, "@neoc/fs"), r)
		spec.ok(r.status == 0 and spec.contains(r.text, "loaded"), r)
	end)

	spec.test("the prompt names the file an always answer will write", { story = STORY, ac = 8 }, function(t)
		local sandbox = t.sandbox()
		sandbox:write("main.luau", FS_SCRIPT)
		local r = ask(sandbox, "n")
		spec.has(flat(r.prompt), "(writes neoc.json)", r)
		-- a neoc.json found above the working directory is outside it: named in full
		sandbox:write("neoc.json", '{ "allow": [] }')
		sandbox:write("sub/main.luau", FS_SCRIPT)
		local sub = ask(sandbox, "n", nil, sandbox.work .. "/sub")
		local p = flat(sub.prompt)
		spec.ok(spec.contains(p, "(writes /") and spec.contains(p, "neoc.json)"), sub)
		spec.hasnt(p, "(writes neoc.json)", sub)
	end)

	spec.test("a script reading stdin still receives what was typed after the answer", { story = STORY, ac = 9 }, function(t)
		local sandbox = t.sandbox()
		-- neoc reads the answer a byte at a time and keeps nothing back.
		sandbox:write("main.luau", 'local fs = require("@neoc/fs")\nlocal s = fs.read("/dev/stdin")\nprint("GOT[" .. tostring(s) .. "]")')
		-- the answer and the script's own input arrive together, then end of input
		local r = sandbox:tty({ "run", "main.luau" }, { typed = { "o\nhello\nworld", false } })
		spec.eq(r.status, 0, r)
		spec.ok(spec.contains(r.text, "hello") and spec.contains(r.text, "world") and spec.contains(r.text, "GOT["), r)
	end)
end
