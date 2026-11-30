---
type: story
importance: "Must have"
---

# Add an agent: choose the type first

As a person using VOS, I want to say where an agent runs before I fill anything in, so that I only see the fields that apply.

## Acceptance criteria

- Add Agent… (⌘N) opens a sheet with Remote, Container and Program, each with a one-sentence description, and a note that the type cannot be changed later.
- Choosing a type opens that type's form with its title (for example New Container Agent); Cancel in the picker creates nothing.
- Every form starts with Name and Picture; Save stays unavailable until the name and the type's required fields are filled (address for remote; image and command for container; command and work folder for program).
- A name of more than 80 characters is refused beside the field in one sentence; a blank name only keeps Save unavailable.
- A picture must be PNG, JPEG or WebP; any other type, such as SVG, is refused beside the field in one sentence.
- Saving closes the form and the agent appears in the sidebar.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Pick the type first, and keep it](../decisions/002-pick-the-type-first-and-keep-it.md)
- Decision: [Check the form as you go, and the world on Save](../decisions/007-check-the-form-as-you-go-and-the-world-on-save.md)
