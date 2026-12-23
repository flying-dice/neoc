---
type: decision
status: proposed
---

# A Luau module goes to another VM as it is, not required again

Proposed, for review. A script's function that a library calls runs in one of several VMs. A module it had captured was required again in each: its top level ran again, so `local cache = Map.new()` in a module made one cache for each VM, without a word. A connection it opened was opened in each. The same object captured directly by the function was shared.

**A Luau module is taken along as a captured function is.** Its functions are made again from their source with what they captured, and its top level does not run again.

| What the module holds | In the other VMs |
|---|---|
| A Rust object that threads may share | The same object |
| A table, a buffer, a variable that is assigned again | The VM's own, starting as it was when the function was moved |
| Another Luau module | Taken along, the same way |
| A native or built-in module | Required there: it has nothing of the script's |
| Anything that belongs to one thread | An error that names it, when it is used |

What the moved function itself captured keeps the stricter rule: a table that can be changed, or a variable that is assigned again, is refused by name.

## Why this one

| Considered | Why not |
|---|---|
| A named place, `shared("cache", make)` | It has to be known about. The obvious `local cache = Map.new()` would still be one for each VM, silently. |
| Refuse modules whose tables can be changed | Most Luau libraries keep a table or a counter of their own (a parser's position, a memo), and each VM having its own is right for them. |
| Require again, then put the shared objects in | The top level still runs in each VM, with what it opens and starts. |

## Consequences

- A module that needs something of its own for each VM makes it on first use: `local conn; function M.conn() conn = conn or open(); return conn end`.
- An object for one thread only that a module made at its top level was made again in each VM. Now using it there is an error.
- A Luau module that the moved function itself requires, when it runs, still runs in each VM: require it outside.
- Values that hold each other more than 100 deep, such as a long linked list, are refused, or in a module raise an error where they are used.
- A table that is changed after the function has been moved is not seen by the others, as before.

## Related

- [Story 010](../stories/010-use-a-native-module.md), criteria 26 and 27
- [Decision 044](044-one-way-to-wait.md)
