---
type: story
importance: "Must have"
---

# Use a narrow window

As a person with a small window, I want every function to stay available, so that I can end a program from a phone-sized window.

## Acceptance criteria

- Below 700 points wide the window shows one column at a time: sidebar, list, inspector, with a back button named for where it goes.
- From 700 to 899 points the sidebar hides behind a button and the list and inspector share the width.
- From 900 points all three columns show.
- A narrow window opens on the list, as a wide one does, with the sidebar one back-step away.
- Every function (search, sort, interval, inspect, follow, end) is reachable at 360 by 420 points, and the two end buttons stack when they do not fit side by side.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Sidebar, list and inspector: three columns that collapse to a stack](../decisions/006-three-columns-that-collapse-to-a-stack.md)
