---
type: decision
decided_on: 2026-11-30
---

# Confirm every ending, and say what it does

Both actions ask for confirmation in an alert that names the program and says what happens: Terminate, that the program may save or ignore the request; Force Terminate, that it cannot save and cannot be undone. Cancel leads, the confirming button trails, Escape cancels. Only Force Terminate's confirming button is red, in regular weight, with Cancel bold and holding Return; Terminate's confirming button is bold.

## Rationale

Ending a program is uncommon and cannot be undone. Apple's alert guidance asks for a destructive style only on an action the person did not choose deliberately, which would argue for no red at all (Reviewed against the HIG, Judgement on the outcome). The vos styleguide outranks Apple here: `MODAL-12` requires a destructive alert to have a red confirm and Cancel holding focus, and `MODAL-13` makes the likely answer of a non-destructive alert bold. So Force Terminate is red and Terminate is not (it loses nothing by itself), and the question is closed (Reviewed).

## Related

- Story: [Ask a program to quit](../stories/007-ask-a-program-to-quit.md)
- Story: [Force a program to stop](../stories/008-force-a-program-to-stop.md)
- Design: [Processes window](../designs/001-processes-window.md)
