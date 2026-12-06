"""behave hooks: every scenario gets its own temporary Git repository, removed afterwards."""

import shutil
import tempfile


def before_scenario(context, scenario):
    context.repo = tempfile.mkdtemp(prefix="affected-spec-")
    context.result = None
    context.deps = {}


def after_scenario(context, scenario):
    shutil.rmtree(context.repo, ignore_errors=True)
