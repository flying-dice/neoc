# Tuning a neoc module

Measure the Luau call your script actually makes. A benchmark of a Rust decoder alone misses the cost of passing the input into Rust and returning the result to Luau. For a parser, choose one representative document and a second input that takes a different path. Check the output on both.

From a checkout, the following commands establish how much the *same* binary varies on your machine. The build needs a clean checkout. Run one timing job at a time.

```sh
runner=crates/neoc/benchmarks/modules/run.luau
work=$(mktemp -d)
scripts/lute.sh run "$runner" build "$work/base"
scripts/lute.sh run "$runner" compare --module @neoc/base64 --baseline "$work/base" --candidate "$work/base" --out "$work/control.json"
```

If either input varies by more than 5%, investigate that first. Profile the baseline separately, change one suspected cost, and repeat with tracing off. The acceptance rule uses seven alternating pairs: at least 5% median time saved on the target, six faster pairs, and at most 5% slowdown on any guard. For process startup, average several operations per sample and apply the same limits to both builds.

[Journal: when a control is too noisy](log/2026-12-04-choose-the-unit-of-work.md) · [Full measurement commands](../../.agents/skills/tune-neoc-module/SKILL.md)
