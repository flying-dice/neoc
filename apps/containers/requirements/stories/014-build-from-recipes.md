---
type: story
importance: "Should have"
---

# Build images from recipes

As a person who builds their own images, I want to keep an image name with its Dockerfile and build it again, so that I can rebuild without hunting for the file.

## Acceptance criteria

- A recipe is an image name and a Dockerfile; Add, Edit, Build and Remove are in the Images list and the recipe’s inspector.
- The name must be valid and not used by another recipe; the Dockerfile must not be blank. A blank field only keeps Add unavailable; an invalid or duplicate name is red with one sentence.
- Building shows a live log and a status; one build per recipe runs at a time.
- A successful build moves the name to the new image; the previous image stays, unnamed.
- A failed build shows Docker’s words and moves nothing.
- Removing a recipe asks first and keeps every image it built.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Removing a recipe keeps its images](../decisions/007-removing-a-recipe-keeps-its-images.md)
- Decision: [Destructive actions ask once](../decisions/004-confirm-destructive-actions-once.md)
