"""Story 037: Check that a node is healthy. The rest of the story (health, platform, token guard) is specified in
crates/neocloud/features/037-*.feature; what stays here needs a database killed, a node's log read or the Compose stack.
(The Karate run also runs against the candidate image, so the embedded-node facts are checked there too.)"""
import os
import re
import signal

import pytest

from harness import target
from neocloud.helpers import Node, until

STORY = "037"


@pytest.mark.story("neocloud", STORY, ac=1)
def test_healthz_answers_503_when_postgres_does_not(neocloud_bin, tmp_path):
    """...and 503 `postgres: …` when it does not."""
    n = Node(neocloud_bin, tmp_path, "spec-sick").start()
    try:
        if target.is_docker():
            n.break_database()  # the stack's Postgres service stops
        else:
            pid = int((n.data_dir / "postgres" / "postmaster.pid").read_text().split("\n")[0])
            os.kill(pid, signal.SIGKILL)
        r = until(lambda: (lambda x: x if x.status == 503 else None)(n.get("/api/healthz", token=None)), 40, 0.5)
        assert r is not None, n.get("/api/healthz", token=None)
        assert str(r.error).startswith("postgres:"), r
    finally:
        n.stop()


@pytest.mark.story("neocloud", STORY, ac=2)
def test_the_platform_reports_whether_secrets_are_encrypted_for_the_target(node):
    """`GET /api/platform` reports `secrets_encrypted`: true for a single embedded node (it makes its own key), false on
    the image target, whose unkeyed container node has none (the Karate feature's image run uses the image's embedded Postgres, not a Compose stack's shared one)."""
    assert node.get("/api/platform").data["security"]["secrets_encrypted"] is (not target.is_docker())


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_node_beyond_loopback_without_a_key_or_token_warns_at_start_and_still_starts(neocloud_bin, tmp_path):
    """A node that listens beyond the loopback address logs a warning at start when it has no API token (the control API
    and MCP are open); a cluster node with no cluster key (secrets stored as plain text) warns, loudly, whatever it listens on."""
    n = Node(neocloud_bin, tmp_path, "spec-wide", listen_host="0.0.0.0").start()
    try:
        log = re.sub(r"\x1b\[[0-9;]*m", "", n.log).lower()
        if target.is_docker():  # a stack's nodes share a Postgres: a cluster, which must be given a key
            assert re.search(r"warn.*no cluster key.*unencrypted", log), log[-800:]
        else:
            assert "no cluster key" not in log, "a single node makes its own key: " + log[-800:]
        assert re.search(r"warn.*no api token.*unauthenticated", log), log[-800:]
        assert n.get("/api/healthz", token=None).status == 200, "it still starts"
    finally:
        n.stop()


@pytest.mark.story("neocloud", STORY, ac=3)
def test_a_loopback_node_does_not_warn(node):
    """...only a node beyond loopback warns."""
    if target.is_docker():
        pytest.skip("docker target: a container's node always listens beyond loopback (0.0.0.0, to be reachable), so it warns, rightly")
    log = node.log.lower()
    assert "cluster key" not in log and "api token" not in log, node.log[-800:]
