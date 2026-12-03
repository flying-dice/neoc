---
type: decision
decided_on: 2026-11-30
---

# Removing a recipe keeps its images

A recipe is a note about how to build an image, not the image. Removing a recipe never removes an image; removing an image never removes a recipe.

## Rationale

The two are different things with different risks: a recipe is a few lines of text, an image may be running something. Keeping them independent means neither mistake costs the other.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Build images from recipes](../stories/014-build-from-recipes.md)
- Story: [Remove and prune images](../stories/013-remove-and-prune-images.md)
