---
type: story
importance: "Must have"
---

# Understand a refused or failed change

As a person whose change did not work, I want to know why and whether anything changed, so that I can fix it or try another way.

## Acceptance criteria

- A refused change leaves the service exactly as it was.
- A banner on the service's detail is titled by what happened (Not Allowed, Didn’t Work, Not Supported, Check the Details, Service Not Found) and carries one sentence.
- A refusal for lack of administrator rights says the app does not raise rights on its own.
- A change made in several steps that stopped part-way says part of it may already have been made.
- The banner stays until it is dismissed or the next change on that service succeeds.
- In the register form the same banner shows above the fields and every typed value is kept.

## Related

- Design: [Services window](../designs/002-services-window.md)
- Decision: [A refused change leaves the service as it was](../decisions/004-a-refused-change-leaves-the-service-as-it-was.md)
- Decision: [Never raise administrator rights](../decisions/008-never-raise-administrator-rights.md)
