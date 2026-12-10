---
type: story
importance: "Should have"
---

# Contribute a built-in module

As a contributor to neoc or neocloud, I want a template for adding a built-in module to the runtime I am extending, so that it ships with that runtime under its existing permission rules.

## Acceptance criteria

- The repository provides a contribution template and guide for each runtime, linked from its requirements index.
- Following each template produces a reference module that builds and loads with that runtime's normal registration and grant. The module is refused without its grant.

Each runtime keeps its skeleton and registration changes in its own `contributor-template/` directory. Apply the template in a development checkout to build a throwaway `greeting` module. The standalone test runs a script twice. The cloud test calls the same HTTP handler with and without the app's module grant.

**Verified on Linux x86-64.** The standalone scenario observed the named refusal and then the greeting from the granted module. The cloud scenario deployed a handler, observed its permission error, granted the module through the HTTP API and received the greeting. CI applies the templates after testing the stock runtimes.

## Related

- [Built-in module catalogue and the script environment](../designs/006-built-in-module-catalogue.md)
- [Deny modules by default](../decisions/002-deny-modules-by-default.md)
- [neocloud module permissions](../../../neocloud/requirements/decisions/011-deny-every-module-by-default.md)
