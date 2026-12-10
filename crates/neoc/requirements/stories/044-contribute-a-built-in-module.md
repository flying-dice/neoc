---
type: story
importance: "Should have"
---

# Contribute a built-in module

As a contributor to neoc or neocloud, I want a template for adding a built-in module to the runtime I am extending, so that it ships with that runtime under its existing permission rules.

## Acceptance criteria

- The repository provides a contribution template and guide for each runtime, linked from its requirements index.
- Following each template produces a reference module that builds and loads with that runtime's normal registration and grant. The module is refused without its grant.

The first executable scenario checks that each contributor can reach its template from the corresponding index. The build and permission proof follows when the templates exist.

## Related

- [Built-in module catalogue and the script environment](../designs/006-built-in-module-catalogue.md)
- [Deny modules by default](../decisions/002-deny-modules-by-default.md)
- [neocloud module permissions](../../../neocloud/requirements/decisions/011-deny-every-module-by-default.md)
