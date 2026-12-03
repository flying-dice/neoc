---
type: decision
decided_on: 2026-11-30
---

# Edit recreates the container, and says what that costs

Editing a container removes it and makes it again with the same name. The form says so in its footer, and Save asks for a second confirmation that repeats the cost: anything the container saved outside a volume or a mounted folder is lost. If the new container cannot be made, the old one is restored.

## Rationale

The recreation is made safe by order: the new container is made and started first under a temporary name, and only when it is running is the old one removed and the new one renamed; if any step fails the new one is removed and the old one is left as it was. (A proposal, **Judgement**: the prototype only simulates this.)

Docker cannot change most of a container’s settings in place, so recreating is honest. The loss is real and invisible, so it is said twice, in plain words, once where the person is reading and once at the moment of no return. A preview of what would be lost is not possible without looking inside the container, so it is an open question rather than a promise.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Edit a container](../stories/008-edit-a-container.md)
- Story: [Duplicate a container](../stories/009-duplicate-a-container.md)
