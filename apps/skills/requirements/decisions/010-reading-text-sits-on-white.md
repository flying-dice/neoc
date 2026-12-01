---
type: decision
decided_on: 2026-12-01
---

# Reading text sits on white, the cards above it

The skill pane is on the primary (white) ground. Properties and Files are inset cards on it, filled with the secondary grey, and they come first in both tabs, so the long-form text (rendered or as source) is always the last thing and has the white ground to itself. The editor's text area is on the same ground.

## Rationale

Long text is read for a long time, and Apple's own reading and writing surfaces (Notes, Mail) put it on white; the grouped grey belongs to panes made of cards. The first design put the whole pane on the grouped grey, which made a skill's body look like another settings pane and gave the Source tab a grey slab. The Notebooks note made the same call.

Source has no card of its own: its line numbers and text sit directly on the white ground, in the same 16 point margin as the cards. The Files card comes before the text in Source as it does in Preview, so the order of the cards never changes between tabs.

## Related

- Stories: [Read a skill and its files](../stories/002-read-a-skill.md), [Edit a file in the editor](../stories/011-edit-a-file.md)
- Design: [Skills window](../designs/002-skills-window.md)
