---
type: decision
decided_on: 2026-12-08
---

# Name the platform modules `@neocloud/*` and offer only Lute's digests

Taken for Alpha item A5, within the scope the release plan gives it ("expose the app-safe Lute functions and reserved platform names the app needs"); the owner can overrule it.

1. **`@neocloud/<name>` is accepted for every platform module** (`@neocloud/http` for `neocloud:http`) in a manifest, a grant, a deploy's `grant` and an app's `require`. The two spellings are one module. The catalog, the stored grants and the stored manifests keep the `neocloud:` form, which is also the name the views show: [no migration is owed](035-owe-no-migration-before-the-first-release.md), and keeping one stored form leaves every existing grant, revision and answer as it was. Flipping the stored form is the rest of [NEOC-751](https://flying-dice.atlassian.net/browse/NEOC-751).
2. **`@lute/crypto` is offered with `digest` and `hash` only.** An app granted it gets a frozen table of those two. `secretbox` and `password` are withheld: `password.hash` is Argon2id at libsodium's sensitive cost (1 GiB, four passes) in native code, outside the VM's memory limit and its time budget, so one call could exhaust a node. `@neoc/crypto` already serves apps that need encryption.
3. **No other `@lute/*` module is offered.** They stay linked into every node and refused to every app, as before: `@lute/process` could end the node, `@lute/net` open sockets, `@lute/fs` and `@lute/luau` read the disk, `@lute/vm` start a child VM.

## Rationale

A5 needs a real request hashed with Lute's `@lute/crypto`, encoded by `@neoc/hex` and answered through `@neocloud/http`, then repeated with a grant withheld. Digests are pure functions of their input, so they add no host access; the rest of the module's surface is justified by no story. Accepting the reserved name as an alias gives apps the final spelling now without a change to anything stored.

## Related

- Story: [Author and serve a service with the app-safe Lute surface](../stories/039-author-and-serve-a-service-with-the-app-safe-lute-surface.md)
- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
- Decision: [Deny every module by default (zero trust)](011-deny-every-module-by-default.md)
- Decision: [Owe no migration before the first release](035-owe-no-migration-before-the-first-release.md)
