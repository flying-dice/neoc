"""Steps for scripts/features/lockfiles.feature. The script is a black box: it is run as CI runs it, against a Git
repository it is pointed at with --root, and only its exit status and what it printed are read. The projects depend on
workspace crates by path alone, so cargo resolves them without the network."""

import os
import re
import subprocess
import sys

from behave import given, then, when

SCRIPT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "lockfiles.py"))


def write(context, path, text):
    full = os.path.join(context.repo, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w", encoding="utf-8") as f:
        f.write(text)


def track(context):
    subprocess.run(["git", "add", "-A"], cwd=context.repo, check=True, capture_output=True)


def write_workspace(context):
    members = ", ".join(f'"crates/{name}"' for name in sorted(context.workspace))
    write(context, "Cargo.toml", f'[workspace]\nresolver = "2"\nmembers = [{members}]\n')
    for name, version in context.workspace.items():
        write(context, f"crates/{name}/Cargo.toml",
              f'[package]\nname = "{name}"\nversion = "{version}"\nedition = "2021"\n')
        write(context, f"crates/{name}/src/lib.rs", "")
    track(context)


def write_project(context, project):
    depth = "../" * len(project.split("/"))
    deps = "".join(f'{d} = {{ path = "{depth}crates/{d}" }}\n' for d in context.projects[project])
    name = project.replace("/", "-")
    # a [workspace] of its own: the project is outside the repository's workspace, as the real ones are
    write(context, f"{project}/Cargo.toml",
          f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n{deps}\n[workspace]\n')
    write(context, f"{project}/src/lib.rs", "")
    track(context)


def run(context, *args):
    context.run = subprocess.run([sys.executable, SCRIPT, *args, "--root", context.repo],
                                 capture_output=True, text=True)


@given("a workspace whose crate {name} is at version {version}")
@given("a workspace crate {name} at version {version}")
def workspace_crate(context, name, version):
    if not os.path.isdir(os.path.join(context.repo, ".git")):
        subprocess.run(["git", "init", "-q", context.repo], check=True)
    context.workspace[name] = version
    write_workspace(context)


@given('a project "{project}" outside the workspace with a path dependency on {dep}')
def project_depending_on(context, project, dep):
    context.projects[project] = [dep]
    write_project(context, project)


@given('a project "{project}" outside the workspace with no path dependency')
def standalone_project(context, project):
    context.projects[project] = []
    write_project(context, project)


@given('the project "{project}" has a current lockfile')
def current_lockfile(context, project):
    subprocess.run(["cargo", "generate-lockfile", "--offline", "--manifest-path",
                    os.path.join(context.repo, project, "Cargo.toml")], check=True, capture_output=True)
    track(context)


@given('the lockfile of "{project}" records {name} at version {version}')
def stale_lockfile(context, project, name, version):
    path = os.path.join(context.repo, project, "Cargo.lock")
    with open(path, encoding="utf-8") as f:
        text = f.read()
    text, count = re.subn(rf'(name = "{re.escape(name)}"\nversion = )"[^"]*"', rf'\1"{version}"', text)
    assert count == 1, f"{name} is not in {path}"
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)


@given('the project "{project}" also takes a path dependency on {dep}, without updating its lockfile')
def new_dependency(context, project, dep):
    context.projects[project].append(dep)
    write_project(context, project)


@when("I run the lockfile check")
def check(context):
    run(context, "check")


@when("I list the lockfile projects")
def list_projects(context):
    run(context, "list")


@then("it passes")
def passes(context):
    assert context.run.returncode == 0, context.run.stdout + context.run.stderr


@then("it fails")
def fails(context):
    assert context.run.returncode != 0, context.run.stdout + context.run.stderr


@then('it reports "{text}"')
def reports(context, text):
    output = context.run.stdout + context.run.stderr
    assert text in output, output


@then('the projects are "{projects}"')
def projects_are(context, projects):
    assert context.run.returncode == 0, context.run.stderr
    assert context.run.stdout.split() == [p.strip() for p in projects.split(",")], context.run.stdout
