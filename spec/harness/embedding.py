"""Build and run the Rust embedding acceptance fixture."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

def check(case):
    import pytest

    binary = os.environ.get("NEOC_EMBEDDING_BIN")
    if not binary:
        pytest.skip("set NEOC_EMBEDDING_BIN to the prebuilt Rust embedding fixture")
    path = Path(binary).resolve(strict=True)
    result = subprocess.run([str(path), "--exact", case], capture_output=True, text=True, timeout=20)
    assert result.returncode == 0 and "1 passed; 0 failed; 0 ignored" in result.stdout, (
        result.stdout + result.stderr
    )


def build(destination):
    root = Path(__file__).resolve().parents[2]
    command = ["cargo", "test", "--locked", "-p", "neoc-vm", "--profile", "release-neocloud",
               "--test", "embedding", "--no-run", "--message-format=json-render-diagnostics"]
    result = subprocess.run(command, cwd=root, stdout=subprocess.PIPE, text=True, check=True)
    executables = []
    for line in result.stdout.splitlines():
        item = json.loads(line)
        if item.get("reason") == "compiler-artifact" and item["target"]["name"] == "embedding" and item.get("executable"):
            executables.append(item["executable"])
    if len(executables) != 1:
        raise ValueError(f"expected one compiled embedding fixture, found {len(executables)}")
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(executables[0], destination)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python spec/harness/embedding.py OUTPUT")
    build(Path(sys.argv[1]))
