## What and why

<!-- The change, the requirement it serves (story, criterion, decision) and anything a reviewer should look at first. -->

## Ran locally

<!--
Paste the output of
  scripts/lute.sh run scripts/ci.luau --receipt-markdown target/ci/receipt.json [the Windows host's target/ci/receipt-test.json]
after `tooling/ci/run.sh scripts/ci.luau --affected` (AGENTS.md, "Before you push: run CI locally"). It names the commit,
each step passed, failed or skipped with its reason, and what could not run here. Add anything else that could not run,
and why.
-->

Commit `<sha>`: <passed | failed>.

| Job | Step | Result |
| --- | --- | --- |

Not run here (why):

- 

Independent review (`codex review --base origin/main -c model=gpt-6.2-sol -c review_model=gpt-6.2-sol -c model_reasoning_effort=high`,
on the pushed commit): rounds run, the P0 to P2 findings fixed, and each one not fixed with the reason.

- 
