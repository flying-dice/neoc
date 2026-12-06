---
name: swift-prototypes
description: Design a product screen as a single-file SwiftUI prototype, apply a real design process (success criteria, compared options, tested behaviour, independent design review), render every design image from that Swift file at each device size in light and dark, and write the designer handover into a requirements vault. Use when asked to prototype, design, or hand over a UI for a requirements/ vault. Always prototype in Swift; the images in the design come only from it.
---

# Swift prototypes

Build the design as a Swift prototype people can run, then prove it. Every image in the design is rendered from that Swift file, never drawn, mocked up or captured from anything else. Produce a handover that says why, with evidence, and says plainly what was not tested.

`uikit-lit` (https://github.com/flying-dice/uikit-lit) is the intended web target for the finished design, as a port of UIKit to Lit. It is not complete, so do not prototype in it and do not build design images from it. Prototypes are Swift only.

## Rules

1. **Product design is separate from the current implementation.** Do not read the app's `src/`, `server/`, `openrpc.json`, `dist/`, `e2e/` or other documents written about the implementation to inform or judge the design, unless the user asks for research. A difference from the shipped app is not a defect. Tell every reviewer you brief the same, and name the folders to avoid. Discard review findings that depend on implementation details, and say so.
2. **One Swift file.** `requirements/prototype/<Name>.swift` holds the engine, the views and the app, in SwiftUI with no packages. Build it with `swiftc -parse-as-library -swift-version 5 -O <Name>.swift -o <out>`. Keep the engine (state and rules, no UI) separate from the views so it can be tested without a window. Put the build and run lines in the file's header comment.
3. **Every design image comes from the prototype.** Run `scripts/capture.sh` (it uses the prototype's own `--render`). If an image is wrong, change the Swift and render again; never edit an image, and never keep one the current Swift no longer produces. Re-render all images after any change to the prototype.
4. **Use the platform fully.** Prefer SwiftUI's own controls, system colours, system fonts, SF Symbols, `Grid` and the accessibility modifiers before custom drawing. Custom styling is only for what the platform has no answer for, and the handover says why.
5. **Be honest about evidence.** Label each claim **Measured** (the self-test or a script produced it), **Reviewed** (an independent reviewer found or confirmed it, then it was checked or fixed) or **Judgement** (reasoning, untested). The prototype runs as a macOS app, so say that iOS and iPadOS rendering, Dynamic Type, real-device screen readers and hardware keyboards were not tested unless they were. Do not invent user research, usability findings or history without an artefact.
6. **Do not trust your own first test.** Drive real input, not only the happy path. Synthetic key events go to whichever app is in front, so confirm the prototype's window is frontmost before trusting a result, and never send keystrokes you cannot account for.
7. **Keep scratch out of the vault.** Binaries, raw screenshots and wrapper scripts go in the scratchpad directory, not the vault.

## The prototype's hooks

Give the prototype these launch arguments, so tests and images are repeatable and the same code serves both. [`Calculator.swift`](https://github.com/flying-dice/neocloud-calculator/blob/main/requirements/prototype/Calculator.swift) in neocloud-calculator is the worked example.

| Argument | Does |
|---|---|
| `--selftest` | Runs the engine against every story criterion, prints `PASS`/`FAIL` lines and exits 0 or 1. No window. |
| `--render <png> --size WxH --appearance light\|dark --keys <keys>` | Draws the view at that exact size and appearance to a 2x PNG with `ImageRenderer`, with the engine already fed `--keys`. No window, so sizes larger than the screen work. Exits. |
| `--keys <keys>` | In a live window, starts in the state those keys produce. |

The window's own minimum size lives on the window, not on the view, so a render below it shows what really happens there.

## Process (Double Diamond)

1. **Discover.** Read the index (`fd-plan` describes the vault), stories, decisions and non-functional requirements. List who needs what, the context of use (window sizes, input methods, appearances), known conventions (label as Judgement) and constraints.
2. **Define.** Write 4 to 6 design principles. Write success criteria that are each testable (target sizes, contrast, overflow, story acceptance criteria, keyboard, minimum window size) and tied to a story or NFR.
3. **Develop.** For each real decision, compare options against the criteria and record the verdict. Mark which options were built and tried and which were only reasoned. Build the prototype as you go.
4. **Verify.** Run the checks (see `Verification`). Fix what fails. Record the measured results in tables. Correct any earlier claim the measurements contradict.
5. **Review independently.** Spawn a design reviewer with a fresh brief (see `Reviews`). Record every finding with a disposition: fixed, corrected, out of scope, open, or accepted with a reason. Re-run the checks and re-render the images after fixing.
6. **Hand over.** Write the design page as in `Handover`. Render the images with `scripts/capture.sh` into `designs/images/`. Link the design to its stories and decisions in a closing `## Related` section, as the `fd-plan` skill describes, and run `python3 -I .agents/skills/fd-plan/scripts/check_links.py <vault>` from the repo root until every link resolves. Copy each unresolved product choice into the index's Open questions with a link to the design.

## Verification

The checks below are written for a keypad as the worked example. Derive the real list from the product's stories, NFRs and states.

- **Self-test.** Cover every story criterion, plus the error state, an entry cap, long input, a second operator, and the number formatting. Run it after every change.
- **Live input.** Open the window and drive it through the keyboard and the pointer: a typed calculation, Return, Backspace, Escape, Tab and Space on a focused key. Check the focus ring and that every control has an accessibility label that contains its visible text.
- **Focus and state.** A container-level modifier such as `.focusEffectDisabled()` hides the focus ring on every control inside it, so check the ring on a real key, and draw your own if needed. Test every state that changes colour (pressed, pending, error) for contrast, and every edit path (a computed value, a leading minus, Backspace, `±` and `%` in each phase) in the self-test, not only the happy path.
- **Layout.** Render the minimum supported size, a size below it, landscape, and the largest device, and look at every image. Measure what matters (the smallest key, whether the result fits) from the image or by adding the measurement to the self-test. Do not call a size supported if its keys are smaller than the target.
- **Contrast.** Compute WCAG ratios from the real colours in the Swift file (text 4.5:1, large text and graphics 3:1, focus indicator 3:1), in both appearances and every state (pressed, pending, error, caption).
- **Images.** `scripts/capture.sh <Name>.swift <vault>/designs/images <prefix>` with `MAIN_KEYS` for the main state and `STATES="name:keys …"` for the others (shown at the phone size and the minimum). Default devices: iPhone 393×852, iPhone landscape 852×393, iPad mini 744×1133, iPad 11" 834×1194, iPad 13" 1032×1376, plus the minimum. View the images before embedding them.

## Reviews

Spawn a read-only design reviewer (the `Agent` tool, model `opus`; set effort only if the user asks for a level). Give it the files, not your conclusions, so it is not anchored. Tell it: do not edit the vault, do not read or compare against the app implementation, report prioritised findings with evidence and concrete fixes under a word limit.

Ask: does it meet the stories, decisions and NFRs? Interaction and state-machine edge cases, accessibility (compute real numbers), responsive failures (look at every image), honesty of the handover, process credibility, visual design, and whether it uses the platform's own controls where it could. Ask it to confirm that every image in the handover was rendered from the current Swift.

Verify a few findings yourself before acting. Reviewers can be wrong, and so can your own earlier diagnoses.

## Handover

Write `designs/NNN-<name>.md` as a designer explaining their work, not a description of mockups. Start the file with `type: design` front matter and a `# Title`, then:

1. How it was designed, and what the evidence is worth (the three labels, and what was not done). State that the images are rendered from `prototype/<Name>.swift`.
2. Discover: objective, users and needs, context, conventions, constraints.
3. Define: principles and a table of success criteria with measured results.
4. Develop: one table per decision (options, evidence, verdict).
5. The design: images across all screens in light and dark (`<img src="images/…" width="…" alt="…">` tags with relative paths and a descriptive alt), a measured table of what changes per screen, what never changes, what flexes, behaviour while resizing or rotating, the minimum supported size, and a state table with the reason for each state.
6. Verify: self-test and live-input results, layout table.
7. External review: every finding with its disposition.
8. Handoff specs: responsive rules, the platform controls used, keyboard and assistive technology, and how the Swift maps to UIKit (for the later `uikit-lit` port).
9. Known limits and decisions needed from the product owner. Do not hide a failing or borderline result here; state the number. Copy each unresolved product choice into the index's Open questions with a link to this section, so it does not stop at the handover.
10. `## Related`, last: links to the stories and decisions the design serves.
