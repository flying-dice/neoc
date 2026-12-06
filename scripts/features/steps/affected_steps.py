"""Steps for scripts/features/affected.feature. The selector is a black box: it is run as CI runs it, in a Git
repository, and only its JSON output is read."""

import json
import os
import subprocess
import sys

from behave import given, then, when

SELECTOR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "affected.py"))
GIT = ["git", "-c", "user.name=spec", "-c", "user.email=spec@example.invalid", "-c", "commit.gpgsign=false"]


def git(context, *args):
    return subprocess.run([*GIT, *args], cwd=context.repo, check=True, capture_output=True, text=True).stdout.strip()


def write(context, path, text):
    full = os.path.join(context.repo, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w") as f:
        f.write(text)


def commit(context, message):
    git(context, "add", "-A")
    git(context, "commit", "-q", "--allow-empty", "-m", message)
    return git(context, "rev-parse", "HEAD")


def write_workspace(context):
    members = sorted(context.crates)
    write(context, "Cargo.toml", "[workspace]\nresolver = \"2\"\nmembers = [%s]\n" % ", ".join(f'"crates/{m}"' for m in members))
    for name in members:
        deps = "".join(f'{d} = {{ path = "../{d}" }}\n' for d in context.deps.get(name, []))
        write(context, f"crates/{name}/Cargo.toml", f'[package]\nname = "{name}"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\n{deps}')
        if not os.path.exists(os.path.join(context.repo, f"crates/{name}/src/lib.rs")):
            write(context, f"crates/{name}/src/lib.rs", "")


def select(context, base):
    out = subprocess.run(
        [sys.executable, SELECTOR, "--base", base, "--head", "HEAD"], cwd=context.repo, capture_output=True, text=True
    )
    assert out.returncode == 0, out.stderr
    context.result = json.loads(out.stdout)


def ensure_selected(context):
    if context.result is None:
        select(context, context.base)


@given("a workspace with the crates {names}")
def workspace(context, names):
    context.crates = [n.strip() for n in names.replace(" and ", ",").split(",") if n.strip()]
    git(context, "init", "-q")
    write_workspace(context)


@given("{crate} depends on {dep}")
def depends(context, crate, dep):
    context.deps.setdefault(crate, []).append(dep)
    write_workspace(context)


@given("the base commit is made")
@given("the base commit is made again")
def base(context):
    write(context, "spec/neocloud/test_examples.py",
          '"""bundles examples/text_utils into neocloud-demo, serves fast_hash"""\n')
    for path in ("examples/text_utils/main.luau", "examples/fast_hash/main.luau", "examples/hash-tool/main.luau",
                 "crates/neoc-module/tests/fixture/src/lib.rs", "README.md", "crates/neoc/README.md", "crates/neoc/docs/guide.md", "crates/neoc/templates/app/README.md",
                 "crates/neoc/src/extra.rs", "crates/neoc-vm-core/src/extra.rs", "crates/neocloud/requirements/stories/001-serve.md",
                 "crates/neoc/requirements/stories/001-run.md", "Cargo.lock"):
        if not os.path.exists(os.path.join(context.repo, path)):
            write(context, path, "base\n")
    context.base = commit(context, "base")


@given('"{path}" embeds "{target}" with include_str!')
def embeds(context, path, target):
    write(context, path, f'pub const TEXT: &str = include_str!("{target}");\n')


@when('I change "{path}"')
def change(context, path):
    write(context, path, f"changed {os.urandom(4).hex()}\n")
    commit(context, f"change {path}")


@when('I delete "{path}"')
def delete(context, path):
    os.remove(os.path.join(context.repo, path))
    commit(context, f"delete {path}")


@when('I rename "{old}" to "{new}"')
def rename(context, old, new):
    os.makedirs(os.path.dirname(os.path.join(context.repo, new)), exist_ok=True)
    git(context, "mv", old, new)
    commit(context, f"rename {old}")


@when('I run the selector with the base "{base}"')
def run_with_base(context, base):
    select(context, base)


@then('the packages are "{names}"')
def packages(context, names):
    ensure_selected(context)
    assert context.result["packages"] == [n.strip() for n in names.split(",")], context.result["packages"]


@then("no package is selected")
def no_packages(context):
    ensure_selected(context)
    assert context.result["packages"] == [], context.result["packages"]


@then("the change is documentation only")
def docs_only(context):
    ensure_selected(context)
    assert context.result["docs_only"] is True, context.result


@then("the change is not documentation only")
def not_docs_only(context):
    ensure_selected(context)
    assert context.result["docs_only"] is False, context.result


@then("the {suite} spec runs")
def spec_runs(context, suite):
    ensure_selected(context)
    assert context.result[f"spec_{suite}"] is True, context.result


@then("the {suite} spec does not run")
def spec_skipped(context, suite):
    ensure_selected(context)
    assert context.result[f"spec_{suite}"] is False, context.result


@then("the bench is selected")
def bench(context):
    ensure_selected(context)
    assert context.result["bench"] is True, context.result


@then('everything runs because "{reason}"')
def everything(context, reason):
    ensure_selected(context)
    assert context.result["full"] is True and reason in context.result["reason"], context.result
    assert context.result["cargo_args"] == "--workspace", context.result
