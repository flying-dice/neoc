---
type: design
---

# Keypad calculation

Design handover for the Calculator keypad. It records the process followed, the evidence behind each decision, what was tested and found wrong, and what is still open. The working prototype is [prototype/index.html](../prototype/index.html), a single file built with Framework7 8 (iOS theme). Every screen grab below comes from it.

## How this was designed, and what that evidence is worth

The work followed the Double Diamond: discover the context, define the problem and success criteria, develop and compare options, then deliver and verify. Each claim below carries one of three labels, so the reader can see how much weight it can bear.

| Label | Meaning |
|---|---|
| **Measured** | A script or test in the prototype produced the number or result. |
| **Reviewed** | Found or confirmed by an independent reviewer, then checked or fixed. |
| **Judgement** | The designer's reasoning. Reasonable, but not tested with people. |

**What this process did not include:** user research, usability testing with people, a screen-reader pass on a real device, and testing on real iOS or iPadOS hardware. No finding below came from a person using the prototype. The design should be treated as a well-checked proposal until it has been tested with the people in the stories.

**What it did include:**
- Success criteria taken from the stories and the non-functional requirements, then tested against the prototype (see [Define](#define) and [Verify](#verify)).
- Options compared against those criteria (see [Develop](#develop)).
- 26 automated checks of the story acceptance criteria and review findings, run in light and dark mode.
- Layout measurements at 11 viewport sizes.
- Contrast ratios computed from the real colours.
- Two independent reviews, one of the design and one of the Framework7 usage, with every finding recorded and given a disposition (see [External review](#external-review)).

As product design, this work is kept separate from the current implementation. Nothing here was derived from, or compared with, how the shipped app behaves.

## Discover

**Objective** (from the [index](../index.md)): help people get an answer, see how it was calculated, and correct an entry without starting over.

**Who and what they need** (from the stories):

| Person | Need | Story |
|---|---|---|
| Anyone opening Calculator | Start calculating from Home or a URL | [Open Calculator](../stories/001-open-calculator.md) |
| Anyone calculating | Evaluate, then keep going from the result | [Calculate and continue](../stories/002-calculate-and-continue.md) |
| Anyone who makes a typo | Fix one entry without losing the calculation | [Correct an entry](../stories/003-correct-an-entry.md) |
| Anyone with a percentage or a negative | Change sign or convert a percentage | [Change a sign or convert a percentage](../stories/004-change-sign-or-percentage.md) |
| A keyboard user | Calculate without a pointer | [Calculate with the keyboard](../stories/005-calculate-with-keyboard.md) |
| Anyone who hits a failure | Understand it and continue | [Recover from a calculation failure](../stories/006-recover-from-a-failure.md) |

**Context of use:** a VOS window of any size, a standalone page, a phone, a tablet, a short landscape window, light and dark appearance, pointer, touch and keyboard. The size of the space is not known in advance, which is the most important constraint on the design.

**Conventions people already know** (Judgement, from knowledge of the iPadOS Calculator; not re-tested here): a 4-column keypad with digits grey, functions light, operators orange; a right-aligned display; one clear key that switches between `C` and `AC`; a highlighted pending operator.

**Constraints:** the Framework7 iOS theme is the platform; the non-functional requirements in the [index](../index.md) (accessible by keyboard and screen reader, full keypad visible at the minimum window size, inputs in order).

## Define

### Design principles

1. **The answer is the loudest thing on screen.** The result is the largest text and gets the most room.
2. **The working is always visible**, including when something goes wrong. People can see what they are about to get, and what produced an error.
3. **Mistakes are cheap.** Corrections are small, labelled by what they will do, and nothing is lost to a typo or an error.
4. **One calculator at every size.** A bigger screen shows the same design bigger. It does not show a different one.
5. **Touchable and perceivable by everyone.** Targets and contrast meet accessibility minimums at every size, not just the default one.

### Success criteria

Each criterion is testable. The result column shows what the final prototype scored, and where it was measured.

| # | Criterion | Source | Result |
|---|---|---|---|
| C1 | All story acceptance criteria hold (stories 002 to 006) | Stories | **Pass.** Measured, 26 checks, light and dark. Story 001 (opening from Home or a URL) cannot be tested in the prototype. |
| C2 | Every key is at least 44 × 44 px, at every supported size | NFR: responsive, touch | **Pass.** Measured at 11 sizes, smallest key 61 × 88 px on a 300 × 700 window and 66 × 57 px at the 320 × 480 minimum. |
| C3 | Full keypad visible without scrolling at the minimum window size | NFR: responsive | **Pass at 320 × 480.** Below that the page scrolls instead of shrinking keys. Measured. |
| C4 | The result never overflows the display, for the longest allowed entry | Decision 003 | **Pass.** Measured: a 15-digit entry fits at every size. |
| C5 | Text contrast at least 4.5:1, focus indicator at least 3:1 | NFR: accessibility | **Pass for text.** Operators 5.0:1, digits 10.6:1 (light) and 12.6:1 (dark), functions 8.5:1, error text 5.4:1 (light) and 5.0:1 (dark), focus ring 3.2:1 or more. Measured. See [Known limits and decisions needed](#known-limits-and-decisions-needed) for non-text contrast. |
| C6 | A person can calculate with the keyboard alone, with a visible focus indicator | Story 005, NFR | **Pass.** Measured: Enter evaluates even with a key focused, every key is a native button, the focus ring is a 3 px solid outline. |
| C7 | Rapid inputs keep their order | NFR: reliability | **Pass for the prototype, which is synchronous.** Ordering across a real backend is out of scope for this design. |
| C8 | Nothing is lost when an error occurs | Principle 3 | **Pass.** Measured: the expression stays in the caption, and a digit starts a fresh entry. |

## Develop

Options were compared on the criteria above. Where an option was built and tried, the table says so. Where it was only reasoned about, it says that too.

### 1. How the layout responds to size

| Option | Evidence | Verdict |
|---|---|---|
| A. One fixed size, centred | Judgement | Rejected. Wasted space on large screens and overflowed on small. |
| B. Stepped sizes per device breakpoint | **Built and tried** | Rejected. It left a small fixed block on iPads and could not cover sizes between steps, such as a resized window. |
| C. Fluid: the calculator fills the page and sizes come from the container | **Built, measured** | **Chosen.** Passes C2 to C4 at all measured sizes. One extra layout is needed for short, wide windows. |

### 2. Key shape

| Option | Evidence | Verdict |
|---|---|---|
| Round keys (circles or pills), as on the iPadOS Calculator | **Built and tried** | Rejected. Round keys only look right at one aspect ratio. When the keypad stretches, they become ellipses. |
| Squared-off keys with a small radius | **Built, measured** | **Chosen.** They stretch to any aspect ratio without distortion. Chosen following the product owner's direction, and confirmed by the problem above. |

### 3. How the clear key works

| Option | Evidence | Verdict |
|---|---|---|
| Two separate keys, `C` and `AC` | Judgement | Rejected. Costs a key and invites the wrong one. |
| One key whose label shows what it will do | **Built, tested** (story 003) | **Chosen.** Label always matches action, and it matches the convention people know. |

### 4. How the pending operator is shown

| Option | Evidence | Verdict |
|---|---|---|
| Caption only (`2 +`) | Judgement | Rejected. Easy to miss. |
| Highlight the key | **Built, tried** | **Chosen, in two parts.** First version, a white key with an orange glyph, failed: against the light page it was 1.15:1, so it read as a gap in the keypad. The final version adds a 3 px outline in the operator colour. Review finding, fixed. |

### 5. How an error is presented

| Option | Evidence | Verdict |
|---|---|---|
| A modal alert | Judgement | Rejected. Interrupts, hides the keypad, needs dismissing. |
| `Error` as the result and the message as the caption | **First design** | Rejected after review. It replaced the working with the message, which broke principle 2. |
| The caption keeps the expression and the result shows the explanation, in red | **Built, tested** (story 006) | **Chosen.** Working and reason are both visible. |

### 6. Long numbers and long expressions

| Option | Evidence | Verdict |
|---|---|---|
| Let the result scroll | Judgement | Rejected. Hides digits, hard to hear and to check. |
| Shrink to fit, with a cap on entry length | **Built, measured** (C4) | **Chosen.** Shrinks to a floor of 18 px, entry capped at 15 digits so the floor is enough. |
| For the caption, keep the end visible | **Built, tested** | **Chosen.** Oldest terms are dropped and replaced by `…`. The first version truncated the end, which hid the latest input. Review finding, fixed. |

### 7. What the `%` key does after an operator

| Option | Evidence | Verdict |
|---|---|---|
| Always divide the shown number by 100 | The behaviour the story states | Not enough. `200 + 10%` gives `200.1`, which surprises people. |
| After `+` or `−`, a percentage of the number on the left. Otherwise divide by 100 | **Built, tested** | **Proposed.** `200 + 10%` shows `20` and evaluates to `220`. `50%` still shows `0.5`, as story 004 says. This goes beyond the written acceptance criteria. See [Known limits and decisions needed](#known-limits-and-decisions-needed). |

The typed `%` on the keyboard is this same key. Modulo exists only in the agent operation ([Agent calculation](002-agent-calculation.md)), not on the keypad. An earlier draft of this note said the opposite.

### 8. Colour

Three roles for the keys, plus one state. Grey is data, light grey is correction, orange is action.

| Role | Keys | Light | Dark |
|---|---|---|---|
| Digits | `0`–`9`, `.` | `#b8b8bd`, black text (10.6:1) | `#333336`, white text (12.6:1) |
| Functions | `AC`/`C`, `±`, `%` | `#a5a5a5`, black text (8.5:1) | same |
| Operators and equals | `÷ × − + =` | `#b85000`, white glyph (5.0:1) | same |
| Pending operator | the last operator pressed | white fill, orange glyph, 3 px orange outline | same |

The platform orange (`#ff9500`) was tried first. A white glyph on it is 2.2:1, which fails, so a darker orange is proposed. This is a visible change from the platform look and needs the owner's decision (see below).

### 9. Title bar

| Option | Evidence | Verdict |
|---|---|---|
| A Framework7 navbar titled "Calculator" | **Built**, in the first versions | Removed on the product owner's direction. |
| No title bar | **Built, measured** | **Chosen.** It gives back about 44 px, so every key is 6 to 9 px taller, and the calculator is only the calculator. A window or page already carries the app name. Judgement: the host supplies the title. |

## The design

### Across the screens

Completed calculation `2 + 3 × 4`, light and dark. The prototype follows the system appearance.

| Device | Viewport | Light | Dark |
|---|---|---|---|
| iPhone | 393 × 852 | <img src="images/keypad-iphone-light.png" width="200" alt="Keypad, iPhone, light mode"> | <img src="images/keypad-iphone-dark.png" width="200" alt="Keypad, iPhone, dark mode"> |
| iPhone landscape | 852 × 393 | <img src="images/keypad-iphone-landscape-light.png" width="360" alt="Keypad, iPhone landscape, light mode"> | <img src="images/keypad-iphone-landscape-dark.png" width="360" alt="Keypad, iPhone landscape, dark mode"> |
| iPad mini | 744 × 1133 | <img src="images/keypad-ipad-mini-light.png" width="220" alt="Keypad, iPad mini, light mode"> | <img src="images/keypad-ipad-mini-dark.png" width="220" alt="Keypad, iPad mini, dark mode"> |
| iPad 11" | 834 × 1194 | <img src="images/keypad-ipad-11-light.png" width="240" alt="Keypad, iPad 11-inch, light mode"> | <img src="images/keypad-ipad-11-dark.png" width="240" alt="Keypad, iPad 11-inch, dark mode"> |
| iPad 13" | 1032 × 1376 | <img src="images/keypad-ipad-13-light.png" width="260" alt="Keypad, iPad 13-inch, light mode"> | <img src="images/keypad-ipad-13-dark.png" width="260" alt="Keypad, iPad 13-inch, dark mode"> |

### How it behaves as the space changes

All sizes below are **Measured**.

| Screen | Smallest key | Display | What is different, and why |
|---|---|---|---|
| **iPhone** 393 × 852 | 84 × 110 px | 361 × 229 px | The baseline. Margins and gaps are at their smallest. The display takes all the leftover height, so the answer stays large. |
| **iPhone landscape** 852 × 393 | 106 × 69 px | 355 × 377 px | The display moves beside the keypad. Stacked, there is not enough height for both, and the keys would fall under 44 px. The text sizes become fixed. |
| **iPad mini** 744 × 1133 | 169 × 147 px | 712 × 307 px | Same stack as the phone. Everything scales up proportionally and nothing is rearranged. |
| **iPad 11"** 834 × 1194 | 181 × 155 px | 760 × 324 px | The 760 px width cap begins to apply, so side margins appear. |
| **iPad 13"** 1032 × 1376 | 181 × 182 px | 760 × 375 px | Width stays at the cap. Only the margins and the key heights grow. |

**What never changes:** the order and position of the keys in the 4 × 5 grid, with `0` spanning two columns; the colour roles; the caption-above-result hierarchy; all behaviour; and light and dark mode, which change only colour.

**What flexes:** the key, gap, radius and text sizes (all from the container width, within limits); the display height, which takes whatever the keys do not need; and the arrangement, which changes once, from stacked to side by side in a short, wide window.

**While it is resized or rotated:**
- It adapts continuously. There is no jump between "phone" and "tablet". The only change of arrangement is to side by side.
- The calculation is kept. The display, caption, pending operator or an error all survive. Only the result and caption are re-fitted.
- The same layout serves a VOS window and the standalone page, as both are just a container of some size.

**The smallest supported window is 320 × 480.** At that size the full keypad is visible and every key is at least 44 px. Below it, the page scrolls and the keys keep their size. Short and long states at that size:

| State | Light | Dark |
|---|---|---|
| Completed | <img src="images/keypad-min-light.png" width="160" alt="Keypad, minimum window, light mode"> | <img src="images/keypad-min-dark.png" width="160" alt="Keypad, minimum window, dark mode"> |
| 16-digit entry (the 16th is ignored) | <img src="images/keypad-min-long-light.png" width="160" alt="Keypad, minimum window, 16-digit entry, light mode"> | <img src="images/keypad-min-long-dark.png" width="160" alt="Keypad, minimum window, 16-digit entry, dark mode"> |
| Error | <img src="images/keypad-min-error-light.png" width="160" alt="Keypad, minimum window, error, light mode"> | <img src="images/keypad-min-error-dark.png" width="160" alt="Keypad, minimum window, error, dark mode"> |

### States

| State | iPhone, light | iPhone, dark |
|---|---|---|
| Entering an expression (`2 +` typed, the pending `+` outlined) | <img src="images/keypad-iphone-entering-light.png" width="200" alt="Keypad, iPhone, entering an expression, light mode"> | <img src="images/keypad-iphone-entering-dark.png" width="200" alt="Keypad, iPhone, entering an expression, dark mode"> |
| Error (`8 ÷ 0`), the working kept and the reason in red | <img src="images/keypad-iphone-error-light.png" width="200" alt="Keypad, iPhone, error, light mode"> | <img src="images/keypad-iphone-error-dark.png" width="200" alt="Keypad, iPhone, error, dark mode"> |

| State | What the person sees | Why |
|---|---|---|
| Idle | `0`, empty caption, key reads `AC` | Ready, with nothing to read. |
| Entering a number | The digits. Key reads `C` | `C` says it clears this entry only ([Correct an entry](../stories/003-correct-an-entry.md)). |
| Operator pressed | Caption shows the expression, the operator is outlined and the key reads `AC` | Confirms the press registered and shows what comes next. |
| Result shown | Caption shows the whole expression, result shows the answer | The working sits beside the answer ([Calculate and continue](../stories/002-calculate-and-continue.md)). An operator continues from the result. |
| Error | Caption keeps the expression. The result shows the reason in red | The working and the reason are both visible ([Recover from a calculation failure](../stories/006-recover-from-a-failure.md)). |
| After an error | A digit starts a fresh entry. Operators and `=` are ignored | Nothing valid to continue from, so no extra dismiss step. |
| A key press fails unexpectedly | The display keeps its last good value and a toast at the top says the press failed. The toast is announced | The person never loses their value. The toast does not yet say why (open). |
| Entry at the limit | Further digits are ignored once 15 digits are entered | Keeps the result readable at the 18 px floor. |

**Intentional behaviours:**
- The answer is always the biggest thing, and keys are never smaller than a touch target.
- `C` removes the number being typed and keeps the pending operation. `AC` resets everything. The label always matches the action.
- Backspace on the keyboard deletes one digit. Esc is the clear key.
- Enter always evaluates, even when a key has focus. Space activates the focused key.
- `±` and `%` act on the number on screen. After a result they start a new entry from it.
- Dark mode is the same layout in different colours. It never changes meaning.

## Verify

### Acceptance checks

Run in headless Chrome against the prototype, light and dark mode, 26 checks, **0 failures**. Story 001 is the exception: it cannot be tested in the prototype.

| Check | Result |
|---|---|
| Story 002: `2 + 3 × 4` shows `14`; an operator after a result continues from it | Pass |
| Story 003: `C` clears the entry and keeps the operation; `AC` resets everything | Pass |
| Story 004: `±` changes sign; `50%` shows `0.5` | Pass |
| Story 005: typing `2+3` then Enter shows `5`; keys are native focusable buttons; Enter works with a key focused | Pass |
| Story 006: divide by zero explains why and keeps the working; a digit starts fresh; a failed press keeps the last value | Pass |
| Design: `200 + 10%` shows `20` then `220`; `200 × 10%` shows `0.1` then `20` | Pass |
| Design: Backspace removes one digit; entry caps at 15 digits; long caption keeps the latest input | Pass |
| Design: pending operator is outlined and `aria-pressed`; toast has `role="alert"`; focus ring is visible | Pass |
| Decision 001: keypad and evaluator agree for `0.1 + 0.2` | Pass |
| Decision 003: a long result fits and never goes below 18 px | Pass |
| Label in name: visible text is contained in the accessible name (WCAG 2.5.3) | Pass |

### Layout across sizes

Measured, 15-digit entry, light mode. "Keys ≥ 44 px" means every key in both directions.

| Window | Smallest key | Result size | Page scrolls | Keys ≥ 44 px |
|---|---|---|---|---|
| iPhone 393 × 852 | 84 × 110 | 34 px | No | Yes |
| iPhone landscape 852 × 393 | 106 × 69 | 34 px | No | Yes |
| iPhone SE 320 × 568 | 66 × 69 | 28 px | No | Yes |
| iPad mini 744 × 1133 | 169 × 147 | 72 px | No | Yes |
| iPad 11" 834 × 1194 | 181 × 155 | 76 px | No | Yes |
| iPad 13" 1032 × 1376 | 181 × 182 | 76 px | No | Yes |
| Minimum 320 × 480 | 66 × 57 | 28 px | No | Yes |
| Below minimum 320 × 380 | 66 × 48 | 28 px | Yes | Yes |
| Square 400 × 400 | 86 × 48 | 36 px | Yes | Yes |
| Wide and short 700 × 420 | 84 × 74 | 28 px | No | Yes |
| Tall and narrow 300 × 700 | 61 × 88 | 26 px | No | Yes |

### External review

Two independent reviews were commissioned from Opus: a design review and a Framework7 expert review. Each was told to review only the requirements, designs and prototype, and not to read or compare against the app implementation. Findings that depended on the implementation were discarded.

**Design review.** Verdict on the first version: not ready for engineering. Disposition of its findings:

| Finding | Disposition |
|---|---|
| Enter did not evaluate when a key had focus (story 005 failed). My own first test missed it | **Fixed.** Enter always evaluates. Tested with focus on a key. |
| No visible focus indicator (Framework7 sets `outline: 0`) | **Fixed.** 3 px ring, 3.2:1 or more in both modes. |
| Keys shrank below 44 px in small windows, and the claim that they never did was false | **Fixed.** Minimum window 320 × 480, scrolling below it, wide-short layout by aspect ratio. Claim corrected. |
| White on orange was 2.2:1, pressed state was 1.15:1 against the page, error red was 3.55:1 | **Fixed.** Darker orange, outlined pressed key, darker red. |
| This note wrongly said a typed `%` is modulo | **Corrected** above. |
| Failure and key ordering through the backend are undesigned | **Out of scope.** Depends on the implementation. The toast is now announced. |
| Zoom was disabled | **Fixed.** `maximum-scale` removed and type sizes use `rem`. Full text scaling remains open. |
| No digit cap, `fit()` went below its floor, `5 % % %` produced `5e-103` | **Fixed** for the cap and the floor. Readable formatting for very large and small results is open. |
| An error discarded the working | **Fixed.** |
| `text-color-gray` is not a Framework7 class, so the caption was never grey; function keys were darker than digits | **Fixed.** Grey comes from Framework7's variable. The functions-versus-digits claim was removed. |
| Backspace cleared the whole entry | **Fixed.** Deletes one digit. |
| Safe areas were overridden | **Fixed.** Uses Framework7's safe-area variables. |
| Agent operation semantics were undefined | **Addressed** in [Agent calculation](002-agent-calculation.md). |
| `±` after an operator negates the previous operand; `=` does not repeat | **Open.** Not designed. |
| Accessible names did not contain the visible text | **Fixed.** |
| Only the happy path was captured, and no process was evidenced | **Addressed** by this restructure and the new captures. |

**Framework7 expert review.** Verdict on the first version: structure correct, but not used fully. Disposition:

| Finding | Disposition |
|---|---|
| Key colours painted over the button system, killing pressed feedback; `color-gray` does not exist in v8 | **Fixed.** Keys use `--f7-button-fill-bg-color`, `-text-color` and `-pressed-bg-color`. |
| `text-color-gray` is a no-op | **Fixed.** |
| Padding override dropped safe areas | **Fixed** with `--f7-page-content-extra-padding-*` and the safe-area variables. |
| Radius and height hand-set on the button | **Fixed.** Uses `--f7-button-border-radius` and `--f7-button-large-height`. |
| Row height set by hand | **Fixed.** Uses the `grid-rows-5` class. |
| Block spacing hand-written | **Fixed.** Uses the block variables. |
| `app.views.create` used instead of the declarative view | **Fixed.** `view-init`. |
| Toast has no role and covers the keypad | **Fixed.** Opens at the top with `role="alert"`. |
| My note that container units in a custom property resolve against ancestors was wrong | **Corrected.** They resolve where the property is used. |

## Handoff specs

### Responsive rules

| Property | Rule |
|---|---|
| Container | Fills the page (there is no title bar), max width 760 px, centred. Minimum 320 × 480 window; below it the page scrolls |
| Display | Flexible height, minimum 96 px |
| Keypad | 3 shares to the display's 1, in a 4 × 5 grid with equal rows. Each key at least 44 px tall |
| Gap | 1.6% of container width, between 8 and 14 px |
| Key text | 8% of container width, between 1.375 and 2.75 rem |
| Key radius | 2.4% of container width, between 8 and 16 px |
| Result text | 20% of container width, between 3 and 8 rem. Then shrinks in steps down to 18 px |
| Caption text | 4% of container width, between 0.875 and 1.5 rem |
| Error text | 6% of container width, between 1.25 and 2.25 rem |
| Short, wide (aspect ratio at least 13:10 and height at most 520 px) | Display beside keypad, keys about 1.4× the display's width, text 1.375 rem, radius 10 px |

### Built from Framework7

| Part | Framework7 |
|---|---|
| Structure | `view view-main view-init safe-areas` > `page` > `page-content` (no navbar) |
| Display | `block block-strong block-outline-ios inset`, with block variables |
| Keypad | `grid grid-cols-4 grid-rows-5 grid-gap` of `button button-large button-fill` |
| Key colour | `--f7-button-fill-bg-color`, `--f7-button-fill-text-color`, `--f7-button-fill-pressed-bg-color` |
| Icons | Framework7 Icons (a separate package, loaded from the CDN) |
| Feedback | Toast at the top, `role="alert"` |
| Appearance | `theme: 'ios'`, `darkMode: 'auto'` |

Custom CSS is limited to the container layout and fluid type, the two-column `0`, the pending-operator state, the focus ring and the key palette.

### Keyboard and assistive technology

- **Typing:** digits, `.`, `+ - * /` and `%` enter keys. Enter or `=` evaluates. Backspace deletes a digit. Esc clears (the `C` then `AC` behaviour).
- **Tabbing:** every key is a native button. Space or Enter activates the focused key, and Enter typed anywhere evaluates.
- **Screen readers:** digits are named by their text. The clear key reads "C clear entry" or "AC all clear". Icon keys have names such as "Divide". The pending operator reports `aria-pressed`. Only the result is a live region, so the error reason is announced and the caption is not repeated.

## Known limits and decisions needed

These need the product owner, or testing with people, before the design is final.

1. **The `%` behaviour** beyond story 004's wording (see [Develop, option 7](#7-what-the--key-does-after-an-operator)). Approve, or restrict `%` to the decimal conversion.
2. **The operator colour.** A darker orange to pass contrast changes the platform look. The alternative is the platform orange with a black glyph (9.6:1). Decide which.
3. **Key boundaries against the page** are 1.7:1 (digits, light), 2.2:1 (functions, light) and 1.7:1 (digits, dark). Each key is identified by its label, so this is a judgement call under WCAG 1.4.11. It has not been tested with low-vision users.
4. **Text scaling.** Sizes use `rem` and pinch zoom is allowed, but sizes still derive from the container width, so a large system text size is not designed for. The question remains open in the [index](../index.md).
5. **No title bar.** The product owner asked for the "Calculator" row to be removed, so the design has none. The window or page that hosts it is expected to provide the title. If a host provides none, the calculator has no label of its own.
6. **Why a key press failed.** The toast says only that it failed. Whether and how to explain the cause is not designed.
7. **Very large and very small results** appear in exponent form (such as `9.99999999998e23`), which is hard to read and to hear. Not designed.
8. **`±` after an operator and repeated `=`** are not designed. Today `±` after an operator negates the previous operand, and `=` pressed again does nothing.
9. **Not tested with people:** everything above. No usability test, real-device screen-reader pass or iPad hardware-keyboard pass has been done.

## Related

- Story: [Open Calculator](../stories/001-open-calculator.md)
- Story: [Calculate and continue](../stories/002-calculate-and-continue.md)
- Story: [Correct an entry](../stories/003-correct-an-entry.md)
- Story: [Change a sign or convert a percentage](../stories/004-change-sign-or-percentage.md)
- Story: [Calculate with the keyboard](../stories/005-calculate-with-keyboard.md)
- Story: [Recover from a calculation failure](../stories/006-recover-from-a-failure.md)
- Decision: [Match arithmetic results across entry points](../decisions/001-match-arithmetic-results.md)
- Decision: [Fit visible results to the window](../decisions/003-fit-results-to-the-window.md)
- Design: [Agent calculation](../designs/002-agent-calculation.md)
