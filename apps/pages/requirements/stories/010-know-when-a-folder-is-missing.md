---
type: story
importance: "Must have"
---

# Know when a folder is missing

As a person using VOS, I want to see which sites have lost their folder, so that I know why a site is not served.

## Acceptance criteria

- An enabled site whose folder is missing (or is a file) shows a warning triangle beside its name and the reason as its row's last line.
- Its detail marks the switch with the triangle and explains in red: the reason, then that the site is not served until the folder is back.
- The site is not counted as served and is left out of the server's configuration; other sites keep being served.
- A site that is off is not marked, because nothing is expected of it.
- Folders are checked only when Docker runs on this machine.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Ask about folders only on this machine's Docker](../decisions/007-ask-about-folders-only-on-this-machines-docker.md)
