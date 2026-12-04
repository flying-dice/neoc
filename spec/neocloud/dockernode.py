"""`Node` for the docker target: one container of a Compose stack, behind the same interface as the local process.

Tests construct `Node(...)` (or use the node fixtures) exactly as for a local binary; `Node.__new__` returns this class
when the suites run with `--target docker`. What maps to what:

  start / stop / kill / restart   `compose up -d` / `stop` / `kill` / stop+start of the node's service
  --listen, --data-dir, --node    the image's own settings; the node's name is NEOCLOUD_NODE
  args, env                       the container's command (`serve <args>`) and environment
  database_url                    `Node.database()` is a `DbUrl`: a node given one joins that stack (one Postgres)
  url                             http://127.0.0.1:<random free port>, published by the stack
  log                             `compose logs` of the container
  cli()/binary                    a script that runs the image's `neocloud` on the stack's network (see harness/dockerrun.py)

The compose defaults meant for a developer's fleet (a cluster key, a 5 s call budget, a smaller heap, a pool of 2, ...) are
blanked, so a node starts with the product's own defaults, as the local process does; a test sets what it means.
"""
from __future__ import annotations

import subprocess
import threading
import time
from pathlib import Path
from typing import Dict, List, Optional

import requests

from harness import dockerrun, target
from harness.stack import DbUrl, Stack
from neocloud.helpers import Node, free_port

# text settings: empty means unset; numeric ones (and the app domain, a plain string with a default) have no such rule, so they
# are removed (null) and the image's own default applies
BLANKED = ("NEOCLOUD_CLUSTER_KEY", "NEOCLOUD_VALKEY_URL", "NEOCLOUD_KAFKA_BROKERS")
REMOVED = ("NEOCLOUD_APP_DOMAIN", "NEOCLOUD_POOL_SIZE", "NEOCLOUD_IDLE_EVICT_SECS", "NEOCLOUD_CALL_BUDGET_MS", "NEOCLOUD_VM_MEMORY_MB")


class DockerNode(Node):
    def __init__(self, binary: Path, root: Path, name: str, args: Optional[List[str]] = None, env: Optional[Dict[str, str]] = None,
                 token: Optional[str] = None, database_url: Optional[str] = None, data_dir: Optional[Path] = None,
                 name_flag: bool = True, listen_host: str = "127.0.0.1",
                 native_modules: Optional[Path] = None) -> None:
        self.listen_host = listen_host
        self.root, self.name, self.name_flag = root, name, name_flag
        self.extra_args = list(args or [])
        self.extra_env = dict(env or {})
        self.native_module_source = native_modules
        self._set_native_module_path(Path("/spec-native-modules") if native_modules else None)
        self.api_token = token
        self.database_url = database_url
        self.data_dir = data_dir or (Path(root) / ("data-" + name))  # nothing on the host: embedded-Postgres tests skip
        self.port = free_port()
        self.proc = None
        self.http = requests.Session()
        self.http.trust_env = False
        self._counter = 0
        if isinstance(database_url, DbUrl):
            self.stack = database_url.stack
        else:
            self.stack = Stack(Path(root))
        self.service = self.stack.new_service()
        self.binary = dockerrun.write_wrapper(
            Path(root) / ("bin-" + self.stack.project + "-" + self.service) / "neocloud", target.image("neocloud"), target.basetemp(),
            network=self.stack.network, rewrite={"http://127.0.0.1:%d" % self.port: "http://%s:8080" % self.service}, home="/tmp")

    # -- process --------------------------------------------------------------------------------------------
    def _spec(self) -> dict:
        env: Dict[str, Optional[str]] = {"NEOCLOUD_API_TOKEN": self.api_token or ""}
        for key in BLANKED:
            env[key] = ""
        for key in REMOVED:
            env[key] = None
        if self.name_flag:
            env["NEOCLOUD_NODE"] = self.name
        if self.database_url and not isinstance(self.database_url, DbUrl):
            env["NEOCLOUD_DATABASE_URL"] = str(self.database_url)
        env.update(self.extra_env)
        base = str(target.basetemp())
        volumes = ["%s:%s:ro" % (base, base)]
        if self.native_module_source is not None:
            # Mount just the fixture outside pytest's private parent so the unprivileged node can traverse it.
            volumes.append(f"{self.native_module_source}:{self.native_module_path}:ro")
        return {
            "environment": env,
            "command": ["serve"] + self.extra_args,
            "ports": ["127.0.0.1:%d:8080" % self.port],
            "volumes": volumes,
            "extra_hosts": ["host.docker.internal:host-gateway"],
        }

    def start(self, timeout: float = 120.0) -> "DockerNode":
        self.stack.define(self.service, self._spec())
        if self.stack.state("postgres") != "running":
            self.stack.ensure_database()
        self.stack.up(self.service)
        end = time.time() + timeout
        while time.time() < end:
            state = self.stack.state(self.service)
            if state in ("exited", "dead"):
                raise RuntimeError("node %s exited early:\n%s" % (self.name, self.log[-3000:]))
            try:
                if self.healthz().status == 200:
                    return self
            except Exception:
                pass
            time.sleep(0.3)
        log = self.log[-3000:]
        self.stop()
        raise RuntimeError("node %s did not become healthy:\n%s" % (self.name, log))

    def stop(self) -> None:
        self.stack.stop(self.service)

    def kill(self) -> None:
        self.stack.kill(self.service)

    def restart(self) -> "DockerNode":
        self.stop()
        return self.start()

    def dispose(self) -> None:
        """Remove the container; the stack too when no other node of it is left."""
        self.stack.remove(self.service)
        if not self.stack.services:
            self.stack.down()

    @property
    def log(self) -> str:  # type: ignore[override]
        return self.stack.logs(self.service)

    # -- http: the published port ---------------------------------------------------------------------------
    @property
    def url(self) -> str:
        return "http://127.0.0.1:%d" % self.port

    def database(self) -> str:
        return DbUrl(self.stack)

    # -- the embedded database does not exist here ----------------------------------------------------------------
    def break_database(self) -> None:
        self.stack.stop_database()
