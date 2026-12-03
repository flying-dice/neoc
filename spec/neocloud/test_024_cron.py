"""Story 024: Run work on a schedule."""
import pytest

from neocloud.helpers import HTTP, echo_app, until

STORY = "024"


@pytest.mark.story("neocloud", STORY, ac=1)
def test_each_cron_expression_calls_on_schedule_with_the_schedule_and_the_scheduled_time(cron_run):
    """Each cron expression calls `on_schedule` with the schedule and the scheduled time."""
    row = cron_run.rows[0]
    assert row["expr"] == "* * * * *"
    assert row["at"] and row["at"] != "nil" and row["at"] != ""


@pytest.mark.story("neocloud", STORY, ac=2)
def test_each_occurrence_runs_once_across_the_cluster(cron_run):
    """Each occurrence runs once across the cluster (two nodes had the app loaded)."""
    ats = [r["at"] for r in cron_run.rows]
    assert len(ats) == len(set(ats)), cron_run.rows


@pytest.mark.story("neocloud", STORY, ac=2)
@pytest.mark.skip(reason="not-met part of the vault: an occurrence a node claimed and then died running is not run again, and a "
                         "minute with every node down is skipped; both need a node to die inside a minute boundary, which is not deterministic black box")
def test_an_occurrence_survives_the_loss_of_the_node_that_claimed_it():
    """...including when a node is lost."""


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_failed_run_is_logged(node, cron_run):
    """A failed run is logged (`cron <expression> failed: …` as a warning)."""
    assert node.wait_log(cron_run.app, r"cron \* \* \* \* \* failed", level="warn", timeout=15), node.log_text(cron_run.app)


@pytest.mark.story("neocloud", STORY, ac=4)
@pytest.mark.parametrize("schedule", ["* * * *", "* * * * * *", "61 * * * *", "* 24 * * *", "* * 32 * *", "* * * 13 *",
                                      "abc * * * *", "*/0 * * * *", ""])
def test_a_schedule_that_is_not_five_fields_or_is_out_of_range_is_refused_naming_it(node, schedule):
    """A manifest with a schedule that is not five fields or is out of range is refused, naming the schedule."""
    app = node.unique("badcron")
    r = node.deploy(app, {"main.luau": echo_app()}, apis=HTTP, crons=[schedule])
    assert r.status in (400, 422), r
    assert schedule.strip() in r.error or schedule == "", r
    assert app not in node.get("/api/apps").data["apps"]


@pytest.mark.story("neocloud", STORY, ac=4)
@pytest.mark.parametrize("schedule", ["* * * * *", "*/5 * * * *", "0 3 1-15 * *", "0,30 9-17/2 * * 1-5"])
def test_valid_five_field_utc_schedules_are_accepted(node, schedule):
    """...five fields in UTC (`*`, `*/n`, `a`, `a-b`, `a-b/n`, lists)."""
    app = node.unique("goodcron")
    assert node.deploy(app, {"main.luau": echo_app()}, apis=HTTP, crons=[schedule]).status == 201
