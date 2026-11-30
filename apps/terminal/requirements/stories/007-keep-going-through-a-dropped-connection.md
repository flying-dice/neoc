---
type: story
importance: "Must have"
---

# Keep going through a dropped connection

As a person on a flaky network, I want my session to survive a short connection loss, so that I do not lose my shell or my place.

## Acceptance criteria

- While the host does not answer, the bar says “The host isn’t answering. What you type is sent when the connection is back.” It has no button.
- Everything typed meanwhile, and the latest size, is held and sent in order when the connection is back: characters, Backspace, Ctrl chords and the key bar’s keys. A held Ctrl applies to the key typed after it.
- Keys typed while the shell is still starting are held in the same way.
- Output the shell produced meanwhile appears when the connection is back, for up to the last 384 KiB of it.
- The shell is not restarted, and the screen is not cleared.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Design: [Terminal sessions](../designs/001-terminal-sessions.md)
- Decision: [Hold what is typed while the connection is away](../decisions/008-hold-what-is-typed-while-away.md)
