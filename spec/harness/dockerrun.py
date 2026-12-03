"""`docker run` for the command-line programs: neoc and the neocloud CLI, as the suites call them.

One seam, two shapes:

* `argv(...)`: the docker command for one invocation (used by `runner.Sandbox`, which knows exactly which environment
  variables a test set).
* `write_wrapper(...)`: an executable script that stands in for the binary where a test runs it itself (subprocess,
  `exec "$0"` in a shell, pexpect): it forwards its arguments, its working directory and the environment that matters.

pytest's temp root is mounted at the same path in the container, so every path a test passes means the same thing on
both sides. The container runs as the invoking user, so files it writes in the mount stay deletable.
"""
from __future__ import annotations

import json
import os
import stat
import sys
from pathlib import Path
from typing import Dict, List, Mapping, Optional, Sequence

SPEC = Path(__file__).resolve().parents[1]
FORWARD_PREFIXES = ("NEOC_", "NEOCLOUD_", "LUA_", "XDG_")
FORWARD_NAMES = ("TERM", "NO_COLOR", "CLICOLOR_FORCE", "RUST_BACKTRACE", "RUST_LOG", "HOME")


def argv(image: str, args: Sequence[str], *, mount: Path, cwd: Path, env: Mapping[str, str], tty: bool = False,
         exe: Optional[str] = None, network: Optional[str] = None, user: bool = True) -> List[str]:
    """`docker run --rm -i [-t] -v <mount>:<mount> -w <cwd> -e … [--entrypoint exe] <image> <args…>`."""
    cmd = ["docker", "run", "--rm", "-i", "--init"]
    if tty:
        cmd.append("-t")
    if user:
        cmd += ["--user", "%d:%d" % (os.getuid(), os.getgid())]
    if network:
        cmd += ["--network", network]
    cmd += ["-v", "%s:%s" % (mount, mount), "-w", str(cwd)]
    for key, value in env.items():
        cmd += ["-e", "%s=%s" % (key, value)]
    if exe is not None:
        cmd += ["--entrypoint", str(exe)]
    return cmd + [image] + [str(a) for a in args]


def forwarded(env: Mapping[str, str]) -> Dict[str, str]:
    return {k: v for k, v in env.items() if k.startswith(FORWARD_PREFIXES) or k in FORWARD_NAMES}


def write_wrapper(path: Path, image: str, mount: Path, network: Optional[str] = None, rewrite: Optional[Dict[str, str]] = None,
                  home: Optional[str] = None) -> Path:
    """An executable `path` that runs the image's entrypoint with this process's arguments.

    `rewrite` maps strings found in arguments and NEOCLOUD_* values (a node's host-side URL) to what the container
    must use instead (its address on the compose network). `home` pins HOME (the host's HOME means nothing inside).
    """
    config = {"image": image, "mount": str(mount), "network": network, "rewrite": rewrite or {}, "home": home}
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("#!%s\nimport sys\nsys.path.insert(0, %r)\nfrom harness import dockerrun\n"
                    "dockerrun.main(%r)\n" % (sys.executable, str(SPEC), config), encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return path


def main(config: Mapping) -> None:  # the wrapper script's body
    rewrite = config.get("rewrite") or {}

    def fix(text: str) -> str:
        for old, new in rewrite.items():
            text = text.replace(old, new)
        return text

    def unfix(data: bytes) -> bytes:
        for old, new in rewrite.items():
            data = data.replace(new.encode(), old.encode())
        return data

    env = {k: fix(v) for k, v in forwarded(os.environ).items()}
    if config.get("home"):
        env["HOME"] = config["home"]
    tty = os.isatty(0)
    cmd = argv(config["image"], [fix(a) for a in sys.argv[1:]], mount=Path(config["mount"]), cwd=Path(os.getcwd()), env=env,
               tty=tty, network=config.get("network"))
    if tty or not rewrite:
        os.execvp("docker", cmd)
    # no terminal and addresses to translate back: what the program prints about its container address (`http://n1:8080/…`)
    # is shown as the address the caller used. Streamed line by line (`logs -f`), signals passed on.
    import signal
    import subprocess
    import threading
    child = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

    def pump(src, dst) -> None:
        for line in iter(src.readline, b""):
            dst.write(unfix(line))
            dst.flush()

    for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(sig, lambda signum, frame: child.send_signal(signum))
    threads = [threading.Thread(target=pump, args=(child.stdout, sys.stdout.buffer)),
               threading.Thread(target=pump, args=(child.stderr, sys.stderr.buffer))]
    for t in threads:
        t.start()
    code = child.wait()
    for t in threads:
        t.join()
    sys.exit(code)
