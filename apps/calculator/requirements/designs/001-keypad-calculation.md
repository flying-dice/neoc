---
type: design
---

# Keypad calculation

Design handover for the Calculator keypad. It records how the design was made, what the evidence is worth, what was tested, and what is still open. The working prototype is [prototype/Calculator.swift](../prototype/Calculator.swift), a single SwiftUI file. Every image on this page was rendered by that file (`--render`), none was drawn or captured anywhere else.

## How this was designed, and what that evidence is worth

The work followed the Double Diamond: discover the context, define the problem and success criteria, develop and compare options, then deliver and verify. Each claim carries one of three labels.

| Label | Meaning |
|---|---|
| **Measured** | The prototype's self-test (`Calculator --selftest`) or a render produced the number or result. |
| **Reviewed** | Found or confirmed by an independent reviewer, then checked or fixed. |
| **Judgement** | The designer's reasoning. Reasonable, but not tested with people. |

**What this process did not include:** user research, usability testing, a VoiceOver pass, Dynamic Type, hardware keyboards, and rendering on real iOS or iPadOS. The prototype is a macOS app, so the iPhone and iPad images show those sizes in macOS rendering, not UIKit's. Live pointer and keyboard input was only lightly exercised: a typed `2` then `3` reached the window and showed `23`. The self-test drives the same engine, but not the key-event binding, the focus ring or the accessibility announcements. Treat the design as a well-checked proposal until people in the stories have tried it.

As product design, this work is kept separate from the current implementation. Nothing here was derived from, or compared with, how the shipped app behaves.

## Discover

**Objective** (from the [index](../index.md)): help people get an answer, see how it was calculated, and correct an entry without starting over.

| Person | Need | Story |
|---|---|---|
| Anyone opening Calculator | Start calculating from Home or a URL | [Open Calculator](../stories/001-open-calculator.md) |
| Anyone calculating | Evaluate, then keep going from the result | [Calculate and continue](../stories/002-calculate-and-continue.md) |
| Anyone who makes a typo | Fix one entry without losing the calculation | [Correct an entry](../stories/003-correct-an-entry.md) |
| Anyone with a percentage or a negative | Change sign or convert a percentage | [Change a sign or convert a percentage](../stories/004-change-sign-or-percentage.md) |
| A keyboard user | Calculate without a pointer | [Calculate with the keyboard](../stories/005-calculate-with-keyboard.md) |
| Anyone who hits a failure | Understand it and continue | [Recover from a calculation failure](../stories/006-recover-from-a-failure.md) |

**Context of use:** a VOS window of any size, a standalone page, a phone, a tablet, a short landscape window, light and dark appearance, pointer, touch and keyboard. The size of the space is not known in advance, which is the most important constraint.

**Conventions people already know** (Judgement, from the iPadOS Calculator; not re-tested): a 4-column keypad with digits grey, functions light grey and operators orange; a right-aligned display; one clear key that switches between `C` and `AC`; a highlighted pending operator.

**Constraints:** the non-functional requirements in the [index](../index.md): accessible by keyboard and screen reader, the full keypad visible at the minimum window size, inputs in order.

## Define

### Design principles

1. **The answer is the loudest thing on screen.** The result is the largest text and gets the most room.
2. **The working is always visible**, including when something goes wrong.
3. **Mistakes are cheap.** Corrections are small, labelled by what they will do, and nothing is lost to a typo or an error.
4. **One calculator at every size.** A bigger screen shows the same design bigger, not a different one.
5. **Touchable and perceivable by everyone.** Targets and contrast meet accessibility minimums at every size.

### Success criteria

