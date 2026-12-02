---
type: story
importance: "Must have"
---

# Rename a skill or a file, and remove a file

As a person using VOS, I want to rename things and remove files I no longer need, so that a skill stays tidy.

## Acceptance criteria

- Rename Skill and Rename File open the same sheets as adding, with the current value filled in; keeping the current value is valid.
- Renaming onto another skill's name, or another file's path, is refused with one sentence.
- Delete File confirms with an alert naming the file; afterwards the file is gone from the list, and SKILL.md is shown beside the list where there is room.
- SKILL.md can be edited but never renamed or deleted.
- Agents given the skill earlier keep their copy; only later requests see the change.
- The rename sheets' rows only hold their fields: touching a row never highlights or selects it.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Agents keep the copy they were given](../decisions/002-agents-keep-the-copy-they-were-given.md)
- Decision: [Only rows that act respond to a touch](../decisions/011-only-rows-that-act-respond-to-a-touch.md)
