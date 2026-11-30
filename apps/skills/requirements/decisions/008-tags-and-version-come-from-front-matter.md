---
type: decision
decided_on: 2026-11-30
---

# Tags and version come from front matter

A skill's tags and version are read from the `tags` and `version` lines of its SKILL.md front matter. Skills has no separate place to store them.

## Rationale

They travel with the skill wherever it is copied, an agent can read them in `get_skill`, and there is nothing to keep in step. The cost is that they are edited as text, so a malformed front matter shows no tags.

## Related

- Story: [Browse by tag](../stories/012-browse-by-tag.md)
- Story: [Browse skills](../stories/001-browse-skills.md)
