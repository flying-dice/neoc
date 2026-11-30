---
type: requirements-index
status: "DRAFT"
---

# Calculator product requirements

Calculator gives VOS users a keypad and keyboard for everyday arithmetic and gives agents a way to evaluate complete expressions.

## Objective

Help people get an answer, see how it was calculated, and correct an entry without starting over.

## Stories

- [Open Calculator](stories/001-open-calculator.md)
- [Calculate and continue](stories/002-calculate-and-continue.md)
- [Correct an entry](stories/003-correct-an-entry.md)
- [Change a sign or convert a percentage](stories/004-change-sign-or-percentage.md)
- [Calculate with the keyboard](stories/005-calculate-with-keyboard.md)
- [Recover from a calculation failure](stories/006-recover-from-a-failure.md)
- [Evaluate an expression as an agent](stories/007-evaluate-an-agent-expression.md)

## Designs

- [Keypad calculation](designs/001-keypad-calculation.md)
- [Agent calculation](designs/002-agent-calculation.md)

## Decisions

- [Match arithmetic results across entry points](decisions/001-match-arithmetic-results.md)
- [Keep agent calculation read-only](decisions/002-keep-agent-calculation-read-only.md)
- [Fit visible results to the window](decisions/003-fit-results-to-the-window.md)

## Non-functional requirements

- **Accessibility.** Keyboard users can complete a calculation without a pointer. Screen reader users can identify keypad controls, hear result changes, and understand errors.
- **Responsive layout.** At the minimum supported window size and default text size, the full keypad is visible and usable without scrolling.
- **Reliability.** Rapid inputs take effect in the order entered. Each Calculator window or standalone page keeps its own calculation.

## Out of Scope

- Saved calculation history and agent controls for the visible keypad.
- A scientific keypad or free-form expression editor for people using the keypad.
- User-selectable number formats and locale-specific separators.

## Open questions

- What range of text scaling should keep both the keypad and the full result visible at the minimum window size?
- Should `%` after an operator mean a percentage of the number on the left (`200 + 10%` is `220`), beyond story 004's wording, or only convert to a decimal? See [Known limits and decisions needed](designs/001-keypad-calculation.md#known-limits-and-decisions-needed).
- Which operator colour: the darker orange that passes contrast, or the platform orange with a black glyph? See [Known limits and decisions needed](designs/001-keypad-calculation.md#known-limits-and-decisions-needed).
- The keys' boundaries against the page are below the 3:1 non-text guideline (1.7:1 to 2.2:1 for digit and function keys). Accept, or add a border or a darker page?
- How should very large and very small results read, given exponent form is hard to read and to hear?
- What should `±` do after an operator, and what should a repeated `=` do?
