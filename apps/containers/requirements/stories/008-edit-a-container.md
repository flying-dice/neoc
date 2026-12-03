---
type: story
importance: "Should have"
---

# Edit a container

As a person who got a setting wrong, I want to change a container’s settings, so that I do not start again from nothing.

## Acceptance criteria

- Edit opens the same form, filled from the container, with its own name and Save instead of Create.
- The footer says that saving removes the container and makes it again, and that anything it saved outside a volume or a mounted folder is lost.
- Choosing Save first asks “Recreate “<name>”?” and repeats that warning; Cancel returns to the form.
- The container keeps its name and its stack, and is started again when it was running (Start After Saving).
- If the new container cannot be made, the old one is put back as it was and Docker’s words are shown.
- A setting the form cannot show (a container on several networks, for example) is named in the footer before saving, so it is not lost silently. This is an open question in the index.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Edit recreates the container, and says what that costs](../decisions/003-edit-recreates-and-warns.md)
