---
type: story
importance: "Must have"
---

# Browse names

As the person who runs my home network, I want to see every name the server answers for and its address, so that I can check what machines are called.

## Acceptance criteria

- Names lists one row per name and address, sorted by name, then by address, with natural number order (host2 before host10).
- Each row shows the name, the address, and a note "Also *.name" when the name answers for everything under it.
- A name with several addresses appears once per address; the count above the list says how many names and how many addresses ("6 names, 7 addresses").
- Choosing a row opens that name beside the list (or on its own screen when the window is narrow), showing what the server answers: the name and, when set, *.name, each with the address.
- A name with other addresses lists them in the detail; choosing one opens it.
- With no names the list explains what a name is and offers Add Name.

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Decision: [Sidebar, list and detail that collapse to a stack](../decisions/006-sidebar-list-detail-that-collapses-to-a-stack.md)
