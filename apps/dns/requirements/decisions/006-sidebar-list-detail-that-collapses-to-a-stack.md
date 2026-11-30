---
type: decision
decided_on: 2026-11-30
---

# Sidebar, list and detail that collapse to a stack

The first column is the sidebar (Overview, Log, Names, Settings). Names and Settings open a list column and a detail column; Overview and Log use one wide pane. From 900 points wide there are three columns; from 700 the sidebar hides behind a button; below 700 the columns become a stack with back buttons.

## Rationale

A person moves between the server's health, the names and the settings; the three-tier pattern keeps a long list of names beside the one being read. This follows the pattern of the finished Skills window and the iPadOS Settings and Files apps. Judgement, not tested with people.

## Related

- Story: [Browse names](../stories/003-browse-names.md)
- Story: [Change the port, upstream servers and logging](../stories/007-change-the-port-upstream-servers-and-logging.md)
- Story: [See whether the server is answering](../stories/001-see-whether-the-server-is-answering.md)
- Design: [DNS window](../designs/002-dns-window.md)
