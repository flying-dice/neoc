"""Story 027: recover a stored offset after the broker log changes."""
import json
import os
import re
import subprocess

import pytest

from harness import target
from neocloud.helpers import HTTP, free_port, routed, until

TOPIC = "neocloud.messages"
IMAGE = os.environ.get("NEOCLOUD_SPEC_KAFKA_IMAGE")
CONSUMER = routed('return tostring(kv.get(req.path))', '''
local kv = require("neocloud:kv")
require("neocloud:queue").on_message("jobs", function(message)
    kv.put("/" .. message:body():get("task"), "delivered")
end)''')


@pytest.fixture
def disposable_broker():
    if not target.is_docker() or not IMAGE:
        pytest.skip("The Kafka offset test needs the Docker target and disposable broker image from with-api-adapters.sh")
    port = free_port()
    address = f"host.docker.internal:{port}"
    broker = subprocess.check_output([
        "docker", "run", "-d", "--rm", "--publish", f"{port}:9092", "--add-host", "host.docker.internal:host-gateway",
        IMAGE, "redpanda", "start", "--overprovisioned", "--smp=1", "--memory=512M", "--reserve-memory=0M",
        "--node-id=0", "--check=false", "--kafka-addr=0.0.0.0:9092", f"--advertise-kafka-addr={address}",
    ], text=True).strip()

    def rpk(*args, payload=None):
        return subprocess.run(["docker", "exec", "-i", broker, "rpk", *args], input=payload,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=25,
                              check=True).stdout

    try:
        assert until(lambda: re.search(r"Healthy:\s+true", rpk("cluster", "health")), 25, 0.25)
        yield address, rpk
    finally:
        subprocess.run(["docker", "rm", "-f", broker], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)


@pytest.mark.story("neocloud", "027", ac=2)
@pytest.mark.parametrize("change", ("recreated-topic", "trimmed-log"))
def test_a_broker_log_older_or_newer_than_the_stored_offsets_is_rewound(fresh_node, disposable_broker, change):
    """Move the broker log outside a committed offset and verify that NeoCloud resumes and acknowledges delivery."""
    address, rpk = disposable_broker
    node = fresh_node("spec-kafka-rewind", args=["--kafka-brokers", address, "--kafka-partitions", "1"])
    app = node.unique("rewind")
    assert node.deploy(app, {"main.luau": CONSUMER}, apis=HTTP + ["neocloud:kv", "neocloud:queue"],
                       queues={"jobs": {}}).status == 201

    def offset():
        return node.stack.psql(f"SELECT next_offset FROM kafka_offsets WHERE topic = '{TOPIC}' AND partition = 0")

    for number in range(3):
        task = f"seed-{number}"
        result = node.post(f"/api/apps/{app}/queues/jobs/messages", {"body": {"task": task}})
        assert result.status == 202, result
        assert until(lambda: node.app(app, "/" + task).text == "delivered", 15)
    assert until(lambda: offset() == "3", 10)
    node.stop()
    record = json.loads(rpk("topic", "consume", TOPIC, "--offset", "2", "--num", "1", "--format", "%v"))

    def publish(task):
        document = {**record, "body": {"task": task}}
        return int(rpk("topic", "produce", TOPIC, "--partition", "0", "--output-format", "%o\n",
                       payload=json.dumps(document) + "\n"))

    if change == "recreated-topic":
        rpk("topic", "delete", TOPIC)
        assert until(lambda: TOPIC not in rpk("topic", "list"), 10, 0.25)
        rpk("topic", "create", TOPIC, "--partitions", "1")
        final = publish("recovered")
        assert final == 0
    else:
        assert publish("trimmed") == 3
        final = publish("recovered")
        assert final == 4
        rpk("topic", "trim-prefix", TOPIC, "--partitions", "0", "--offset", str(final), "--no-confirm")

    node.start()
    assert until(lambda: node.app(app, "/recovered").text == "delivered", 20)
    assert until(lambda: offset() == str(final + 1), 10)
    assert node.app(app, "/trimmed").text == "nil"
    assert "committed offset is outside the log: resuming at its start" in node.log
