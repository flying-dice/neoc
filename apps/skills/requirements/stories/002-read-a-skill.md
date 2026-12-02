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
- The skill's text, rendered or as source, sits on the white reading ground below the Properties and Files cards, which come first in both tabs.
- Long unbroken text (a long word, path or URL) in Properties, the rendered text or the source wraps within the screen; in Preview a code block or table wider than the screen scrolls sideways inside its own box (in Source every line wraps and keeps its number); a long file name is cut in the middle with an ellipsis and a long tag is cut with an ellipsis, with the full text one step away in Properties or the file. At any width down to 360 the page itself never scrolls or scales sideways, and pinch zoom still works.
- Choosing a skill or a file never loses the place in the list it came from.
- Only rows that act light up under a finger: a file row and Add File do; the Properties rows, the Preview and Source row and the skill's text do not.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Separate reading from editing](../decisions/004-separate-reading-from-editing.md)
- Decision: [Only rows that act respond to a touch](../decisions/011-only-rows-that-act-respond-to-a-touch.md)
