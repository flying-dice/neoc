---
type: story
importance: "Must have"
---

# Decide at a permission prompt

As a product engineer at a terminal, I want neoc to ask me when a script requires a module I have not allowed, so that I can run a new script and decide with the module and the call site in front of me.

## Acceptance criteria

- When stdin and stderr are both terminals and an unallowed module is first required, the script pauses and the prompt (written to stderr) names the module, the file and line of the `require`, and the source line when it can be read.
- Answering `n`, `no` or pressing Enter refuses: the `require` raises an error that says it was denied and how to allow the module. End of input also refuses.
- Answering `o` (allow once) lets the module load for the rest of this run from any call site, and the next run asks again.
- Answering `a` (allow always) lets the module load and adds it to the place that remembers it (`neoc.json`, or the per-user trust store for an archive), so the next run does not ask. If that file cannot be written, neoc warns and allows the module for this run only.
- Any other answer asks again. Answers are case-insensitive, and the words `once` and `always` work as well as the letters.
- A module is asked about at most once per run; a refusal also holds for the rest of the run.
- `neoc run -e` asks in the same way, with the call site `<eval>:1`.
- The prompt names the file an `a` answer will write (relative to the working directory when it is inside it).
- A script that reads standard input itself still receives everything typed after the answer: neoc reads the answer a byte at a time and keeps nothing back.

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8, 9. Criterion 9 is inferred from the code and has no test; the failed-write warning in 4 is also inferred.

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Design: [neoc.json and the per-user trust store](../designs/002-neoc-json-and-trust-store.md)
