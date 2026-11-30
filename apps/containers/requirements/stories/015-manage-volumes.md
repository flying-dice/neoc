---
type: story
importance: "Should have"
---

# Manage volumes

As a person keeping data, I want to see, create and remove volumes, so that I know what holds my data.

## Acceptance criteria

- Volumes lists each volume with its driver, creation date and how many containers use it.
- The inspector shows the data location and the containers using it.
- New Volume takes an optional name, a driver and labels; with no name Docker makes one up.
- Remove… asks first and says the data is deleted; a volume in use is refused, naming the containers.
- Remove Unused Volumes… asks first, lists which will go, and afterwards says how many were removed.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Destructive actions ask once](../decisions/004-confirm-destructive-actions-once.md)
