"""A Docker Compose stack for the NeoCloud suites: `crates/neocloud/compose.yaml`'s Postgres plus the nodes of one cluster.

Every stack is its own Compose project (`spec-<pid>-<n>`) with ephemeral volumes and random host ports. The tests'
nodes are services added through a generated override file next to the shared compose file (which is not edited):
each extends the shared `node` service and sets its name, flags, environment and published port, so a node is exactly
what the fleet runs, minus the ingress. `down -v` removes everything, also on Ctrl-C (harness/target.py).
"""
from __future__ import annotations

import itertools
import json
import os
import subprocess
from pathlib import Path
from typing import Any, Dict, List, Optional

from . import target

COMPOSE = target.REPO / "crates" / "neocloud" / "compose.yaml"
DB_URL = "postgres://neocloud:neocloud@postgres/neocloud"


class DbUrl(str):
    """The URL of a stack's Postgres as its nodes see it; remembers the stack, so a node given it joins that stack."""

    stack: "Stack"

    def __new__(cls, stack: "Stack") -> "DbUrl":
        obj = super().__new__(cls, DB_URL)
        obj.stack = stack
        return obj


class Stack:
    _counter = itertools.count(1)

    def __init__(self, root: Path) -> None:
        self.project = "spec-%d-%d" % (os.getpid(), next(Stack._counter))
        self.dir = Path(root) / self.project
        self.dir.mkdir(parents=True, exist_ok=True)
        self.override = self.dir / "override.yaml"
        self.services: Dict[str, Dict[str, Any]] = {}
        self.removed = False
        self._service_counter = itertools.count(1)
        target.register_cleanup(self.down)

    @property
    def network(self) -> str:
        return "%s_fleet" % self.project

    def new_service(self) -> str:
        return "n%d" % next(self._service_counter)

    # -- compose ---------------------------------------------------------------------------------------------
    def compose(self, *args: str, check: bool = True, timeout: float = 300, **kw: Any) -> subprocess.CompletedProcess:
        env = {k: v for k, v in os.environ.items() if not k.startswith("NEOCLOUD_")}  # the host's settings are not the stack's
        env.update(NEOCLOUD_IMAGE=target.image("neocloud"), NEOCLOUD_NODES="1", COMPOSE_PROJECT_NAME=self.project)
        cmd = ["docker", "compose", "-p", self.project, "-f", str(COMPOSE)]
        if self.services:
            self.override.write_text(json.dumps({"services": self.services}), encoding="utf-8")
            cmd += ["-f", str(self.override)]
        kw.setdefault("stdout", subprocess.PIPE)
        kw.setdefault("stderr", subprocess.STDOUT)
        done = subprocess.run(cmd + list(args), env=env, universal_newlines=True, timeout=timeout, **kw)
        if check and done.returncode != 0:
            raise RuntimeError("docker compose %s failed in %s:\n%s" % (" ".join(args), self.project, (done.stdout or "")[-3000:]))
        return done

    def define(self, service: str, spec: Dict[str, Any]) -> None:
        """A node service: extends the shared `node`, with `spec` on top (environment, command, ports, volumes, extra_hosts)."""
        base = {"extends": {"file": str(COMPOSE), "service": "node"},
                "depends_on": {"postgres": {"condition": "service_healthy"}},
                "pull_policy": "never"}
        base.update(spec)
        self.services[service] = base

    def up(self, service: str) -> None:
        self.compose("up", "-d", "--no-build", service)

    def stop(self, service: str) -> None:
        self.compose("stop", "-t", "30", service, check=False)

    def kill(self, service: str) -> None:
        self.compose("kill", service, check=False)

    def remove(self, service: str) -> None:
        self.compose("rm", "-sf", "-v", service, check=False)
        self.services.pop(service, None)

    def logs(self, service: str) -> str:
        done = self.compose("logs", "--no-color", "--no-log-prefix", service, check=False, stderr=subprocess.DEVNULL)
        return done.stdout or ""

    def state(self, service: str) -> str:
        done = self.compose("ps", "-a", "--format", "{{.State}}", service, check=False, stderr=subprocess.DEVNULL)
        return (done.stdout or "").strip()

    # -- the database -----------------------------------------------------------------------------------------
    def ensure_database(self) -> None:
        self.compose("up", "-d", "--wait", "postgres")

    def psql(self, sql: str) -> Optional[str]:
        done = self.compose("exec", "-T", "postgres", "psql", "-U", "neocloud", "-d", "neocloud", "-tAc", sql, check=False,
                            stderr=subprocess.DEVNULL)
        return done.stdout.strip() if done.returncode == 0 else None

    def stop_database(self) -> None:
        self.compose("stop", "-t", "2", "postgres")

    def start_database(self) -> None:
        self.compose("start", "postgres")

    # -- teardown -----------------------------------------------------------------------------------------------
    def down(self) -> None:
        if self.removed:
            return
        self.removed = True
        self.compose("down", "-v", "--remove-orphans", "-t", "2", check=False, timeout=180)
