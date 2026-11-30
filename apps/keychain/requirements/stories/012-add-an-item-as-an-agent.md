---
type: story
importance: "Must have"
---

# Add an item as an agent

As an agent that was given a credential to keep, I want to store it in the person's keychain, so that they have it without typing it.

## Acceptance criteria

- Add takes service, account and a password (1 to 4,000 characters); service and account are at most 200.
- The result echoes service and account as given and never the password.
- The item appears in an open window without reopening it, and the person can show its password there.
- An item that is in the list, or a password the keychain already holds, is refused with a sentence that tells the agent what to do ("Ask the person to add it in Keychain."); limits and blank fields use the same sentences the person sees; nothing is overwritten.
- An agent cannot read a password, delete an item, or adopt an existing one.

## Related

- Design: [Agent keychain](../designs/001-agent-keychain.md)
- Decision: [Agents add but never read or delete](../decisions/001-agents-add-but-never-read-or-delete.md)
- Decision: [Never overwrite a password](../decisions/002-never-overwrite-a-password.md)
