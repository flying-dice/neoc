---
type: story
importance: "Must have"
---

# Browse items

As a person using VOS, I want to see the passwords this machine keeps for me as a list of what each is for, so that I can find the one I need.

## Acceptance criteria

- The list shows one row per item with its service as the heading and its account beneath.
- Rows are sorted by service, then account, ignoring case and treating digit runs as numbers.
- A summary above the list reads "1 item" or "N items".
- The list shows service and account only; no password is shown or fetched until the person asks ([Show a password](004-show-a-password.md)).
- With no items the list is replaced by one empty state with an Add Item button; the summary is not shown.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
- Decision: [The list holds service and account only](../decisions/003-the-list-holds-service-and-account-only.md)
