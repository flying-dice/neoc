---
type: story
importance: "Must have"
---

# Delete an item

As a person retiring a login, I want to delete an item and its password, so that the machine no longer keeps it.

## Acceptance criteria

- Delete Item is a red row in the item's detail and an item in its More menu; both open a confirmation.
- The alert is titled with the service, says the password of the account is deleted from this machine's keychain for every program that uses it, and offers Cancel (leading) and Delete (trailing, red).
- Confirming removes the item from the keychain and the list, forgets any shown password, and returns to the list.
- While the keychain answers, the Delete Item row becomes "Deleting…" with a spinner and cannot be used again.
- A refused delete keeps the item and shows one red sentence under the Delete Item row.
- Cancelling deletes nothing.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
- Decision: [Delete removes the password itself](../decisions/008-delete-removes-the-password-itself.md)