| # | Criterion | Source | Result |
|---|---|---|---|
| C1 | Story acceptance criteria hold (stories 002 to 006) | Stories | **Mostly.** Measured: the engine passes a self-test check for every criterion except story 005's Tab and Space, and story 006's third criterion (a failed key press), which the prototype has no path for. Story 001 (opening from Home or a URL) cannot be tested in a prototype. |
| C2 | Every key is at least 44 × 44 pt at every supported size | NFR: responsive, touch | **Pass.** Measured: smallest key 64 × 59 pt at the 320 × 480 minimum, 134 × 46 pt in iPhone landscape, 134 × 50 pt at 700 × 420. See [Layout](#layout). |
| C3 | The full keypad is visible at the minimum window size | NFR: responsive | **Pass at 320 × 480** ([image](images/keypad-min-light.png)). The window cannot be made smaller. |
| C4 | The result never overflows the display for the longest allowed entry | Decision 003 | **Pass by inspection** of [the 12-digit grabs](images/keypad-min-long-light.png): the digits shrink to fit at the minimum and the phone size. Not yet a number. |
| C5 | Text contrast at least 4.5:1, focus ring and graphics at least 3:1 | NFR: accessibility | **Pass for text and the focus ring.** Measured, both appearances, including the caption, pressed keys and the ring. See [Contrast](#contrast). Non-text contrast of the keys against the page does not meet 3:1, see [Known limits](#known-limits-and-decisions-needed). |
| C6 | A person can calculate with the keyboard alone | Story 005 | **Partly.** Measured for the engine (`2+3` then Enter, and the keypad Enter, show 5). The focus ring is drawn by the prototype but was not seen in a live window, and Tab and Space were not exercised. |
| C7 | Rapid inputs keep their order | NFR: reliability | **Not tested.** The prototype is synchronous. |
| C8 | Nothing is lost when an error occurs | Principle 3 | **Pass.** Measured: the expression stays in the caption and a digit starts a fresh entry. |

## Develop

Every option below was weighed by reasoning. Only the chosen design was built, so every verdict is **Judgement** unless a measurement is cited.

### 1. How the layout responds to size

| Option | Verdict |
|---|---|
| One fixed size, centred | Rejected. Wastes space on large screens and overflows on small. |
| Stepped sizes per device | Rejected. It cannot cover sizes between steps, such as a resized window. |
| **Fluid: the keypad fills the space and key sizes come from it** | **Chosen.** One layout rule ([Layout](#layout)) gives usable keys from 320 × 480 up to 1032 × 1376. |

### 2. Key shape

| Option | Verdict |
|---|---|
| Round keys, as on the iPadOS Calculator | Rejected. They only look right at one aspect ratio, and the keypad stretches. |
| **Rounded rectangles (14 pt radius)** | **Chosen.** They stretch to any aspect ratio without distortion. |

### 3. How the clear key works

| Option | Verdict |
|---|---|
| Two keys, `C` and `AC` | Rejected. Costs a key and invites the wrong one. |
| **One key whose label shows what it will do** | **Chosen.** The label always matches the action ([story 003](../stories/003-correct-an-entry.md), Measured). |

### 4. How the pending operator is shown

| Option | Verdict |
|---|---|
| Caption only (`2 +`) | Rejected. Easy to miss. |
| **Highlight the key: white fill, orange glyph and a 3 pt orange outline** | **Chosen.** A white fill alone would nearly vanish against the light page, so the outline carries it. Measured: the outline colour is 4.5:1 against the light page and 4.2:1 against the dark one, and the glyph on white is 5.0:1. |

### 5. How an error is presented

| Option | Verdict |
|---|---|
| A modal alert | Rejected. Interrupts, hides the keypad, needs dismissing. |
| `Error` as the result and the message as the caption | Rejected. It replaces the working with the message, which breaks principle 2. |
| **The caption keeps the expression, the result shows the explanation in red** | **Chosen.** Working and reason are both visible ([story 006](../stories/006-recover-from-a-failure.md), Measured). |

### 6. Long numbers and long expressions

| Option | Verdict |
|---|---|
| Let the result scroll | Rejected. Hides digits, hard to hear and to check. |
| **Shrink the result to fit, capped at 12 digits** | **Chosen.** The cap matches the 12 significant digits the display shows, so what is typed is what is shown. The scale floor is 25 %. |
| **For the caption, keep the end visible** | **Chosen.** The oldest terms are cut and replaced by `…`, so the latest input is never hidden. |

### 7. What the `%` key does after an operator

| Option | Verdict |
|---|---|
| Always divide the shown number by 100 | Not enough. `200 + 10%` gives `200.1`, which surprises people. |
| **After `+` or `−`, a percentage of the number on the left. Otherwise divide by 100** | **Proposed.** `200 + 10%` shows `20` and evaluates to `220`. `50%` still shows `0.5`, as [story 004](../stories/004-change-sign-or-percentage.md) says. Measured in the self-test. It goes beyond the written acceptance criteria, see [Known limits](#known-limits-and-decisions-needed). |

The typed `%` on the keyboard is this same key. Modulo exists only in the agent operation ([Agent calculation](002-agent-calculation.md)).

### 8. Colour

Grey is data, light grey is correction, orange is action.

| Role | Keys | Light | Dark |
|---|---|---|---|
| Digits | `0`–`9`, `.` | `#b8b8bd`, black text | `#333336`, white text |
| Functions | `AC`/`C`, `±`, `%` | `#a5a5a5`, black text | same |
| Operators and equals | `÷ × − + =` | `#b85000`, white glyph | same |
| Pending operator | the last operator pressed | white fill, orange glyph, 3 pt orange outline | same |
| Error text | the result, on error | `#cc1a1a` | `#ff4d4d` |

The platform orange (`#ff9500`) would put a white glyph at about 2.2:1, so a darker orange is used. This is a visible change from the platform look (see [Known limits](#known-limits-and-decisions-needed)). The error red is lighter in dark mode because the first red measured only 3.7:1 on black.

### 9. Title bar

| Option | Verdict |
|---|---|
| A navigation bar titled "Calculator" | Rejected on the product owner's direction. |
| **No title bar** | **Chosen.** It gives back about 44 pt, and the window or page already carries the app name. Judgement: the host supplies the title. |

### 10. How the display shares a short window

Found by rendering iPhone landscape: with a fixed 150 pt display, the keys were only about 32 pt tall, below the 44 pt target.

| Option | Verdict |
|---|---|
| A fixed-height display | Rejected. Failed C2 in landscape. |
| **The display takes 22 % of the height, between 70 and 150 pt** | **Chosen.** Smallest key in landscape is now 46 pt. Measured. |

### 11. Keypad width on a large screen

| Option | Verdict |
|---|---|
| Fill the whole window | Rejected. On an iPad 13" the keys were 242 × 228 pt with small glyphs and a result that looked small beside them (found in review). |
| **Cap the keypad at 600 pt wide, centred, with glyphs 40 % of a key's smaller side (24 to 44 pt) and the result half the display's height** | **Chosen.** iPad 13" keys are now 134 × 228 pt with 44 pt glyphs and a 75 pt result. They are still tall in portrait, see [Known limits](#known-limits-and-decisions-needed). |

### 12. Focus and pressed states

Found in review: the container's focus setting hid the system focus ring on every key.

| Option | Verdict |
|---|---|
| The system focus ring | Not available. Hiding it on the container (needed so the window itself shows no ring) hides it on every key. |
| **A two-tone ring drawn by the key style: 2 pt white outside, 2 pt black inside** | **Chosen.** One of the two always reads against any key or the page. Measured at 5.0:1 or more on every key and the page. It was not seen in a live window. |
| Pressed keys fade (70 % opacity) | Rejected. It dropped the operator glyph to about 3.0:1. |
| **Pressed keys darken by 20 %** | **Chosen.** Glyph contrast stays at 5.6:1 or more (3.1:1 for the large pending glyph). Measured. |

This is why the keys use a custom style: the platform has no key style that gives a role fill, a pending outline and its own focus ring at once. Judgement.

## The design

### Across the screens

Completed calculation `2 + 3 × 4`.

| Device | Size (pt) | Light | Dark |
|---|---|---|---|
| iPhone | 393 × 852 | <img src="images/keypad-iphone-light.png" width="200" alt="Keypad, iPhone, light mode"> | <img src="images/keypad-iphone-dark.png" width="200" alt="Keypad, iPhone, dark mode"> |
| iPhone landscape | 852 × 393 | <img src="images/keypad-iphone-landscape-light.png" width="360" alt="Keypad, iPhone landscape, light mode"> | <img src="images/keypad-iphone-landscape-dark.png" width="360" alt="Keypad, iPhone landscape, dark mode"> |
| iPad mini | 744 × 1133 | <img src="images/keypad-ipad-mini-light.png" width="220" alt="Keypad, iPad mini, light mode"> | <img src="images/keypad-ipad-mini-dark.png" width="220" alt="Keypad, iPad mini, dark mode"> |
| iPad 11" | 834 × 1194 | <img src="images/keypad-ipad-11-light.png" width="240" alt="Keypad, iPad 11", light mode"> | <img src="images/keypad-ipad-11-dark.png" width="240" alt="Keypad, iPad 11", dark mode"> |
| iPad 13" | 1032 × 1376 | <img src="images/keypad-ipad-13-light.png" width="260" alt="Keypad, iPad 13", light mode"> | <img src="images/keypad-ipad-13-dark.png" width="260" alt="Keypad, iPad 13", dark mode"> |

### Layout

One rule for every size: 16 pt padding, 10 pt gaps, a 4 × 5 grid of keys, a keypad at most 600 pt wide and centred, and a display of 22 % of the height (70 to 150 pt). The self-test measures the smallest key from that same rule, so the numbers are what is drawn.

| Size (pt) | Smallest key | Notes |
|---|---|---|
| 320 × 480 (minimum) | 64 × 59 | Meets 44. |
| 393 × 852 (iPhone) | 82 × 124 | |
| 852 × 393 (iPhone landscape) | 134 × 46 | Keys are wide and flat. |
| 744 × 1133 (iPad mini) | 134 × 180 | The keypad is capped at 600 pt. |
| 834 × 1194 (iPad 11") | 134 × 192 | |
| 1032 × 1376 (iPad 13") | 134 × 228 | |
| 320 × 700 (tall narrow) | 64 × 94 | |
| 700 × 420 (wide short) | 134 × 50 | |

The window enforces a 320 × 480 minimum. Measured: keys would stay at 44 pt or more down to about 320 × 379 or 238 × 480, so the floor is a comfort choice for the display and result, not forced by key size (Judgement).

### States

At the minimum window size.

| State | Light | Dark |
|---|---|---|
| Completed | <img src="images/keypad-min-light.png" width="160" alt="Keypad, minimum window, light mode"> | <img src="images/keypad-min-dark.png" width="160" alt="Keypad, minimum window, dark mode"> |
| Entering | <img src="images/keypad-min-entering-light.png" width="160" alt="Keypad, minimum window, entering, light mode"> | <img src="images/keypad-min-entering-dark.png" width="160" alt="Keypad, minimum window, entering, dark mode"> |
| Error | <img src="images/keypad-min-error-light.png" width="160" alt="Keypad, minimum window, error, light mode"> | <img src="images/keypad-min-error-dark.png" width="160" alt="Keypad, minimum window, error, dark mode"> |
| 12-digit entry (the 13th is ignored) | <img src="images/keypad-min-long-light.png" width="160" alt="Keypad, minimum window, long, light mode"> | <img src="images/keypad-min-long-dark.png" width="160" alt="Keypad, minimum window, long, dark mode"> |

| State | What changes | Why |
|---|---|---|
| Entering a number | The digits. The key reads `C` | `C` says it clears this entry only ([story 003](../stories/003-correct-an-entry.md)). |
| Pending operator | The operator key is highlighted, the caption shows `2 +` | The person sees what will happen next. |
| Result shown | Caption shows the whole expression and `=`, result shows the answer | The working sits beside the answer ([story 002](../stories/002-calculate-and-continue.md)). An operator continues from the result. |
| Error | The caption keeps the expression, the result shows the reason in red | The working and the reason are both visible ([story 006](../stories/006-recover-from-a-failure.md)). |

## Verify

The prototype's self-test, `Calculator --selftest`, ran 70 checks, all passing: 34 on the engine and the stories, 8 on layout and 28 on contrast. The engine checks cover `2 + 3 × 4`, continuing from a result, `C` and `AC`, `±`, `50%`, `200 + 10%`, typed `2+3` with Enter, `8 ÷ 0`, a fresh entry after an error, `0.1 + 0.2`, the 12-digit cap, a replaced operator, and the cases the review found (see [External review](#external-review)).

### Contrast

Computed from the colours in the Swift file (WCAG), by the self-test.

| Pair | Light | Dark |
|---|---|---|
| Digit glyph on digit key | 10.6:1 | 12.6:1 |
| Function glyph on function key | 8.5:1 | 8.5:1 |
| Operator glyph on operator key | 5.0:1 | 5.0:1 |
| Pending glyph on white | 5.0:1 | 5.0:1 |
| Error text on the page | 5.1:1 | 6.4:1 |
| Caption text on the page | 4.6:1 | 7.3:1 |
| Focus ring (best of white and black) on keys and the page | 5.0:1 or more | 5.0:1 or more |
| Pressed glyphs (key darkened 20 %) | 5.6:1 or more, 3.1:1 for the pending glyph | 5.6:1 or more, 3.1:1 for the pending glyph |

## External review

One independent design review (Opus, high effort), briefed with the files and no conclusions. It built the prototype, re-rendered every image and found all 24 byte-identical to the current Swift. Its findings and what was done:

| Finding | Disposition |
|---|---|
| The caption failed contrast in light mode (3.05:1, system secondary colour) | **Fixed.** Explicit caption colours, now 4.6:1 and 7.3:1, measured. |
| No key showed a focus ring (container setting hid it) | **Fixed in the code**, a two-tone ring (option 12). Not seen in a live window. |
| `%` put exponent text into the editable entry: `0.001%` then `2` showed `1e-52`; `0.001%.` then `+3=` gave 0 | **Fixed.** A computed entry is replaced by the next digit or dot, cleared by Backspace, and `+` never drops it. Self-test covers each. |
| `-5%` gave 0 | **Fixed.** A leading minus starts a negative number. |
| After `2 +` the display showed `0` | **Fixed.** It shows `2`. |
| `±` or `%` on a result left a stale caption | **Fixed.** The result moves into a new entry, with no caption. |
| The 15-digit cap exceeded the 12-digit display; captions showed `1.23456789012e14` | **Fixed.** Cap is 12, and operands show as typed. |
| Caps Lock, the numeric keypad and keypad Enter were ignored | **Fixed in the code** (only Command, Control and Option now block typing; keypad Enter evaluates). Not tested live. |
| Wrong or overstated claims (check counts, C1, the 320 × 380 sentence, a 300-wide row, no iPad 11") | **Corrected** on this page. |
| No design for hearing result changes; `AC`/`C` and `±` labels lacked their visible text; pressed state unmeasured | **Partly fixed.** The result has the `updatesFrequently` trait and keys accept their visible text as a voice label, and pressed contrast is measured. Not tested with a screen reader or Voice Control. |
| The index carried only the `%` question | **Fixed.** See the [index](../index.md). |
| Fixed glyph and result sizes, and keys too large on iPad 13" | **Fixed** (option 11), with a remaining limit below. |
| Smaller points: a comment said "a fifth", key labels had a no-op scale factor, why custom styling | **Fixed** or explained in option 12. |
| A malformed expression is reported as "too large" | **Open, out of scope.** The keypad cannot build one; the agent operation reports its own error. |


## Handoff specs

Judgement; nothing here was built or tested outside SwiftUI.

- **Responsive:** the layout rule above, with a 320 × 480 minimum.
- **Platform controls:** each key is a SwiftUI `Button` with a custom style; the grid is a `Grid`; the display is two `Text` views with `minimumScaleFactor`. A UIKit port would use `UIButton` with a filled configuration, a `UIStackView` grid and `adjustsFontSizeToFitWidth`, which is also the shape the later `uikit-lit` port expects.
- **Keyboard:** digits, `+ - * / x`, `.`, `%`, Return, keypad Enter and `=` to evaluate, Backspace to remove a digit, Escape for all clear. Tab and Space use the platform's focus, drawn by a two-tone ring.
- **Assistive technology:** every key has an accessibility label (`Divide`, `Multiply`, `Minus`, `Plus`, `Equals`, `Plus or minus`, `Percent`, `Clear entry` or `All clear`, `Decimal point`); the result and the caption have `Result` and `Calculation` labels and values; the result carries the `updatesFrequently` trait, and every key also accepts its visible text as a voice label. The pending operator is marked selected. Not tested with a screen reader or Voice Control.

## Known limits and decisions needed

These need the product owner, or testing with people, before the design is final.

1. **The `%` behaviour** beyond story 004's wording (see [Develop, option 7](#7-what-the--key-does-after-an-operator)). Approve, or restrict `%` to the decimal conversion.
2. **The operator colour.** A darker orange passes contrast and changes the platform look. The alternative is the platform orange with a black glyph. Decide which.
3. **Key boundaries against the page** are 1.8:1 (digits, light), 2.2:1 (functions, light) and 1.7:1 (digits, dark), below the 3:1 non-text guideline. Each key is identified by its label, so this is a judgement call under WCAG 1.4.11. It has not been tested with low-vision users.
4. **Text scaling.** Sizes are fixed points and the result shrinks to fit, so a larger system text size is not designed for. The question remains open in the [index](../index.md).
5. **Why a key press failed.** If a key press fails the story says the display keeps the last value, but the prototype has no failure path to design it against.
6. **Very large and very small results** appear in exponent form (such as `9.99999999998e23`), which is hard to read and to hear. Not designed.
7. **`±` after an operator and repeated `=`** are not designed. Today `±` after an operator does nothing and a second `=` does nothing.
8. **Tall keys on iPad in portrait.** With the keypad capped at 600 pt, iPad 13" keys are 134 × 228 pt. The result is 75 pt against them. Whether to cap the height too is a visual call.
9. **The focus ring, announcements and voice labels** are in the code and measured where numbers apply, but nobody has seen or heard them in a live window.
10. **Not tested with people or on devices:** everything above. No usability test, VoiceOver pass, iOS or iPadOS render, or hardware-keyboard pass was done.

## Related

- Story: [Open Calculator](../stories/001-open-calculator.md)
- Story: [Calculate and continue](../stories/002-calculate-and-continue.md)
- Story: [Correct an entry](../stories/003-correct-an-entry.md)
- Story: [Change a sign or convert a percentage](../stories/004-change-sign-or-percentage.md)
- Story: [Calculate with the keyboard](../stories/005-calculate-with-keyboard.md)
- Story: [Recover from a calculation failure](../stories/006-recover-from-a-failure.md)
- Decision: [Match arithmetic results across entry points](../decisions/001-match-arithmetic-results.md)
- Decision: [Fit visible results to the window](../decisions/003-fit-results-to-the-window.md)
- Design: [Agent calculation](002-agent-calculation.md)
