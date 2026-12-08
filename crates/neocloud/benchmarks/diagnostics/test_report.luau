--!nonstrict
--   scripts/lute.sh run crates/neocloud/benchmarks/diagnostics/test_report.luau

local pylib = require("../../../neoc/benchmarks/lib/pylib")
local t = require("../../../neoc/benchmarks/lib/unittest")
local report = require("./report")

local function tag(key, value)
	return { key = key, value = value }
end

t.test("test_wall_and_poll_time_are_separate_and_requests_stay_grouped", function()
	local traces = {
		{ traceID = "first", spans = {
			{ operationName = "app.request", duration = 3000, tags = { tag("app", "a"), tag("http.response.status_code", 500) } },
			{ operationName = "http.headers.reused", duration = 2800, tags = { tag("busy_ns", 12000) } },
		} },
		{ traceID = "second", spans = { { operationName = "app.request", duration = 100, tags = { tag("app", "b") } } } },
	}
	local result = report.summarize(traces)
	t.assertIn("http.headers.reused", result)
	t.assertIn("2.800", result)
	t.assertIn("0.012", result)
	t.assertIn("first", result)
end)

t.test("test_standalone_run_shows_its_exit_and_phase_without_http_columns", function()
	local traces = {
		{ traceID = "standalone", spans = {
			{ operationName = "cli.run", duration = 2100, tags = { tag("process.exit.code", "1"), tag("mode", "eval") } },
			{ operationName = "vm.engine", duration = 500, tags = {} },
		} },
	}
	local result = report.summarize(traces)
	t.assertIn("eval", result)
	t.assertIn("vm.engine", result)
	t.assertIn("/trace/standalone", result)
	t.assertNotIn("HTTP 5xx", result)
end)

t.test("test_export_skips_empty_searches_and_deduplicates_the_same_span", function()
	local packet = pylib.dumps({
		result = { resourceSpans = { { scopeSpans = { { spans = { {
			traceId = "trace", spanId = "span", name = "app.request", startTimeUnixNano = "10000",
			endTimeUnixNano = "20000", attributes = { { key = "app", value = { stringValue = "todos" } } },
		} } } } } } },
	}, { compact = true })
	local responses = { { status = 404, lines = {} }, { status = 200, lines = { packet } }, { status = 200, lines = { packet } } }
	local calls = 0
	local original = report.urlopen
	report.urlopen = function(_url)
		calls += 1
		return responses[calls]
	end
	local ok, err = pcall(function()
		pylib.withTempDir(function(folder)
			local traces = report.export(folder, "service", "2026-01-01T00:00:00Z")
			t.assertEqual(#traces, 1)
			t.assertEqual(#traces[1].spans, 1)
			local archive = pylib.run({ "gzip", "-dc", pylib.join(folder, "traces.ndjson.gz") })
			t.assertEqual(#pylib.splitlines(archive.stdout), 2)
			report.write_timeline(folder, traces)
			local events = pylib.readJson(pylib.join(folder, "timeline.json")).traceEvents
			local metadata, request = events[1], events[2]
			t.assertIn("todos", metadata.args.name)
			t.assertEqual({ request.ts, request.dur }, { 10, 10 })
		end)
	end)
	report.urlopen = original
	if not ok then
		error(err, 0)
	end
end)

t.run()
