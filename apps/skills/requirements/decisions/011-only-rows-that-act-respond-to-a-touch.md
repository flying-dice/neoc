---
type: decision
decided_on: 2026-12-01
---

# Only rows that act respond to a touch

A row lights up under a finger only when lifting the finger would do something: open a library, open a skill, open a file, add a file, show a menu, change a setting. Rows that only show something (the Properties rows, the Tags row around its chips, the Preview and Source row, the skill's text) never light up, and the rows of a sheet, which only hold text fields, are never highlighted or selected.

## Rationale

When the web build was tried on a touch screen, every row lit up the moment a finger touched it, including rows that do nothing. A highlight on a row that does nothing reads as a press that went nowhere, or a long press that got stuck, and it hides which rows can actually be tapped. UIKit leaves this to the app: a list highlights every row unless its delegate says otherwise, so the reference answers `collectionView(_:shouldHighlightItemAt:)` on every list (true only for rows that act) and sets `allowsSelection = false` on the sheets' lists.

The highlight also waits until the finger has rested for about 150 milliseconds, so starting a scroll on a row does not flash it. That delay is UIKit's own behaviour in a scroll view (`delaysContentTouches`), which the kit copies; it is the platform's default, not a design choice of this window, and is not to be tuned or restyled. The highlight's look is the list cell's own pressed background. On the Files card that needs care: a card row given a fixed grey background (decision 010) keeps that grey when pressed, so UIKit's highlight never shows; the reference sets the grey for the resting state only and leaves the pressed and selected states to the list cell.

## Related

- Stories: [Browse skills](../stories/001-browse-skills.md), [Read a skill and its files](../stories/002-read-a-skill.md), [Add a skill or a file](../stories/004-add-a-skill.md), [Rename a skill or a file, and remove a file](../stories/005-edit-a-skill.md)
- Design: [Skills window](../designs/002-skills-window.md)
