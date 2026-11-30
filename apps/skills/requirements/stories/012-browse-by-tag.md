---
type: story
importance: "Should have"
---

# Browse by tag

As a person with many skills, I want to see the tags in use and choose one, so that I can look at a group of related skills.

## Acceptance criteria

- The sidebar lists All Skills and each tag found in any skill's front matter `tags`, in name order, each with the number of skills that carry it.
- Choosing a tag shows only the skills with that tag, and the list's title becomes the tag.
- A tag is listed only while at least one skill carries it; with no tags in use the Tags group is not shown.
- Searching narrows within the chosen tag.
- Choosing a tag that the open skill does not carry closes that skill, so nothing is open outside the list.
- When the last skill carrying the chosen tag is deleted or loses it, the window returns to All Skills.
- Tags are read from a flow list (`[a, b]`), a block list, or a comma-separated line, ignoring quotes and capital letters.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Tags and version come from front matter](../decisions/008-tags-and-version-come-from-front-matter.md)
