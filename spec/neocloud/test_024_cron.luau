--!nocheck
-- Story 024: Run work on a schedule.

local helpers = require("./helpers")

local STORY = { "neocloud", "024" }

return function(spec)
	spec.test(
		"each cron expression calls on schedule with the schedule and the scheduled time",
		{ story = STORY, ac = 1 },
		function(t)
			-- Each cron expression calls `on_schedule` with the schedule and the scheduled time.
			local cron_run = t.cron_run()
			local row = cron_run.rows[1]
			spec.eq(row.expr, "* * * * *")
			spec.ok(row.at ~= nil and row.at ~= "nil" and row.at ~= "", row)
		end
	)

	spec.test("each occurrence runs once across the cluster", { story = STORY, ac = 2 }, function(t)
		-- Each occurrence runs once across the cluster (two nodes had the app loaded).
		local cron_run = t.cron_run()
		local seen, n, distinct = {}, 0, 0
		for _, r in cron_run.rows do
			n += 1
			if not seen[r.at] then
				seen[r.at] = true
				distinct += 1
			end
		end
		spec.ok(n == distinct, cron_run.rows)
	end)

	spec.test("an occurrence survives the loss of the node that claimed it", {
		story = STORY,
		ac = 2,
		skip = "not-met part of the vault: an occurrence a node claimed and then died running is not run again, and a "
			.. "minute with every node down is skipped; both need a node to die inside a minute boundary, which is not deterministic black box",
	}, function(t)
		-- ...including when a node is lost.
	end)

	spec.test("a failed run is logged", { story = STORY, ac = 3 }, function(t)
		-- A failed run is logged (`cron <expression> failed: ...` as a warning).
		local node, cron_run = t.node(), t.cron_run()
		spec.ok(node:wait_log(cron_run.app, "cron %* %* %* %* %* failed", 15, { level = "warn" }), node:log_text(cron_run.app))
	end)

	for _, schedule in
		{ "* * * *", "* * * * * *", "61 * * * *", "* 24 * * *", "* * 32 * *", "* * * 13 *", "abc * * * *", "*/0 * * * *", "" }
	do
		spec.test(
			`a schedule that is not five fields or is out of range is refused naming it [{schedule}]`,
			{ story = STORY, ac = 4 },
			function(t)
				-- A manifest with a schedule that is not five fields or is out of range is refused, naming the schedule.
				local node = t.node()
				local app = node:unique("badcron")
				local r = node:deploy(app, { ["main.luau"] = helpers.echo_app() }, { apis = helpers.HTTP, crons = { schedule } })
				spec.ok(r.status == 400 or r.status == 422, r)
				spec.ok(spec.contains(r.error, spec.trim(schedule)) or schedule == "", r)
				spec.ok(node:get("/api/apps").data.apps[app] == nil, "the refused app is not listed")
			end
		)
	end

	for _, schedule in { "* * * * *", "*/5 * * * *", "0 3 1-15 * *", "0,30 9-17/2 * * 1-5" } do
		spec.test(`valid five field utc schedules are accepted [{schedule}]`, { story = STORY, ac = 4 }, function(t)
			-- ...five fields in UTC (`*`, `*/n`, `a`, `a-b`, `a-b/n`, lists).
			local node = t.node()
			local app = node:unique("goodcron")
			spec.eq(
				node:deploy(app, { ["main.luau"] = helpers.echo_app() }, { apis = helpers.HTTP, crons = { schedule } }).status,
				201
			)
		end)
	end
end
