---
type: story
importance: "Must have"
---

# Recover from a failure

As a person using VOS, I want to know why the keychain is not usable and what to do, so that I am never left with a blank window.

## Acceptance criteria

- While opening, the window says "Opening the keychain" with a spinner.
- A machine with no usable keychain gets an empty state headed "No Keychain" that says why; it is an answer, not an error banner.
- A call that did not get through shows a banner with Retry above whatever is on screen.
- A refusal (duplicate, locked, gone) appears next to what it is about, never in the banner.
- After a failure nothing the person typed is lost.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
