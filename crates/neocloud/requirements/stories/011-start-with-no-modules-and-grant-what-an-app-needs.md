---
type: story
importance: "Must have"
---

# Start with no modules and grant what an app needs

As an operator, I want an app to have no module until I grant it, so that a mistake or a malicious app cannot reach anything I did not allow.

## Acceptance criteria

- An app with no grants can run pure Luau and nothing else: `require` of any `neocloud:`, `@neocloud/`, `@lute/` or `@neoc/` module fails with a message saying to declare it in `apis` and grant it.
- An app can use a module when it is granted. A module it declares but is not granted stays pending and its `require` fails.
- A grant belongs to the app and stays across revisions.
- A grant is for one module; there is no grant for a group of modules or for everything.
- Revoking a grant stops the next `require` on every node within 1 second.
- Values the platform hands an app (requests, KV values, SQL rows, queue messages and cache replies as `@neoc/json` handles) need no grant; only `require` is gated, so building documents with `require("@neoc/json")` still needs that grant.
- Every grant, revoke and acceptance is logged for the app with who or what made it (`mcp`, `console`, `cli`, `dev`, `install`).
- Apps are never offered the filesystem, processes, raw sockets, the host environment, Docker, the keyring or raw database drivers. Of Lute's native `@lute/*` modules only the digests of `@lute/crypto` are offered ([decision 041](../decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md), [story 039](039-author-and-serve-a-service-with-the-app-safe-lute-surface.md)).
- A module NeoCloud never offers (`@neoc/compile`, `@neoc/fs`) cannot be declared, granted or required: it is refused naming the module.

**Status today:** criteria 1, 2, 3, 4, 5, 6, 7, 8, 9 met (criterion 6, decided by the user on 2026-12-02: `test_011_zero_trust.py` reads handles with only `neocloud:*` granted, and `@neoc/json` is refused until granted; criterion 7, decided by the user on 2026-12-02: every change is logged as `<who> added to the grants: …` or `<who> revoked …` with `console`, `cli`, `dev`, `mcp` or `install`, and kept in the grant history).

Evidence from the code: (2) corrects the earlier "declared and granted; either alone is not enough": a granted module is usable even when `apis` does not list it (see Open Questions). (5) an app that cannot load without the module stops serving rather than keeping the old VMs. (8) 40 modules are on offer (39 and `@lute/crypto`, which gives an app `digest` and `hash` only); no native module is offered until an app carries its own in its `.app.ntar` (NEOC-768, [decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md)).

## Notes

From the code: every grant records who made it: `console`, `cli`, `dev`, `mcp` or `install` (accepting a release) ([Record who granted each module](../decisions/033-record-who-granted-each-module.md)). The 40 offered modules are 8 platform (also named `@neocloud/<name>`), 5 standard and 26 library ones, and `@lute/crypto`; the vendor (`vnd:`) modules left neoc and are native modules now.

## Related

- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Record who granted each module](../decisions/033-record-who-granted-each-module.md)
- Decision: [Hand platform values to apps without a grant](../decisions/034-hand-platform-values-to-apps-without-a-grant.md)
- Decision: [Let MCP change grants, and log who did](../decisions/037-let-mcp-change-grants-and-log-who-did.md)
