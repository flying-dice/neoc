---
type: story
importance: "Must have"
---

# Browse skills

As a person using VOS, I want to see every skill agents can be given with enough detail to tell them apart, so that I can pick the right one without opening each.

## Acceptance criteria

- The list shows each skill in name order as a row with a coloured tile, its name, its version when it has one, its tags and how many other files it has (or "No files"), and the first two lines of its description.
- The open skill stays highlighted in the list, and its Library entry stays highlighted beside it.
- The count above the list says how many skills it shows.
- A skill name too long for its row is cut with an ellipsis (the full name is in Properties), a tag too long for the row is cut to it, and the list never scrolls or scales sideways at any width down to 360.
- With no skills, the window explains what skills are and offers Add Skill.
- The list reloads without action when the app reconnects to the host.
- A Library row and a skill row light up under a finger, since each opens something; the light waits for the finger to rest briefly, so a scroll never flashes the row it starts on.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Library, skills and skill: three columns that collapse to a stack](../decisions/005-three-columns-that-collapse-to-a-stack.md)
- Decision: [Only rows that act respond to a touch](../decisions/011-only-rows-that-act-respond-to-a-touch.md)
