---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Grant a template's modules when it is created

Creating an app from a template in the console gives it the modules the template's code requires and declares, recorded as granted by `console`. A directly deployed app, and a catalog release, are not granted anything this way.

## Rationale

The template ships in the binary and the person chose it, so it should run at once. It sits against "a deploy cannot give itself power", which the index asks about.

## Related

- Story: [Start an app from a template](../stories/009-start-an-app-from-a-template.md)
