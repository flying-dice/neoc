"""Black-box driver for the neoc binary: run it in a scratch directory, read its exit status and output.

Nothing here knows how neoc is written. It builds the binary (or takes NEOC_BIN), runs it in a sandbox with its own
HOME and a scrubbed environment, and hands back what a person or a CI log would see.
"""
from __future__ import annotations

import os
import shutil
import stat
import subprocess
import sys
import tarfile
import time
import zipfile
from pathlib import Path
from typing import Dict, Iterable, List, Mapping, Optional, Sequence, Union

from . import dockerrun, target

REPO = Path(__file__).resolve().parents[2]

# Docker Desktop for Mac shares host folders through a cache that serves a file rewritten (or created after a failed lookup)
# stale for up to ~1.5 s. Before a container runs in a sandbox that has been run in before, wait until nothing in it changed
# that recently. Linux hosts bind-mount directly: no wait. SPEC_SETTLE_SECS overrides.
SETTLE_SECS = float(os.environ.get("SPEC_SETTLE_SECS", "1.6" if sys.platform == "darwin" else "0"))

# Environment variables that change how neoc finds files or modules: a test sets them on purpose or not at all.
SCRUBBED = ("HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "LUA_PATH", "LUA_CPATH", "NEOC_TEST_TIMEOUT_SECS",
            "NO_COLOR", "CLICOLOR_FORCE", "RUST_BACKTRACE")


def flat(text: str) -> str:
    """Collapse all whitespace (and the diagnostic frame's `│` bars): neoc wraps its lines to a width, so tests compare
    words, not line breaks."""
    return " ".join(text.replace("│", " ").split())


def squash(text: str) -> str:
    """Drop all whitespace and diagnostic frame bars: for finding a long path that the error frame wrapped."""
    return "".join(text.replace("│", " ").split())


class Result:
    def __init__(self, args: Sequence[str], returncode: int, stdout: str, stderr: str) -> None:
        self.args = list(args)
        self.returncode = returncode
        self.stdout = stdout
        self.stderr = stderr

    @property
    def output(self) -> str:
        return self.stdout + self.stderr

    @property
    def flat(self) -> str:
        return flat(self.output)

    @property
    def squashed(self) -> str:
        return squash(self.output)

    @property
    def flat_stderr(self) -> str:
        return flat(self.stderr)

    def __repr__(self) -> str:  # shown in assertion failures
        return "Result(args=%r, rc=%d,\n stdout=%r,\n stderr=%r)" % (self.args, self.returncode, self.stdout, self.stderr)


def build_neoc() -> Path:
    """The neoc binary under test: NEOC_BIN, else `cargo build -p neoc` once and target/debug/neoc."""
    given = os.environ.get("NEOC_BIN")
    if given:
        path = Path(given).resolve()
        if not path.exists():
            raise RuntimeError("NEOC_BIN=%s does not exist" % given)
        return path
    subprocess.run(["cargo", "build", "-p", "neoc"], cwd=str(REPO), check=True)
    meta = subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=str(REPO), check=True,
                          stdout=subprocess.PIPE, universal_newlines=True)
    import json
    target = Path(json.loads(meta.stdout)["target_directory"])
    return target / "debug" / "neoc"


