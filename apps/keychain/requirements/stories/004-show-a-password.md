---
type: story
importance: "Must have"
---

# Show a password

As a person using VOS, I want to see an item's password only when I ask, so that it is not on screen otherwise.

## Acceptance criteria

- An item's detail shows its password as dots with a Show button; nothing reads the password before Show is pressed.
- While the keychain answers, a spinner and "Asking the keychain…" replace the dots, because the machine may prompt the person to allow it.
- Once shown, the password is selectable monospace text that wraps on any character, and the button reads Hide.
- Hide, choosing another item, going back to the list, a search that hides the open item, and closing the window each forget the password again.
- A keychain answer that arrives after any of those is discarded and shows nothing; a second Show makes the first answer stale.
- A refusal is one red sentence in the password section with a next step: locked or refused ("Unlock it, then press Show."), item no longer there ("Delete it here, then add it again if you still need it."), or a secret that is not text. It is announced to a screen reader.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
- Decision: [Reveal only on request](../decisions/004-reveal-only-on-request.md)
