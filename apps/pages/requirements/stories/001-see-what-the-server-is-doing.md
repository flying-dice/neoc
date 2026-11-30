---
type: story
importance: "Must have"
---

# See what the server is doing

As a person using VOS, I want to see at a glance whether my sites are being served, so that I know whether anyone on my network can reach them.

## Acceptance criteria

- The status is visible from every screen that names a section (the sidebar on a wide window, the first screen on a narrow one) as a dot and a label, never colour alone.
- With no sites it says "No sites yet"; with sites that are all off, "Every site is off"; with enabled sites whose folders are all missing, "Nothing to serve".
- When the server is serving as configured it says "Serving 1 site" or "Serving N sites", counting only sites that are on and whose folder exists.
- While the server is being rebuilt it shows a spinner with "Restarting", or "Turning off" when nothing is left to serve.
- When the server is not serving as configured it says "Running with older settings", "Keeps restarting" or "Not running", with an amber or red dot.
- At widths where the sidebar is hidden, the status stays in view as one line above the content.
- Every site shows as "Not served yet", not served, while the server is being rebuilt.
- The status also names which Docker the server runs on.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Every change rebuilds the server; no site on means no server](../decisions/002-every-change-rebuilds-the-server.md)
- Decision: [Say what is wrong, and offer one way to try again](../decisions/006-say-what-is-wrong-and-offer-try-again.md)
