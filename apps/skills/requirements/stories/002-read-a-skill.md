---
type: story
importance: "Must have"
---

# Read a skill and its files

As a person using VOS, I want to read a skill the way an agent will receive it, rendered or as source, so that I can check it without risking a change.

## Acceptance criteria

- Choosing a skill shows its Properties (name, description in full, version, tags as chips, and any other front matter), its SKILL.md rendered, and a list of its other files.
- A Preview and Source switch shows the rendered Markdown or the exact text with line numbers; a wrapped line keeps its number beside its first line.
- Choosing a file in the skill's list shows that file, with a back button named for the skill (or just Back where the name does not fit); a Markdown file has Preview and Source, any other file shows source.
- A SKILL.md with no front matter says so and explains where a description would go.
- Nothing in the reading view can be typed into.
- Choosing a skill or a file never loses the place in the list it came from.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Separate reading from editing](../decisions/004-separate-reading-from-editing.md)
