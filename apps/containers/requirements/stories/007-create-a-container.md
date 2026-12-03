---
type: story
importance: "Must have"
---

# Create a container

As a person who wants to run an image, I want to create a container from a form, so that I can run something without a command line.

## Acceptance criteria

- New Container opens a full-window form with Cancel and Create; Create is unavailable until the image is filled in.
- The form covers image, name (optional), command, entrypoint, environment, ports (host address, host port, container port, TCP or UDP), Publish Every Exposed Port, mounts (folder or volume, read-only), network, restart policy with Retries, labels, working folder, user and host name.
- Start Now is on by default; when it is off the container is created and not started.
- Blank rows are dropped, not reported.
- An image Docker does not hold is pulled first. If the container cannot be created and started, nothing is left behind.
- A refusal from Docker appears in a banner at the top of the form (“Couldn’t create “web”:” and Docker’s words) and the typed values stay.
- Environment values in the form are dots until the person chooses Show Values.
- After Create the new container is open in the inspector.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Field errors beside the field; Docker refusals in a banner](../decisions/008-field-errors-beside-the-field.md)
