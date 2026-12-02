---
type: story
importance: "Should have"
---

# Change an app's source

As an operator, I want to change an app's host, repository or token, so that I can move a repository without reinstalling.

## Acceptance criteria

- Saving without a token keeps the stored one; changing the host requires the token again.
- A token never follows an app to another host.
- The change is checked as on add and the live revision is untouched.
- Remove token deletes the stored token; removing the app from the catalog stops following releases and keeps the app running.

**Status today:** criteria 1, 2, 3, 4 met.

Evidence from the code: (1) the token is kept when the host kind and API are unchanged, so another repository on the same host keeps it. (4) removing also deletes the app's release records and its webhook secret: adding it again makes a new webhook URL.

## Related

- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
