"""Exercise the bundled Postgres build in a container with only loopback networking."""

import os
import subprocess
import tempfile
import time

import pytest


DATA_DIR = "/var/lib/neocloud"
INSTALL_DIR = f"{DATA_DIR}/postgres-server"
POSTMASTER_PID = f"{DATA_DIR}/postgres/postmaster.pid"
SERVER_PID = "/tmp/spec-neocloud.pid"


def docker(*arguments, check=True):
    return subprocess.run(["docker", *arguments], check=check, capture_output=True, text=True, timeout=25)


def in_container(container, *arguments, check=True):
    return docker("exec", container, *arguments, check=check)


def start_and_stop(container, timeout):
    with tempfile.TemporaryFile(mode="w+t") as logs:
        began = time.monotonic()
        node = subprocess.Popen(
            ["docker", "exec", container, "sh", "-c", f'echo "$$" > {SERVER_PID}; exec neocloud serve'],
            stdout=logs, stderr=subprocess.STDOUT,
        )
        try:
            while time.monotonic() - began < timeout and node.poll() is None:
                response = in_container(
                    container, "curl", "--max-time", "1", "-fsS", "-o", "/dev/null", "-w", "%{http_code}",
                    "http://127.0.0.1:8080/api/healthz", check=False,
                )
                if response.returncode == 0 and response.stdout == "200":
                    break
                time.sleep(0.1)
            else:
                logs.seek(0)
                pytest.fail(f"bundled node did not serve health within {timeout}s\n{logs.read()}")

            postgres_pid = in_container(container, "cat", POSTMASTER_PID).stdout.splitlines()[0]
            assert postgres_pid.isdecimal() and int(postgres_pid) > 1
            in_container(container, "sh", "-c", 'kill -0 "$1"', "sh", postgres_pid)
            node_pid = in_container(container, "cat", SERVER_PID).stdout.strip()
            assert node_pid.isdecimal() and int(node_pid) > 1
            in_container(container, "sh", "-c", 'kill -TERM "$1"', "sh", node_pid)
            assert node.wait(timeout=15) == 0, "NeoCloud did not stop cleanly on SIGTERM"
            # The supervisor is still running in the same PID namespace.
            in_container(container, "test", "!", "-e", POSTMASTER_PID)
            assert in_container(container, "sh", "-c", 'kill -0 "$1"', "sh", postgres_pid, check=False).returncode != 0
        finally:
            if node.poll() is None:
                node.kill()
                node.wait(timeout=5)


@pytest.fixture
def networkless_node(request):
    image = os.getenv("NEOCLOUD_OFFLINE_IMAGE")
    if not image:
        pytest.skip("set NEOCLOUD_OFFLINE_IMAGE to the bundled PostgreSQL build")
    image_id = docker("image", "inspect", "--format", "{{.Id}}", image).stdout.strip()
    container = docker(
        "run", "-d", "--init", "--network", "none", "--pull", "never", "--entrypoint", "/bin/sh",
        "-e", "NEOCLOUD_LISTEN=127.0.0.1:8080", image_id, "-c", "exec sleep infinity",
    ).stdout.strip()
    try:
        assert docker("inspect", "--format", "{{.HostConfig.NetworkMode}}", container).stdout.strip() == "none"
        # Linux can create inactive tunnel devices even in an unconnected namespace.
        links = in_container(container, "sh", "-c", """
            for link in /sys/class/net/*/flags; do
                read -r flags < "$link"
                if [ "$((flags & 1))" -ne 0 ]; then basename "$(dirname "$link")"; fi
            done
        """).stdout.split()
        assert links == ["lo"]
        assert len(in_container(container, "cat", "/proc/net/route").stdout.splitlines()) == 1
        assert all(row.split()[-1] == "lo" for row in
                   in_container(container, "cat", "/proc/net/ipv6_route").stdout.splitlines())
        in_container(container, "test", "!", "-e", INSTALL_DIR)
        in_container(container, "test", "!", "-e", f"{DATA_DIR}/postgres")
        if request.param == "warm":
            start_and_stop(container, timeout=60)
        yield container, request.param
    finally:
        docker("rm", "-f", "-v", container, check=False)


def installed_postgres(container):
    binary, = in_container(container, "find", INSTALL_DIR, "-type", "f", "-path", "*/bin/postgres").stdout.splitlines()
    return in_container(container, "stat", "-c", "%s:%y", binary).stdout.strip()


@pytest.mark.story("neocloud", "001", ac=2)
@pytest.mark.parametrize("networkless_node", ["cold", "warm"], indirect=True)
def test_the_bundled_build_runs_without_a_network(networkless_node):
    """A clean bundled install and a restart both serve health and stop their PostgreSQL child offline."""
    container, start = networkless_node
    if start == "cold":
        start_and_stop(container, timeout=60)
        assert int(installed_postgres(container).split(":", 1)[0]) > 0
    else:
        before = installed_postgres(container)
        start_and_stop(container, timeout=5)
        assert installed_postgres(container) == before
