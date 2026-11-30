---
type: story
importance: "Should have"
---

# Manage networks

As a person connecting containers, I want to see, create and remove networks, so that containers reach each other as intended.

## Acceptance criteria

- Networks lists each network with its driver, subnet and how many containers are on it.
- New Network takes a name, driver, subnet, gateway, Internal and Attachable, and labels.
- A subnet must look like `10.20.0.0/16`; a gateway needs a subnet and must lie inside it.
- Docker’s own networks show no Remove and say they cannot be removed.
- A network with a running container is refused, naming the container.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Destructive actions ask once](../decisions/004-confirm-destructive-actions-once.md)
