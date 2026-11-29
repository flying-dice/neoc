---
name: f7-prototypes
description: Design a product screen as a single-file Framework7 v8 prototype, apply a real design process (success criteria, compared options, measured verification, independent design and Framework7 reviews), capture screen grabs at every device size in light and dark, and write the designer handover into a requirements vault. Use when asked to prototype, design, or hand over a UI for a requirements/ vault with Framework7.
---

# Framework7 prototypes

Build the design as a prototype people can open, then prove it. Produce a handover that says why, with evidence, and says plainly what was not tested.

## Rules

1. **Product design is separate from the current implementation.** Do not read the app's `src/`, `server/`, `openrpc.json`, `dist/`, `e2e/` or other documents written about the implementation (READMEs, tests) to inform or judge the design, unless the user asks for research. A difference from the shipped app is not a defect. Tell every reviewer you brief the same, and name the folders to avoid. Discard review findings that depend on implementation details, and say so.
2. **One HTML file for our code.** `requirements/prototype/index.html` holds the markup, CSS and JS. Remote assets (Framework7, its icons) may come from a CDN at pinned versions: `framework7@8.3.4` bundle CSS and JS, and `framework7-icons@5.0.5` (a separate package; the bundle has no icons).
3. **Use Framework7 fully and correctly.** Reach for its components, grid, colour variables, dark mode, safe areas, icons and toast before writing CSS. Custom CSS is only for what it has no answer for. The `docs/init-app` page is thin: confirm class and variable names by grepping the downloaded bundle CSS and JS (`curl` the pinned files into a scratch directory), not from memory. Read `references/framework7-v8-quirks.md` first. Every item in it cost real time.
4. **Be honest about evidence.** Label each claim **Measured** (a script produced it), **Reviewed** (an independent reviewer found or confirmed it, then it was checked or fixed) or **Judgement** (reasoning, untested). Do not invent user research, usability findings, history ("I tried X first") without an artefact, or test results. State that user testing, real-device screen-reader and hardware passes did not happen.
5. **Do not trust your own first test.** Run checks against real focus and real events, not only the happy path (a keyboard check that dispatches on `body` missed a focus bug).
6. **Keep scratch out of the vault.** Wrapper pages, raw screenshots and downloaded bundles go in the scratchpad directory, not the vault.

## Process (Double Diamond)

1. **Discover.** Read the index (`product-requirements` describes the vault), stories, decisions and non-functional requirements. List who needs what, the context of use (window sizes, input methods, appearances), known conventions (label as Judgement) and constraints.
2. **Define.** Write 4 to 6 design principles. Write success criteria that are each testable (target sizes, contrast, overflow, story acceptance criteria, keyboard, minimum window size) and tied to a story or NFR.
3. **Develop.** For each real decision, compare options against the criteria and record the verdict. Mark which options were built and tried and which were only reasoned. Build the prototype as you go.
4. **Verify.** Run the checks (see `Verification`). Fix what fails. Record the measured results in tables. Correct any earlier claim the measurements contradict.
5. **Review independently.** Spawn two reviewers, each with a fresh brief (see `Reviews`). Record every finding with a disposition: fixed, corrected, out of scope, open, or accepted with a reason. Re-run the checks after fixing.
6. **Hand over.** Write the design page as in `Handover`. Save the screen grabs into `designs/images/`. Link the design to its stories and decisions in a closing `## Related` section, as the `product-requirements` skill describes, and run `python3 -I .agents/skills/product-requirements/scripts/check_links.py <vault>` from the repo root (for example `apps/calculator/requirements`) until every link resolves.

## Verification

- The checks below are written for a keypad as the worked example. Derive the real list from the product's stories, NFRs and states, and adapt `scripts/measure.py`'s selectors (`.key`, `.calc-display`, `#result`, `.page-content`) and `SIZES` to the prototype's own elements.
- **Acceptance harness.** Copy the prototype to the scratchpad, inject a `<script>` that clicks the real buttons and dispatches real `keydown` events on the focused element, and writes `PASS | name | detail` lines into a `<pre id="out">`. Run `chrome --headless=new --window-size=500,800 --virtual-time-budget=8000 --dump-dom file://…?dark=0` and grep the lines. Cover every story criterion, plus: Enter and Space with a key focused, Backspace, the error state, an unexpected failure (temporarily make an action throw), an entry cap, long input, the focus ring (`:focus-visible` outline), `aria-label` containing visible text, and computed colour contrast. Run in light and dark.
- **Layout measurements.** `scripts/measure.py` builds a page of iframes at exact sizes and prints smallest key, display size, result size, overflow and scroll per size. Include the minimum supported window, a window below it, a square, a wide short one and a tall narrow one. Needs `--allow-file-access-from-files`.
- **Contrast.** Compute WCAG ratios from the real colours (text 4.5:1, large text and graphics 3:1, focus indicator 3:1). Check both modes and every state (pressed, error, caption).
- **Screen grabs.** `scripts/capture.sh` renders the prototype inside an iframe of exact device size and crops it. Needed because headless Chrome will not make a window narrower than about 500 px. Use viewports: iPhone 393×852, iPhone landscape 852×393, iPad mini 744×1133, iPad 11" 834×1194, iPad 13" 1032×1376, plus the minimum window. Capture the main state in light and dark at every size, and the entering, error and long-input states at the smallest and the phone size. View the images before embedding them.
- Give the prototype small demo hooks (`?dark=0|1`, `?keys=…`) so grabs and tests are repeatable. Keep them harmless.

## Reviews

Spawn two read-only reviewers (the `Agent` tool, model `opus`; set effort only if the user asks for a level). Give them the files, not your conclusions, so they are not anchored. Tell each: do not edit the vault, do not read or compare against the app implementation, report prioritised findings with evidence and concrete fixes under a word limit.

- **Design review.** Does it meet the stories, decisions and NFRs? Interaction and state-machine edge cases, accessibility (compute real numbers), responsive failures, honesty of the handover, process credibility, visual design.
- **Framework7 expert review.** Check the prototype against the v8 docs and the actual bundle. List the known quirks (`references/framework7-v8-quirks.md`) and ask it to confirm each, say whether the fix is right, and find others. Ask whether anything hand-rolled has a built-in equivalent.

Verify a few findings yourself before acting. Reviewers can be wrong, and so can your own earlier diagnoses; in the quirks file, one diagnosis was corrected by the Framework7 reviewer and one of the reviewer's checks was disproved by measurement.

## Handover

Write `designs/NNN-<name>.md` as a designer explaining their work, not a description of mockups. Start the file with `type: design` front matter and a `# Title`, then:

1. How it was designed, and what the evidence is worth (the three labels, and what was not done).
2. Discover: objective, users and needs, context, conventions, constraints.
3. Define: principles and a table of success criteria with measured results.
4. Develop: one table per decision (options, evidence, verdict).
5. The design: previews across all screens in light and dark (`<img src="images/…" width="…">` tags, with relative paths and no wikilinks), a measured table of what changes per screen, what never changes, what flexes, behaviour while resizing or rotating, the minimum supported size, and a state table with the reason for each state.
6. Verify: acceptance results, layout table.
7. External review: every finding with its disposition.
8. Handoff specs: responsive rules, Framework7 mapping, keyboard and assistive technology.
9. Known limits and decisions needed from the product owner. Do not hide a failing or borderline result here; state the number. Copy each unresolved product choice into the index's Open questions with a link to this section, so it does not stop at the handover.
10. `## Related`, last: links to the stories and decisions the design serves.
