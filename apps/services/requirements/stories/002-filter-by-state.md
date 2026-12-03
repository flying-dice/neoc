---
type: story
importance: "Must have"
---

# Filter by state

As a person looking for a problem, I want to see only running, stopped, failed or automatically started services, so that I can go straight to the ones that matter.

## Acceptance criteria

- The sidebar lists All Services, Running, Stopped, Failed and Start Automatically, each with a count that matches its list.
- Running includes services that are starting. Paused, stopping and unknown services appear under All Services only.
- Start Automatically lists only services that report they start automatically; a service that does not report it is not listed.
- Choosing a filter shows its list; if the open service is not in it, the detail closes. After a change on the open service it stays listed until another service, filter or search is chosen, so its row may be listed although the filter's count does not include it.
- A filter with nothing in it says “No service is <filter> right now.”

## Related

- Design: [Services window](../designs/002-services-window.md)
- Decision: [Filters, services, service: three columns that collapse to a stack](../decisions/005-filters-services-service-three-columns.md)
- Decision: [The open service stays listed after a change](../decisions/009-the-open-service-stays-listed.md)
