---
type: decision
decided_on: 2026-12-02
---

# Ask at the first require, showing the call site

When a script requires an unallowed module and there is a terminal, neoc asks, showing the module and the call site, with three answers: no, allow once, allow always. Without a terminal, or with `--no-prompt`, the module is refused with the call site and the fixes. The flags are `--allow <module>` and `-A`.

## Rationale

Deciding at the point of use shows the person why the module is wanted. Refusing without a terminal keeps CI deterministic: nothing ever waits for an answer nobody can give.

## Related

- Story: [Decide at a permission prompt](../stories/002-decide-at-a-permission-prompt.md)
- Story: [Grant modules with flags](../stories/003-grant-modules-with-flags.md)
- Story: [Be refused clearly when there is nobody to ask](../stories/004-refuse-clearly-without-a-terminal.md)
- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
