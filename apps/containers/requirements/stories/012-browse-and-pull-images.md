---
type: story
importance: "Must have"
---

# Browse and pull images

As a person running Docker, I want to see the images on the host and pull another, so that I can get what I need to run.

## Acceptance criteria

- Images lists each image with its name (or “Dangling image”), size, age and how many containers use it.
- A pull field takes an image reference; an empty or invalid reference is refused beside the field with one sentence.
- A pull shows a progress meter with the percentage and the image name, and the Pull button is unavailable meanwhile.
- A pull Docker refuses (no access, no such image) shows Docker’s words in the banner.
- An image’s inspector has New Container (the form opens with the image filled in) and Remove.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Read everything live; keep only recipes](../decisions/006-read-everything-live.md)
