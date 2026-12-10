"""Offline author journey. Real Git pushes and tags, gh protocol stand-in, real source archives and host-native build.
The two other runners' uploaded asset metadata is represented in the GitHub response. CI runs the same scenario per host.
"""
import contextlib
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import textwrap
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

REPO = "example/greeting"
TAG = os.environ.get("AUTHOR_RELEASE_TAG", "v0.1.0")
TARGETS = ("x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "aarch64-apple-darwin")
ROOT = Path(__file__).resolve().parents[3]


def run(*args, cwd=None, expect=True, env=None):
    p = subprocess.run(args, cwd=cwd, env=env, capture_output=True)
    if (p.returncode == 0) != expect:
        raise AssertionError(f"{args}: {p.returncode}\n{p.stdout.decode(errors='replace')}\n{p.stderr.decode(errors='replace')}")
    return p.stdout if expect else p.stderr


def git(repo, *args):
    return run("git", *args, cwd=repo)


def workflow_step(name):
    workflow = (ROOT / ".github/workflows/native-module-release.yml").read_text()
    step = workflow.split(f"      - name: {name}\n", 1)[1].split("\n      - ", 1)[0]
    return textwrap.dedent(step.split("        run: |\n", 1)[1])


def native_release(root, bare):
    # Build and package the tagged checkout, as the release runners do. The SDK is resolved from the local checkout.
    checkout = root / "runner"
    run("git", "clone", "--branch", TAG, bare, checkout)
    temp = root / "runner-temp"
    temp.mkdir()
    arch = platform.machine()
    target = "aarch64-apple-darwin" if sys.platform == "darwin" else f"{arch}-unknown-linux-gnu"
    assert target in TARGETS
    ext = "dylib" if sys.platform == "darwin" else "so"
    cargo_target = ROOT / "target/init-tests"
    os.environ.update(CARGO_TARGET_DIR=str(cargo_target), CARGO_NET_OFFLINE="true",
                      NAME="greeting", VERSION=TAG[1:], EXT=ext, NEOC=os.environ["SDK_VERSION"],
                      TARGET=target, RUNNER_TEMP=str(temp), TYPES="types/greeting.d.luau",
                      FEATURES="", LIB="greeting", GITHUB_ENV=str(temp / "env"),
                      GITHUB_STEP_SUMMARY=str(temp / "summary"))
    os.environ.pop("RUSTFLAGS", None)
    os.environ.pop("CARGO_ENCODED_RUSTFLAGS", None)
    run("cargo", "build", "--release", "--locked", "--lib", cwd=checkout)
    os.environ["BUILT"] = str(cargo_target / "release" / f"libgreeting.{ext}")
    archive = f"neoc-greeting-{TAG[1:]}-{target}.tar.gz"
    os.environ["ARCHIVE"] = archive
    run("bash", "-eu", "-o", "pipefail", "-c", workflow_step("Package"), cwd=checkout)
    run("bash", "-eu", "-o", "pipefail", "-c", workflow_step("Verify the archive"), cwd=checkout)
    real = checkout / "dist"
    metadata = []
    packages = []
    def asset(name, data):
        metadata.append(dict(name=name, id=len(metadata)+1, state="uploaded", size=len(data),
                             content_type="application/json" if name.endswith(".json") else "application/octet-stream",
                             digest="sha256:" + hashlib.sha256(data).hexdigest()))
        (real / name).write_bytes(data)
    for platform_target in TARGETS:
        archive = f"neoc-greeting-{TAG[1:]}-{platform_target}.tar.gz"
        data = (real / archive).read_bytes() if platform_target == target else platform_target.encode()
        asset(archive, data)
        asset(archive + ".sha256", f"{hashlib.sha256(data).hexdigest()}  {archive}\n".encode())
        packages.append(dict(target=platform_target, archive=archive, checksum=archive + ".sha256"))
    with tarfile.open(real / f"neoc-greeting-{TAG[1:]}-{target}.tar.gz") as package:
        manifest = json.load(package.extractfile("manifest.json"))
    health = dict(schema=1, repository=REPO, version=TAG, commit=git(bare, "rev-parse", TAG).decode().strip(),
                  neoc=manifest["neoc"], abi=manifest["abi"], spec=False, ci=None,
                  release_run_id=12, release_run_attempt=1, packages=packages)
    asset("neoc-health-v1.json", json.dumps(health).encode())
    return metadata


def gh(args):
    root = Path(os.environ["AUTHOR_FIXTURE"])
    bare = root / "github.git"
    release = root / ("release.json" if TAG == "v0.1.0" else f"{TAG}.json")
    # Protocol failure tests replace just one response; all Git refs still belong to the bare repository.
    override = root / "api-response.json"
    if args[:3] == ["api", "--hostname", "github.com"] and override.is_file():
        response = json.loads(override.read_text())
        if args[3] == response["route"]:
            sys.stdout.buffer.write(bytes(response["body"]))
            sys.stderr.write(response.get("stderr", ""))
            sys.exit(response["status"])
    if args[:3] == ["repo", "create", REPO] and args[3:] in (["--public"], ["--private"]):
        run("git", "init", "--bare", "--initial-branch=main", bare)
    elif args[:3] == ["api", "--hostname", "github.com"]:
        route = args[3]
        if route == f"repos/{REPO}" and bare.is_dir():
            print("{}")
        elif route == f"repos/{REPO}/releases/tags/{TAG}" and release.is_file():
            print(release.read_text())
        elif route.startswith(f"repos/{REPO}/releases/assets/"):
            assert args[4:] == ["-H", "Accept: application/octet-stream"]
            asset_id = int(route.rsplit("/", 1)[1])
            entry = next(a for a in json.loads(release.read_text())["assets"] if a["id"] == asset_id)
            sys.stdout.buffer.write((root / "runner/dist" / entry["name"]).read_bytes())
        elif route == f"repos/{REPO}/releases?per_page=100":
            assert args[4:] == ["--paginate", "--jq", ".[] | select(.draft) | .tag_name"]
            if (root / "draft").exists():
                print(TAG)
        elif route.startswith(f"repos/{REPO}/actions/workflows/release.yml/runs?event=push&head_sha="):
            if (root / "history-removed").exists():
                print('{"workflow_runs":[]}')
                return
            head = git(bare, "rev-parse", f"refs/tags/{TAG}").decode().strip()
            assert route.endswith(head)
            completed = release.exists() and not (root / "still-running").exists()
            print(json.dumps(dict(workflow_runs=[dict(id=12, head_sha=head, head_branch=TAG, event="push",
                                                      status="completed" if completed else "queued",
                                                      conclusion="failure" if (root / "failed-run").exists() else "success")])))
        elif route == f"repos/{REPO}/actions/runs/12":
            if (root / "in-progress").is_file():
                assets = native_release(root, bare)
                release.write_text(json.dumps(dict(tag_name=TAG, draft=False, prerelease="-" in TAG, assets=assets)))
                print(json.dumps(dict(status="completed", conclusion="success")))
            else:
                (root / "in-progress").touch()
                print(json.dumps(dict(status="in_progress")))
        else:
            print("gh: Not Found (HTTP 404)", file=sys.stderr)
            sys.exit(1)
    elif args[:3] == ["release", "create", TAG]:
        assert not release.exists() and "--verify-tag" in args and args[args.index("--repo")+1] == REPO
        git(bare, "rev-parse", "--verify", f"refs/tags/{TAG}")
        prerelease = "--prerelease" in args
        assert prerelease == ("-" in TAG), args
        release.write_text(json.dumps(dict(tag_name=TAG, draft=False, prerelease=prerelease, assets=[])))
    else:
        raise AssertionError(f"unexpected gh call {args}")


@contextlib.contextmanager
def installer_host(root):
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == f"/repos/{REPO}/releases/tags/{TAG}":
                data = (root / "release.json").read_bytes()
            elif self.path == f"/{REPO}/archive/{TAG}.zip":
                data = git(root / "github.git", "archive", "--format=zip", "--prefix=greeting-release/", TAG)
            elif self.path.startswith(f"/{REPO}/releases/download/{TAG}/"):
                data = (root / "runner/dist" / self.path.rsplit("/", 1)[1]).read_bytes()
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            thread.join()


def shim(root, neoc):
    folder = root / "bin"
    folder.mkdir()
    exe = folder / ("gh.exe" if os.name == "nt" else "gh")
    os.environ["AUTHOR_PYTHON"] = sys.executable
    os.environ["AUTHOR_SCRIPT"] = str(Path(__file__).resolve())
    if os.name == "nt":
        # CreateProcess resolves an executable before a batch file. A native argv relay exercises the production lookup.
        src = root / "relay.rs"
        src.write_text('fn main() { let s = std::process::Command::new(std::env::var_os("AUTHOR_PYTHON").unwrap())'
                       '.arg(std::env::var_os("AUTHOR_SCRIPT").unwrap()).arg("gh").args(std::env::args_os().skip(1))'
                       '.status().unwrap(); std::process::exit(s.code().unwrap_or(1)) }')
        run("rustc", src, "-o", exe)
    else:
        exe.write_text('#!/bin/sh\nexec "$AUTHOR_PYTHON" "$AUTHOR_SCRIPT" gh "$@"\n')
        exe.chmod(0o755)
        (folder / "neoc").symlink_to(neoc)
    os.environ["PATH"] = os.pathsep.join((str(folder), os.environ["PATH"]))


def prepare_git_host(root, neoc):
    os.environ.update(AUTHOR_FIXTURE=str(root), GIT_CONFIG_NOSYSTEM="1",
                      GIT_CONFIG_GLOBAL=str(root / "gitconfig"), GIT_TERMINAL_PROMPT="0")
    for name in list(os.environ):
        if name.startswith(("GH_", "GITHUB_")) or name == "NEOC_ALLOW":
            del os.environ[name]
    shim(root, neoc)
    # Git transports are restricted to local files for the test, including on unexpected destinations.
    bare = root / "github.git"
    run("git", "config", "--global", "protocol.allow", "never")
    run("git", "config", "--global", "protocol.file.allow", "always")
    run("git", "config", "--global", f"url.{bare.as_posix()}.insteadOf", f"https://github.com/{REPO}.git")
    return bare


def refusals(root, neoc):
    bare = prepare_git_host(root, neoc)
    project = root / "incomplete"
    project.mkdir()
    git(project, "init", "-b", "main")
    git(project, "config", "user.name", "Package author")
    git(project, "config", "user.email", "author@example.invalid")
    (project / "loom.config.luau").write_text("return {package={name='greeting',version='0.1.0'}}")
    git(project, "add", ".")
    git(project, "commit", "-m", "Prepare manifest")
    def refuse(args, message, folder=project):
        output = run(neoc, "github", *args, cwd=folder, expect=False)
        assert message.encode() in output, output
    refuse(["share"], "choose --repo")
    unavailable = run(neoc, "github", "share", cwd=project, expect=False,
                      env=os.environ | {"PATH": str(root / "empty-path")})
    assert b"cannot start git" in unavailable, unavailable
    git(project, "update-ref", "refs/reviews/current", "HEAD")
    git(project, "symbolic-ref", "HEAD", "refs/reviews/current")
    refuse(["share", "--repo", REPO], "check out the branch")
    git(project, "symbolic-ref", "HEAD", "refs/heads/main")
    refuse(["share", "--repo", "example/"], "OWNER/REPO")
    nested = project / "lib"
    nested.mkdir()
    refuse(["share", "--repo", REPO], "repository root", nested)
    share = ["share", "--repo", REPO]
    refuse(share, "repository unavailable")
    reply = root / "api-response.json"
    for data, status, message in [(b"not json", 0, "invalid JSON"), (b"", 1, "repository access")]:
        reply.write_text(json.dumps(dict(route=f"repos/{REPO}", body=list(data), status=status)))
        refuse(share, message)
    reply.unlink()
    run(neoc, "github", *share, "--create", "private", cwd=project)
    head = git(bare, "rev-parse", "main")
    refuse(["share", "--repo", "example/other"], "differs from origin")
    refuse(["publish", "0.1.0+local"], "build metadata")
    refuse(["publish", "0.1.0"], "commit an init")
    (project / "init.luau").write_text("return {}")
    git(project, "add", ".")
    git(project, "commit", "-m", "Add package entry")
    for metadata, message in [({"tag_name": TAG, "draft": True}, "draft"),
                              ({"tag_name": "v9.0.0", "draft": False}, "not been published")]:
        reply.write_text(json.dumps(dict(route=f"repos/{REPO}/releases/tags/{TAG}",
                                         body=list(json.dumps(metadata).encode()), status=0)))
        refuse(["publish", "0.1.0"], message)
    reply.unlink()
    (project / "Cargo.toml").write_text("[package]\nversion='0.1.0'\n")
    (project / "bench").mkdir()
    (project / "bench/kit.toml").write_text("[module]\n")
    git(project, "add", ".")
    git(project, "commit", "-m", "Prepare incomplete native metadata")
    refuse(["publish", "0.1.0"], "module.name")
    (project / "Cargo.toml").write_text("[package]\n")
    git(project, "commit", "-am", "Remove the native version")
    refuse(["publish", "0.1.0"], "Cargo.toml needs package.version")
    assert git(bare, "rev-parse", "main") == head
    assert not git(bare, "tag", "--list")
    print("the shared branch and release tags were preserved")


def journey(root, neoc, kind):
    bare = prepare_git_host(root, neoc)
    project = root / "greeting"
    native = kind == "native"
    run(neoc, "init", project, "--kind", "rust-lib" if native else "luau-lib")
    if native:
        # An unpublished test binary pins an unpublished revision. Resolve the same SDK via this checkout for offline Cargo.
        sdk = (ROOT / "crates/neoc-module").as_posix()
        cargo = project / "Cargo.toml"
        source = cargo.read_text().splitlines()
        cargo.write_text("\n".join(f'neoc-module = {{ path = "{sdk}" }}' if line.startswith("neoc-module =") else line for line in source)+"\n")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        # The host build populated Cargo's cache from this lock, including any locked yanked versions.
        # Cargo prunes the unrelated workspace crates and records the new package in the standalone lock.
        shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
        run("cargo", "tree", "--offline", cwd=project)
        os.environ["SDK_VERSION"] = run(neoc, "--version").decode().splitlines()[0].split()[1]
    git(project, "init", "--initial-branch=main")
    git(project, "config", "user.name", "Package author")
    git(project, "config", "user.email", "author@example.invalid")
    git(project, "add", ".")
    git(project, "commit", "-m", "Prepare greeting")
    if native:
        # An existing repository, as when created from the public module template.
        run("git", "init", "--bare", "--initial-branch=main", bare)
    args = [neoc, "github", "share", "--repo", REPO]
    if not native:
        args.extend(["--create", "public"])
    dirty = project / "untracked"
    dirty.write_text("uncommitted")
    assert b"clean" in run(*args, cwd=project, expect=False)
    dirty.unlink()
    run(*args, cwd=project)
    run(neoc, "github", "share", cwd=project)
    head = git(project, "rev-parse", "HEAD")
    assert git(bare, "rev-parse", "main") == head
    # Refusals must leave the author's checkout, index, remote branch and tags as they were.
    tracked = project / "README.md"
    readme = tracked.read_bytes()
    tracked.write_bytes(readme + b"\nwork in progress\n")
    for staged in (False, True):
        if staged:
            git(project, "add", "README.md")
        before = git(project, "status", "--porcelain")
        assert b"clean" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        assert git(project, "status", "--porcelain") == before
    tracked.write_bytes(readme)
    git(project, "add", "README.md")
    git(project, "switch", "--detach")
    run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
    git(project, "switch", "main")
    git(project, "switch", "-c", "unshared")
    git(project, "commit", "--allow-empty", "-m", "Unshared revision")
    assert b"share this commit" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
    git(project, "switch", "main")
    assert git(bare, "rev-parse", "main") == head and not git(bare, "tag", "--list")
    mismatch = run(neoc, "github", "publish", "0.2.0", cwd=project, expect=False)
    assert b"manifest version" in mismatch, mismatch
    assert not git(bare, "tag", "--list")
    (root / "draft").write_text("author's unreleased notes")
    refused = run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
    assert b"inspect the existing draft" in refused, refused
    assert (root / "draft").read_text() == "author's unreleased notes" and not (root / "release.json").exists()
    assert not git(bare, "tag", "--list"), "draft refusal must leave remote tags untouched"
    (root / "draft").unlink()
    reply = root / "api-response.json"
    reply.write_text(json.dumps(dict(route=f"repos/{REPO}/releases?per_page=100", body=[255], status=0)))
    assert b"invalid UTF-8" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
    assert not git(bare, "tag", "--list")
    reply.unlink()
    print("draft and Git refs preserved")
    run(neoc, "github", "publish", TAG[1:], cwd=project)
    release = (root / "release.json").read_bytes()
    if native:
        damaged = json.loads(release)
        damaged["assets"][0]["digest"] = "sha256:" + "0" * 64
        (root / "release.json").write_text(json.dumps(damaged))
        assert b"checksum" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        (root / "release.json").write_bytes(release)
        print("detected a changed release after a successful workflow")
        # A checksum asset must itself still match the bytes and MIME type recorded by GitHub.
        checksum = root / "runner/dist" / damaged["assets"][1]["name"]
        original = checksum.read_bytes()
        checksum.write_bytes(original + b"changed")
        assert b"verify release asset" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        # Even if GitHub's digest agrees with the downloaded bytes, a checksum must be UTF-8 text.
        malformed = b"\xff"
        checksum.write_bytes(malformed)
        metadata = json.loads(release)
        metadata["assets"][1].update(size=len(malformed), digest="sha256:" + hashlib.sha256(malformed).hexdigest())
        (root / "release.json").write_text(json.dumps(metadata))
        assert b"invalid UTF-8 in release asset" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        (root / "release.json").write_bytes(release)
        checksum.write_bytes(original)
        wrong_type = json.loads(release)
        wrong_type["assets"][-1]["content_type"] = "text/plain"
        (root / "release.json").write_text(json.dumps(wrong_type))
        assert b"application/json" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        (root / "release.json").write_bytes(release)
        (root / "still-running").touch()
        reply = root / "api-response.json"
        reply.write_text(json.dumps(dict(route=f"repos/{REPO}/actions/runs/12", body=list(b"{}"), status=0)))
        assert b"without a status" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        reply.unlink()
        (root / "still-running").unlink()
        (root / "failed-run").touch()
        assert b"release run 12 failed" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        (root / "failed-run").unlink()
        # Older workflow versions emitted archive/checksum pairs without a health record.
        legacy = json.loads(release)
        legacy["assets"] = [a for a in legacy["assets"] if a["name"] != "neoc-health-v1.json"]
        (root / "release.json").write_text(json.dumps(legacy))
        run(neoc, "github", "publish", TAG[1:], cwd=project)
        (root / "history-removed").touch()
        error = run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        assert b"missing uploaded asset neoc-health-v1.json" in error, error
        assert json.loads((root / "release.json").read_bytes()) == legacy
        assert git(bare, "rev-parse", TAG) == head
        (root / "release.json").write_bytes(release)
        print("verified a legacy release with retained workflow evidence")
    run(neoc, "github", "publish", TAG[1:], cwd=project)
    assert release == (root / "release.json").read_bytes()
    assert git(bare, "rev-parse", TAG) == head
    if native:
        damaged = json.loads(release)
        damaged["assets"][0]["digest"] = "sha256:" + "0" * 64
        (root / "release.json").write_text(json.dumps(damaged))
        assert b"checksum" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        path = root / "runner/dist/neoc-health-v1.json"
        health = path.read_bytes()
        for field in ("commit", "neoc", "abi"):
            broken = json.loads(health)
            if field == "commit":
                broken[field] = "0" * 40
            else:
                del broken[field]
            data = json.dumps(broken).encode()
            path.write_bytes(data)
            damaged = json.loads(release)
            damaged["assets"][-1].update(size=len(data), digest="sha256:" + hashlib.sha256(data).hexdigest())
            (root / "release.json").write_text(json.dumps(damaged))
            assert b"health" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        path.write_bytes(health)
        damaged = json.loads(release)
        damaged["assets"][0]["state"] = "new"
        (root / "release.json").write_text(json.dumps(damaged))
        assert b"missing uploaded asset" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
        (root / "release.json").write_bytes(release)
    git(project, "commit", "--allow-empty", "-m", "New revision")
    assert b"another commit" in run(neoc, "github", "publish", TAG[1:], cwd=project, expect=False)
    assert git(bare, "rev-parse", TAG) == head

    consumer = root / "customer"
    consumer.mkdir()
    with installer_host(root) as base:
        os.environ.update(NEOC_GITHUB_API_URL=base, NEOC_GITHUB_URL=base)
        run(neoc, "install", f"{REPO}@{TAG}", cwd=consumer)
    (consumer / "main.luau").write_text('print(require("@greeting").greet("customer"))')
    args = [neoc, "run", "--no-prompt"]
    if native:
        assert b"permission denied" in run(*args, "main.luau", cwd=consumer, expect=False)
        args.extend(["--allow", "greeting"])
    result = run(*args, "main.luau", cwd=consumer).decode().strip()
    assert result == "hello, customer", result
    print(result)
    if native:
        beta = "0.2.0-beta.1"
        cargo = project / "Cargo.toml"
        cargo.write_text(cargo.read_text().replace('version = "0.1.0"', f'version = "{beta}"'))
        workflow = project / ".github/workflows/release.yml"
        workflow.write_text("on: push\njobs:\n  release:\n    uses: flying-dice/neoc/.github/workflows/native-module-release.yml@v0.3.3\n")
        git(project, "commit", "-am", "Prepare candidate on the legacy workflow")
        run(neoc, "github", "share", cwd=project)
        os.environ["AUTHOR_RELEASE_TAG"] = f"v{beta}"
        error = run(neoc, "github", "publish", beta, cwd=project, expect=False)
        assert b"update" in error and b"prerelease" in error, error
        assert not git(bare, "tag", "--list", f"v{beta}")
        print("kept the beta tag off a stable-only workflow")
        workflow.write_text("jobs: [unterminated")
        git(project, "commit", "-am", "Commit an invalid release workflow")
        run(neoc, "github", "share", cwd=project)
        error = run(neoc, "github", "publish", beta, cwd=project, expect=False)
        assert b"could not read jobs" in error and not git(bare, "tag", "--list", f"v{beta}"), error
        # GitHub creates no push run for this caller. Only uses of the official workflow
        # can impose its old prerelease restriction, even alongside a malformed job reference.
        workflow.write_text("on: workflow_dispatch\njobs:\n"
                            "  local:\n    uses: ./.github/workflows/quality.yml\n"
                            "  misplaced_action:\n    uses: actions/checkout@v4\n"
                            "  build:\n    uses: example/other/.github/workflows/build.yml@v0.3.3\n"
                            "  release:\n    uses: flying-dice/neoc/.github/workflows/native-module-release.yml@v0.4.0\n")
        git(project, "commit", "-am", "Prepare candidate without an automatic release run")
        run(neoc, "github", "share", cwd=project)
        error = run(neoc, "github", "publish", beta, cwd=project, expect=False)
        assert f"no release.yml run found for v{beta}".encode() in error, error
        assert git(bare, "rev-parse", f"v{beta}") == git(project, "rev-parse", "HEAD")
        assert not (root / f"v{beta}.json").exists()
        assert (root / "release.json").read_bytes() == release and git(bare, "rev-parse", TAG) == head
        print("reported the missing tag workflow without publishing a release")
    if not native:
        beta = "0.2.0-beta.1"
        config = project / "loom.config.luau"
        config.write_text(config.read_text().replace('version = "0.1.0"', f'version = "{beta}"'))
        git(project, "commit", "-am", "Prepare prerelease")
        run(neoc, "github", "share", cwd=project)
        os.environ["AUTHOR_RELEASE_TAG"] = f"v{beta}"
        run(neoc, "github", "publish", beta, cwd=project)
        run(neoc, "github", "publish", beta, cwd=project)
        beta_file = root / f"v{beta}.json"
        metadata = json.loads(beta_file.read_text())
        assert metadata["prerelease"] and (root / "release.json").read_bytes() == release
        metadata["prerelease"] = False
        beta_file.write_text(json.dumps(metadata))
        assert b"prerelease" in run(neoc, "github", "publish", beta, cwd=project, expect=False)
        assert json.loads(beta_file.read_text()) == metadata
        print("published the beta as a prerelease")


if __name__ == "__main__":
    if sys.argv[1] == "gh":
        gh(sys.argv[2:])
    elif sys.argv[1] == "refusals":
        refusals(Path.cwd(), Path(sys.argv[2]).resolve())
    else:
        journey(Path.cwd(), Path(sys.argv[2]).resolve(), sys.argv[1])
