"""behave hooks: every scenario gets its own temporary Git repository, removed afterwards."""

import shutil
import tempfile


def before_scenario(context, scenario):
    context.repo = tempfile.mkdtemp(prefix="scripts-spec-")
    context.result = None
    context.deps = {}
    # lockfiles.feature: the workspace's crates and versions, and each outside project's path dependencies
    context.workspace = {}
    context.projects = {}


def after_scenario(context, scenario):
    shutil.rmtree(context.repo, ignore_errors=True)
