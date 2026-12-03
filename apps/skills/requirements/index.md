---
type: requirements-index
status: "DRAFT"
---

# Skills product requirements

Skills is where people browse by group, read, write and maintain the skills agents are given, and where agents list and read them.

## Objective

Let a person trust what an agent will be told, and change it safely. Let an agent find and read the right skill.

## Context

A skill is a named bundle: one `SKILL.md` plus any number of other text files at relative paths. Its description comes from the front matter of `SKILL.md`. People use the Skills window; agents use two read-only operations.

Grounded in the user's brief (people browse, read, author and edit; agents also use skills) and a read of the current app, done at the user's request. Where a story differs from today's behaviour it is called out in the decision or open question.

## Stories

- [Browse skills](stories/001-browse-skills.md)
- [Read a skill and its files](stories/002-read-a-skill.md)
- [Find a skill](stories/003-find-a-skill.md)
- [Add a skill or a file](stories/004-add-a-skill.md)
- [Rename a skill or a file, and remove a file](stories/005-edit-a-skill.md)
- [Keep or discard unsaved changes](stories/006-keep-or-discard-changes.md)
- [Delete a skill](stories/007-delete-a-skill.md)
- [Recover from a failure](stories/008-recover-from-a-failure.md)
- [List skills as an agent](stories/009-list-skills-as-an-agent.md)
- [Read a skill as an agent](stories/010-read-a-skill-as-an-agent.md)
- [Edit a file in the editor](stories/011-edit-a-file.md)
- [Browse by tag](stories/012-browse-by-tag.md)
- [Copy a skill's text](stories/013-copy-skill-text.md)

## Designs

- [Agent skills](designs/001-agent-skills.md) (API proposal)
- [Skills window](designs/002-skills-window.md) (UI; UIKit reference app on iOS 18 in [prototype/uikit](prototype/uikit/))

## Decisions

- [Keep agent access read-only](decisions/001-keep-agent-access-read-only.md)
- [Agents keep the copy they were given](decisions/002-agents-keep-the-copy-they-were-given.md)
- [Save explicitly](decisions/003-save-explicitly.md)
- [Separate reading from editing](decisions/004-separate-reading-from-editing.md)
- [Library, skills and skill: three columns that collapse to a stack](decisions/005-three-columns-that-collapse-to-a-stack.md)
- [Save each file on its own](decisions/006-save-each-file-on-its-own.md)
- [Open wide by default](decisions/007-open-wide-by-default.md)
- [Tags and version come from front matter](decisions/008-tags-and-version-come-from-front-matter.md)
- [Long content stays inside its box](decisions/009-long-content-stays-inside-its-box.md)
- [Reading text sits on white, the cards above it](decisions/010-reading-text-sits-on-white.md)
- [Only rows that act respond to a touch](decisions/011-only-rows-that-act-respond-to-a-touch.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. Screen reader users hear each skill's name and description, field errors, and the result of save and delete.
- **Responsive layout.** Three columns from 900 points wide, two with a sidebar button from 700, a stack of full-width columns below that. Every function stays available at every width, down to 360 by 420.
- **Reliability.** A refused or failed save never loses what was typed. Skills persist across closing and reopening the window.
- **Limits.** Name at most 64 characters; SKILL.md and each file at most 200,000 characters; file paths at most 500. Each limit is enforced identically when a person saves, whatever the entry point.
- **Content.** Files are text only.
- **No sideways overflow.** At every supported width, down to 360 by 420, the page never scrolls or scales sideways, whatever a skill contains, and pinch zoom stays available. Long unbroken text (a long word, path or URL) wraps within its box wherever it must; a name in a row, the title or a chip is cut with an ellipsis, and its full text is in Properties; a code block or table wider than the screen scrolls sideways inside its own box and does not move the page. See [Long content stays inside its box](decisions/009-long-content-stays-inside-its-box.md).
- **Reading ground.** The text of a skill, rendered or as source, and the editor's text sit on the primary (white) ground; Properties and Files are cards on it. See [Reading text sits on white](decisions/010-reading-text-sits-on-white.md).

## Out of Scope

- Binary files, import and export, duplicating, and reordering skills.
- Agents adding, changing or removing skills.
- Version history and merging edits from several windows.

## Open questions

- Should a skill's front matter be required, or its `name` checked against the skill's name?
- Should the window warn when another window changed or removed a skill since it was loaded, instead of last write wins?
- Is name uniqueness case-sensitive (`Notes` and `notes`)?
- Should the first-load failure retry automatically, beyond the Try Again button?
- How should the description be shown when it is very long?
- Are the limits in the Non-functional requirements right for real skills?
- How should a 64-character skill name read in the sidebar and the content column title? See [Known limits](designs/002-skills-window.md#known-limits-and-decisions-needed).
- Should Markdown get a formatting bar (bold, italic, headings, lists) above the keyboard, or is plain writing enough? See [Known limits](designs/002-skills-window.md#known-limits-and-decisions-needed).
- Should the editor warn when SKILL.md front matter is malformed (unclosed, or no description)? See [Known limits](designs/002-skills-window.md#known-limits-and-decisions-needed).
- Should the sidebar be hideable at wide widths too, as Apple's guidance suggests? See [Known limits](designs/002-skills-window.md#known-limits-and-decisions-needed).
- Should a skill have a status (published or draft), as the owner's reference design shows, and should the list show when it last changed? Neither is stored today. See [Known limits](designs/002-skills-window.md#known-limits-and-decisions-needed).
- Should a skill be downloadable (the reference design has a download button)? Export is out of scope for now. See [Known limits](designs/002-skills-window.md#known-limits-and-decisions-needed).
- Should agents get tags and version in `list_skills`, so they can filter? See [Agent skills](designs/001-agent-skills.md).
- On a 13-inch iPad in portrait, three columns leave the skill 336 points wide, while UIKit's own default shows fewer columns there. Does the 900-point threshold for three columns stand? See [Findings](designs/002-skills-window.md#findings-where-uikits-native-behaviour-differs-from-the-earlier-design).
- Should the web build keep UIKit's `systemBlue` and `systemRed`, as the UIKit reference does, or the styleguide's darker accessible blue and red? See [Known limits](designs/002-skills-window.md#known-limits-and-decisions-needed).
