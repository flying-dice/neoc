---
type: story
importance: "Must have"
---

# Add a site

As a person using VOS, I want to add a folder of this machine as a site, so that others on my network can read it in a browser.

## Acceptance criteria

- Add Site opens a sheet with Name, Folder, Port and Hostnames, and a footer that explains them.
- Add stays unavailable until the name and folder are filled and there is a port, a hostname or both; a blank field is not an error.
- The port is checked as typed: anything but a whole number from 1 to 65535 shows "The port is a number from 1 to 65535, like 8081." under the form, and marks the Port field.
- Each of these is refused with one sentence under the form and the offending field marked: a name over 80 characters; a folder that is not an absolute path, is the disk's root or is over 1024 characters; a hostname with a character other than letters, digits, hyphens and dots; more than 20 hostnames; a port that is the shared port or another site's port; a hostname that another site has.
- Hostnames are lowercased, de-duplicated and sorted, and a trailing dot is dropped; commas and spaces both separate them.
- On this machine's Docker, Add is refused with "The folder is not there." or "That is a file, not a folder." on the folder, and the sheet stays open with what was typed.
- Once added, the site is on, selected and shown, any search is cleared, and the server is rebuilt.
- Add Site is unavailable while a change is in flight, and with 100 sites.
- A hostname over 253 characters, or with a part over 63, is refused with a sentence naming that limit.
- A folder that resolves to the disk's root (for example `/Users/..`) is refused like `/`.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Every change rebuilds the server; no site on means no server](../decisions/002-every-change-rebuilds-the-server.md)
- Decision: [A site needs a port, a hostname or both](../decisions/004-a-site-needs-a-port-a-hostname-or-both.md)
- Decision: [Ask about folders only on this machine's Docker](../decisions/007-ask-about-folders-only-on-this-machines-docker.md)
- Decision: [Field errors sit under the form, with the field marked](../decisions/011-field-errors-sit-under-the-form.md)
