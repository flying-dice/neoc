---
type: story
importance: "Must have"
---

# Register a service

As a person adding a background program, I want to register it with the service manager, so that it can run on its own.

## Acceptance criteria

- The plus button opens a form with Name, Program, Arguments (one per line), Description, Working Directory, Environment (NAME=value, one per line), Start Automatically, Restart and Restart Delay.
- Register stays disabled until Name and Program both have text.
- The program must be a full path (a leading `/` or a drive letter); the name must start with a letter or digit and then use letters, digits, `.`, `_` or `-` (it becomes part of a file path), be unused and be at most 200 characters; the program at most 4,000; the description at most 1,000; the delay a whole number of seconds from 0 to 86,400. Each problem is one sentence under the group, and the field is red.
- A field the manager does not keep (the restart delay, for example) reads “Not Supported”, is ignored and is not stored.
- On success the new service is created stopped, the form closes, any search or filter that would hide it is cleared and it is selected.

## Related

- Design: [Services window](../designs/002-services-window.md)
- Decision: [Registering does not start the service](../decisions/006-registering-does-not-start.md)
- Decision: [Never raise administrator rights](../decisions/008-never-raise-administrator-rights.md)
