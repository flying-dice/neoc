---
type: story
importance: "Must have"
---

# Delete a name

As the person who runs my home network, I want to delete a name, so that the server stops answering for a machine that has gone.

## Acceptance criteria

- The delete button is in the name's detail, in red. It reads Delete Name when the name has one address and Delete This Address when it has several, and removes that name and address only.
- No confirmation is asked before it. Afterwards a message names the name and address ("Deleted plex.home at fd00::12") and offers Undo, which stays for at least 7 seconds and also answers the Undo shortcut.
- Undo puts the record back and opens it; if the same name and address were added meanwhile, nothing is duplicated.
- After deleting, the detail closes and the list shows the remaining names.
- The detail says that an address is changed by deleting the name and adding it again.

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Decision: [The switch does not ask, and Delete offers Undo instead of asking](../decisions/009-the-switch-and-the-delete-button-do-not-ask.md)
- Decision: [An address is changed by deleting and adding](../decisions/010-an-address-is-changed-by-deleting-and-adding.md)
