import unittest
from report import summarize


class CaptureTest(unittest.TestCase):
    def test_wall_and_poll_time_are_separate_and_requests_stay_grouped(self):
        traces = [{"traceID": "first", "spans": [
            {"operationName": "app.request", "duration": 3000, "tags": [
                {"key": "app", "value": "a"}, {"key": "http.response.status_code", "value": 500}]},
            {"operationName": "http.headers.reused", "duration": 2800, "tags": [
                {"key": "busy_ns", "value": 12000}]}]},
            {"traceID": "second", "spans": [{"operationName": "app.request", "duration": 100,
              "tags": [{"key": "app", "value": "b"}]}]}]
        result = summarize(traces)
        self.assertIn("http.headers.reused", result)
        self.assertIn("2.800", result)
        self.assertIn("0.012", result)
        self.assertIn("first", result)

    def test_standalone_run_shows_its_exit_and_phase_without_http_columns(self):
        traces = [{"traceID": "standalone", "spans": [
            {"operationName": "cli.run", "duration": 2100, "tags": [
                {"key": "process.exit.code", "value": "1"}, {"key": "mode", "value": "eval"}]},
            {"operationName": "vm.engine", "duration": 500, "tags": []}]}]
        result = summarize(traces)
        self.assertIn("eval", result)
        self.assertIn("vm.engine", result)
        self.assertIn("/trace/standalone", result)
        self.assertNotIn("HTTP 5xx", result)

    def test_export_skips_empty_searches_and_deduplicates_the_same_span(self):
        import gzip
        import io
        import json
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from unittest.mock import patch
        from urllib.error import HTTPError
        from report import export, write_timeline

        packet = json.dumps({"result": {"resourceSpans": [{"scopeSpans": [{"spans": [{
            "traceId": "trace", "spanId": "span", "name": "app.request", "startTimeUnixNano": "10000",
            "endTimeUnixNano": "20000", "attributes": [{"key": "app", "value": {"stringValue": "todos"}}],
        }]}]}]}}).encode()
        responses = [HTTPError("url", 404, "not found", {}, None), io.BytesIO(packet), io.BytesIO(packet)]
        with TemporaryDirectory() as temporary, patch("report.urlopen", side_effect=responses):
            folder = Path(temporary)
            traces = export(folder, "service", "2026-01-01T00:00:00Z")
            self.assertEqual(len(traces), 1)
            self.assertEqual(len(traces[0]["spans"]), 1)
            with gzip.open(folder / "traces.ndjson.gz", "rt") as archive:
                self.assertEqual(len([json.loads(line) for line in archive]), 2)
            write_timeline(folder, traces)
            metadata, request = json.loads((folder / "timeline.json").read_text())["traceEvents"]
            self.assertIn("todos", metadata["args"]["name"])
            self.assertEqual((request["ts"], request["dur"]), (10, 10))
