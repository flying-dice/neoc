---
type: design
---

# Agent skills

## API proposal

A proposal for the surface agents use. Two public operations, both read-only. The window's own operations are private.

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `SkillSummary` | public | `name: string`, `description: string` (empty when none), `version: string` and `tags: string[]` (proposed, from front matter; empty when none) |
| `SkillFile` | public | `path: string` (relative, `/` separators), `text: string` |
| `Skill` | public | `name: string`, `text: string` (the SKILL.md), `files: SkillFile[]` |
| `StoredSkill` | private | `id`, `name`, `description`, `text`, `files` |

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_skills` | public | none | `{ skills: SkillSummary[] }`, sorted by name | no |
| `get_skill` | public | `{ name }` | `Skill` | no |
| `_skills` | private | none | `StoredSkill[]` | no |
| `_add_skill` | private | `{ name, text }` (creates SKILL.md) | `StoredSkill[]` | yes |
| `_rename_skill` | private | `{ skill, name }` | `StoredSkill[]` | yes |
| `_remove_skill` | private | `{ skill }` | `StoredSkill[]` | yes |
| `_save_file` | private | `{ skill, path, text }` (adds the file if new) | `StoredSkill[]` | yes |
| `_rename_file` | private | `{ skill, path, to }` | `StoredSkill[]` | yes |
| `_remove_file` | private | `{ skill, path }` (never `SKILL.md`) | `StoredSkill[]` | yes |

Each file operation changes one file, so two windows editing different files of one skill do not overwrite each other ([Save each file on its own](../decisions/006-save-each-file-on-its-own.md)). The window's earlier idea of replacing a skill's whole file set is dropped.

### Events

None proposed. The window reloads on the host's reconnect.

### Examples (proposals)

```json
// list_skills
{ "skills": [ { "name": "release-notes", "description": "Draft release notes from merged changes", "version": "0.9.2", "tags": ["writing", "engineering"] } ] }

// get_skill { "name": "release-notes" }
{ "name": "release-notes", "text": "---\ndescription: Draft release notes…\n---\n…", "files": [ { "path": "scripts/check.sh", "text": "#!/bin/sh\n…" } ] }

// get_skill { "name": "nope" }  -> error
"There is no skill named nope."
```

### Edge cases

- The description is read from the `description` in the SKILL.md front matter (plain, quoted, folded or literal). No front matter, or an unclosed one, gives an empty description.
- Front matter is optional and its `name` is not checked against the skill's name.
- Private operations are refused for agents; only the window may call them.
- A file operation on a skill or file that no longer exists fails with its own sentence ("There is no such skill.", "There is no such file.").
- Errors are plain sentences, not codes.

### Rationale

Listing is small so an agent can scan it; reading is by name so the agent fetches only what it needs. See [Keep agent access read-only](../decisions/001-keep-agent-access-read-only.md).

## Related

- Story: [List skills as an agent](../stories/009-list-skills-as-an-agent.md)
- Story: [Read a skill as an agent](../stories/010-read-a-skill-as-an-agent.md)
- Decision: [Keep agent access read-only](../decisions/001-keep-agent-access-read-only.md)
