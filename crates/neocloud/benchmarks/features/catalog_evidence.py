"""Verify the public GitHub releases cited by NeoCloud story 039 without creating new tags."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import subprocess
import tarfile
from urllib.request import urlopen


HERE = Path(__file__).resolve().parent
# Existing successful producer runs. Pin tags so future releases cannot change a reference.
RUNS = {
    "apps": [("v1.11.1", 47204183205)],
    "notes": [("v1.6.1", 47204183691), ("v1.7.0-rc.1", 47231998331)],
    "calculator": [("v1.2.0", 47231097596), ("v1.2.0-rc.1", 47230329561)],
}


def api(path):
    return json.loads(subprocess.check_output(["gh", "api", path]))


def inspect(app, tag, run_id):
    repo = f"flying-dice/neocloud-{app}"
    root = f"repos/{repo}"
    if api(root)["private"]:
        raise ValueError(f"expected a public repository for {app}")
    run = api(f"{root}/actions/runs/{run_id}")
    release = api(f"{root}/releases/tags/{tag}")
    commit = api(f"{root}/commits/{tag}")["sha"]
    if (run["conclusion"], run["event"], run["head_sha"], run["head_branch"]) != ("success", "push", commit, tag):
        raise ValueError(f"{repo}@{tag} has no matching successful producer run")
    version = tag.removeprefix("v")
    if release["draft"] or release["prerelease"] != ("-" in version):
        raise ValueError(f"unexpected release channel for {repo}@{tag}")
    asset, = [item for item in release["assets"] if item["name"] == f"{app}-{version}.tar.gz"]
    # No bearer token is sent by urllib, including when following the signed asset redirect.
    with urlopen(asset["browser_download_url"], timeout=30) as response:
        archive = response.read()
    digest = "sha256:" + hashlib.sha256(archive).hexdigest()
    if digest != asset["digest"] or len(archive) != asset["size"]:
        raise ValueError(f"published asset integrity failure: {repo}@{tag}")
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as bundle:
        manifest = json.load(bundle.extractfile("neocloud.json"))
        program = bundle.extractfile(manifest.get("entry", "main.luau")).read()
    uri = "kv://apps/registry"
    if manifest["version"] != version or uri not in manifest["resource_allowlist"] or uri.encode() not in program:
        raise ValueError(f"published asset does not match its version and registry contract: {repo}@{tag}")
    return {"repository": repo, "tag": tag, "source": commit, "producer_job": run["html_url"],
            "release": release["html_url"], "prerelease": release["prerelease"], "asset": asset["browser_download_url"],
            "digest": digest, "bytes": len(archive), "registry_uri": uri}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    manual = (HERE.parents[1] / "README.md").read_text()
    for app in RUNS:
        if f"https://github.com/flying-dice/neocloud-{app}/releases" not in manual or f"{app}-*.tar.gz" not in manual:
            raise ValueError(f"missing manual source or archive setting for {app}")
    releases = [inspect(app, tag, run_id) for app, tagged in RUNS.items() for tag, run_id in tagged]
    args.out.write_text(json.dumps({"criteria": ["039/1", "039/2", "039/5"], "releases": releases}, indent=2) + "\n")
    print(f"Verified {len(releases)} published archives, producer runs and manual settings.")


if __name__ == "__main__":
    main()
