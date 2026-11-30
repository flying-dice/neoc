---
type: story
importance: "Must have"
---

# Browse sites

As a person using VOS, I want to see every site I have set up with its folder and how it is reached, so that I can tell them apart without opening each.

## Acceptance criteria

- Sites are listed alphabetically, ignoring case, with a count above the list ("9 sites").
- Each row shows the name, the folder, and either the addresses (when the site is on and served), "Off", "Not served yet" or the reason its folder is missing.
- Each row has its own on/off switch, at least 44 by 44 points.
- The open site stays highlighted in the list.
- With no sites, the list explains that a folder of this machine can be added as a site, and offers Add Site.
- The list refreshes without action when the server's state or the sites change.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Sidebar, sites and one site: three columns that collapse to a stack](../decisions/005-sidebar-sites-and-one-site.md)