class Sandbox:
    """A scratch world for one test: `home/` is HOME, `work/` is the working directory."""

    def __init__(self, root: Path, neoc_bin: Path, binary: Optional[Path] = None) -> None:
        self.root = root
        self.neoc_bin = neoc_bin  # what a test runs: the binary, or (docker target) a script that runs the image
        self.binary = binary or neoc_bin  # the real executable file (docker target: copied out of the image)
        self.home = root / "home"
        self.work = root / "work"
        self.home.mkdir(parents=True)
        self.work.mkdir(parents=True)
        self._ran = False  # a container has already seen this sandbox

    # -- environment -------------------------------------------------------------------------------------------
    def env(self, overrides: Optional[Mapping[str, Optional[str]]] = None) -> Dict[str, str]:
        env = {k: v for k, v in os.environ.items() if k not in SCRUBBED and not k.startswith(("NEOC_", "LUA_"))}
        env["HOME"] = str(self.home)
        env["TERM"] = "dumb"
        for key, value in (overrides or {}).items():
            if value is None:
                env.pop(key, None)
            else:
                env[key] = value
        return env

    @property
    def config_dir(self) -> Path:
        return self.home / ".config" / "neoc"

    @property
    def trust_dir(self) -> Path:
        return self.config_dir / "trust"

    @property
    def cache_dir(self) -> Path:
        return self.home / ".cache" / "neoc"

    # -- files -------------------------------------------------------------------------------------------------
    def path(self, rel: Union[str, Path]) -> Path:
        return rel if isinstance(rel, Path) and rel.is_absolute() else self.work / rel

    def write(self, rel: Union[str, Path], text: Union[str, bytes] = "", mode: Optional[int] = None) -> Path:
        target = self.path(rel)
        target.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(text, bytes):
            target.write_bytes(text)
        else:
            target.write_text(text, encoding="utf-8")
        if mode is not None:
            target.chmod(mode)
        return target

    def read(self, rel: Union[str, Path]) -> str:
        return self.path(rel).read_text(encoding="utf-8")

    def write_all(self, files: Mapping[str, str], base: Union[str, Path, None] = None) -> None:
        for rel, text in files.items():
            self.write((Path(base) / rel) if base else rel, text)

    def make_zip(self, rel: str, files: Mapping[str, Union[str, bytes]], prefix: str = "") -> Path:
        target = self.path(rel)
        target.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(str(target), "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in files.items():
                z.writestr(prefix + name, data)
        return target

    def make_targz(self, rel: str, files: Mapping[str, Union[str, bytes]], prefix: str = "") -> Path:
        import io
        target = self.path(rel)
        target.parent.mkdir(parents=True, exist_ok=True)
        with tarfile.open(str(target), "w:gz") as t:
            for name, data in files.items():
                raw = data.encode("utf-8") if isinstance(data, str) else data
                info = tarfile.TarInfo(prefix + name)
                info.size = len(raw)
                info.mode = 0o644
                t.addfile(info, io.BytesIO(raw))
        return target

    # -- running -----------------------------------------------------------------------------------------------
    def _in_container(self, exe: Union[str, Path, None]) -> bool:
        """Docker target: neoc, and any compiled executable made inside the temp root, run in the image; a host program
        (`/bin/sh`) or the neoc_bin wrapper itself runs on the host."""
        if not target.is_docker():
            return False
        if exe is None:
            return True
        try:
            inside = Path(os.path.realpath(str(exe))).is_relative_to(target.basetemp()) if hasattr(Path, "is_relative_to") \
                else str(os.path.realpath(str(exe))).startswith(str(target.basetemp()) + os.sep)
        except (OSError, ValueError):
            inside = False
        return inside and Path(str(exe)) != self.neoc_bin

    def _newest_change(self) -> float:
        """The newest modification time (epoch seconds) of anything in the sandbox (bounded walk)."""
        newest, seen, stack = 0.0, 0, [str(self.root)]
        while stack and seen < 20000:
            try:
                with os.scandir(stack.pop()) as it:
                    for entry in it:
                        seen += 1
                        try:
                            st = entry.stat(follow_symlinks=False)
                        except OSError:
                            continue
                        newest = max(newest, st.st_mtime)
                        if entry.is_dir(follow_symlinks=False):
                            stack.append(entry.path)
            except OSError:
                continue
        return newest

    def _settle(self) -> None:
        if SETTLE_SECS and self._ran:
            wait = SETTLE_SECS - (time.time() - self._newest_change())
            if wait > 0:
                time.sleep(min(wait, SETTLE_SECS))
        self._ran = True

    def _command(self, args: Sequence[str], exe: Union[str, Path, None], cwd: Path, env: Mapping[str, str],
                 overrides: Optional[Mapping[str, Optional[str]]], tty: bool) -> "tuple[List[str], Dict[str, str]]":
        """(argv, environment for the process we start). Docker target: `docker run …` started with the real environment
        (it needs its own HOME and DOCKER_*), the sandbox's variables passed in with -e and the unset ones with `env -u`."""
        if not self._in_container(exe):
            return [str(exe or self.neoc_bin)] + [str(a) for a in args], dict(env)
        self._settle()
        passed = dockerrun.forwarded(env)
        passed.update({k: v for k, v in env.items() if overrides and k in overrides and overrides[k] is not None})
        unset = [k for k, v in (overrides or {}).items() if v is None]
        entry = str(exe) if exe is not None else "/usr/local/bin/neoc"
        if unset:
            real = entry
            entry = "/usr/bin/env"
            args = [x for k in unset for x in ("-u", k)] + [real] + [str(a) for a in args]
        for k in unset:
            passed.pop(k, None)
        cmd = dockerrun.argv(target.image("neoc"), args, mount=target.basetemp(), cwd=cwd, env=passed, tty=tty, exe=entry)
        return cmd, dict(os.environ)

    def neoc(self, *args: Union[str, Path], cwd: Union[str, Path, None] = None,
             env: Optional[Mapping[str, Optional[str]]] = None, stdin: Optional[str] = None,
             timeout: float = 60, exe: Union[str, Path, None] = None) -> Result:
        """Run `neoc <args>` with no terminal: stdin is /dev/null unless `stdin` text is given."""
        argv, penv = self._command(args, exe, Path(cwd or self.work), self.env(env), env, False)
        kwargs = {"input": stdin} if stdin is not None else {"stdin": subprocess.DEVNULL}
        done = subprocess.run(argv, cwd=str(cwd or self.work), env=penv, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, universal_newlines=True, timeout=timeout, **kwargs)
        return Result([str(a) for a in args], done.returncode, done.stdout, done.stderr)

    def run(self, *args: Union[str, Path], **kw) -> Result:
        return self.neoc("run", *args, **kw)

    def eval(self, source: str, *args: Union[str, Path], **kw) -> Result:
        return self.neoc("run", "-e", source, *args, **kw)

    def script(self, source: str, *args: Union[str, Path], name: str = "main.luau", **kw) -> Result:
        """Write `source` to a script and `neoc run` it."""
        self.write(name, source)
        return self.neoc("run", name, *args, **kw)

    def spawn(self, *args: Union[str, Path], cwd: Union[str, Path, None] = None,
              env: Optional[Mapping[str, Optional[str]]] = None, timeout: float = 20,
              exe: Union[str, Path, None] = None):
        """Start neoc under a pseudo-terminal (stdin, stdout and stderr are all a terminal); returns a pexpect child."""
        import pexpect
        argv, penv = self._command(args, exe, Path(cwd or self.work), self.env(env), env, True)
        return pexpect.spawn(argv[0], argv[1:], cwd=str(cwd or self.work), env=penv, encoding="utf-8", timeout=timeout,
                             dimensions=(50, 200))

    def put_native(self, lib: Path, name: str = "hello_native", folder: str = ".") -> Path:
        """Copy a built native library to `<folder>/<name>.<ext>`, where the default `package.cpath` finds it."""
        from .native import ext
        target = self.path(Path(folder) / ("%s.%s" % (name, ext())))
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(str(lib), str(target))
        return target

    def executable(self, rel: Union[str, Path]) -> Path:
        target = self.path(rel)
        target.chmod(target.stat().st_mode | stat.S_IXUSR)
        return target


PROMPT_END = "›"


def answer_prompt(child, answer: Optional[str]) -> str:
    """Wait for the permission prompt, send `answer` (None: close stdin with ^D), return the prompt text, then wait for exit."""
    import pexpect
    child.expect(PROMPT_END)
    prompt = child.before
    if answer is None:
        child.sendeof()
    else:
        child.sendline(answer)
    return prompt


def finish(child) -> "tuple[str, int]":
    """Wait for the child to exit; return (everything it printed after the last expect, exit status)."""
    import pexpect
    child.expect(pexpect.EOF)
    text = child.before
    child.close()
    return text, (child.exitstatus if child.exitstatus is not None else 128 + (child.signalstatus or 0))
