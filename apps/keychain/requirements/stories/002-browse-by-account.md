---
type: story
importance: "Should have"
---

# Browse by account

As a person with several accounts, I want to see the items of one account, so that I can check what one login is used for.

## Acceptance criteria

- The Library lists All Items and then each account in use with a count of its items.
- Choosing an account narrows the list to its items; the title is the account.
- Choosing an account that does not contain the open item closes that item.
- Deleting or adding items updates the counts; an account with no items left disappears and the Library returns to All Items if it was chosen.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
- Decision: [Group by account in the sidebar](../decisions/009-group-by-account-in-the-sidebar.md)
- Decision: [Library, items and item: three columns that collapse to a stack](../decisions/006-three-columns-that-collapse-to-a-stack.md)
