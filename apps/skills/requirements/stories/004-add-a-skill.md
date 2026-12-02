---
type: story
importance: "Must have"
---

# Add a skill or a file

As a person using VOS, I want to add a skill, or a file to a skill, so that agents can be given more.

## Acceptance criteria

- Add Skill opens a sheet with a Name and an optional Description; Add stays unavailable until the name is filled in.
- A name is accepted when it is at most 64 characters, starts with a letter or digit, and uses only letters, digits, `.`, `_` and `-`; otherwise the name is red and one sentence under the field says the rule and shows an example.
- A name already in use is refused in the same place, naming the clash.
- A description over 1,000 characters is refused in the same place.
- Adding a skill creates its SKILL.md (with the description saved safely as front matter when one was given), selects the skill and shows it.
- Add File opens a sheet with a Path; a path that is absolute, contains `..`, repeats another or is `SKILL.md` is refused beside the field with one sentence.
- Adding a file opens it straight in the editor.
- After adding a skill, a search or tag that would hide it is cleared, so the new skill is shown.

- A name or path longer than its field scrolls inside the field, and the sheet never widens.
- A sheet's rows only hold their fields: touching a row never highlights or selects it.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Save each file on its own](../decisions/006-save-each-file-on-its-own.md)
- Decision: [Only rows that act respond to a touch](../decisions/011-only-rows-that-act-respond-to-a-touch.md)
