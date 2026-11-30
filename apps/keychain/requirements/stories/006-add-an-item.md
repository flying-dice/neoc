---
type: story
importance: "Must have"
---

# Add an item

As a person using VOS, I want to keep a new password, so that this machine remembers it for me.

## Acceptance criteria

- Add Item opens a sheet with Service, Account and Password; the password field is masked.
- Add is unavailable until service and account are both non-blank; the password may be left empty ([Add an item the keychain has](007-adopt-an-existing-item.md)).
- Service and account of 200 characters and a password of 4,000 are accepted; one more is refused with one sentence under the fields ("Use 200 characters or fewer for the service."). Characters are what a person sees (an emoji is one), service and account are counted after trimming, and the password as typed.
- An item whose trimmed service and account match one in the list is refused under the fields with "This item is here already.".
- A password the keychain already holds for that service and account is never replaced; the sentence says so and the typed text stays.
- A new item is selected and shown with its password hidden; a search or account filter that would hide it is cleared.
- While the keychain answers, Add is replaced by a spinner and the sheet cannot be used, including Cancel; on a refusal the fields come back with their text.
- Typing after a refusal clears the sentence.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
- Decision: [Never overwrite a password](../decisions/002-never-overwrite-a-password.md)
- Decision: [No editing: delete and add again](../decisions/005-no-editing-delete-and-add-again.md)
