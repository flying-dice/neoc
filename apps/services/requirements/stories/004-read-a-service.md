---
type: story
importance: "Must have"
---

# Read a service

As a person checking a service, I want to see its state, settings and exactly what it runs, so that I can trust what the machine will do.

## Acceptance criteria

- The detail shows the name, the state in words with the manager's detail text, and a Settings group (Start Automatically, Restart policy, Description).
- A read-only Definition group shows Program, Arguments, Working Directory, Environment, Runs As and Defined In.
- A setting the service manager cannot hold at all reads “Not Supported”; one it can hold but did not report reads “Not Available”.
- A service with no description shows “None”; no arguments or environment shows “None”.
- With nothing chosen the detail says “No service selected”.

## Related

- Design: [Services window](../designs/002-services-window.md)
- Decision: [Show settings the manager cannot change](../decisions/007-show-settings-the-manager-cannot-change.md)
- Decision: [Say state in words, not colour alone](../decisions/003-say-state-in-words.md)
