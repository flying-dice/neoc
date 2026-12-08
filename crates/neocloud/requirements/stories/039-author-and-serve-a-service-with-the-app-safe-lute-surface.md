---
type: story
importance: "Must have"
---

# Author and serve a service with the app-safe Lute surface

As an app developer, I want to scaffold a service, deploy it to a fresh node and use Lute's hashing and neoc's encoders behind NeoCloud's platform names, so that a real request is answered from code I wrote and only what I was granted.

Alpha item A5 of the [release plan](../../../../plans/alpha-beta-rc1.md). The app-safe surface is a decision: [Name the platform modules `@neocloud/*` and offer only Lute's digests](../decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md).

## Acceptance criteria

- A scaffolded app (`neocloud init`) deployed with `--grant-declared` to a fresh node reachable on loopback serves from the revision the deploy command printed: the node lists that revision as live and the app reports it as the revision it runs. A node started locally listens on `127.0.0.1` only; a node in a container may listen on all of its own interfaces, and is checked by where its published address reaches it.
- That app's counter, kept in KV, is the same after the node restarts: the revision is unchanged and the next hit continues the count.
- An app granted `@lute/crypto`, `@neoc/hex` and `@neocloud/http` answers an HTTP request for the SHA-256 of `abc`, hex-encoded, with `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`.
- The same app with `@lute/crypto` withheld does not answer with a digest: the request fails and the app's log says `@lute/crypto isn't granted to <app>` and how to grant it. With `@neocloud/http` withheld the app does not load. Granting the module again restores the answer.
- `@neocloud/<name>` and `neocloud:<name>` are one module: a grant, a declaration or a `require` by either name counts for both. A manifest that lists a module under both names is refused as listing it twice, like any duplicate.
- An app granted `@lute/crypto` is offered its `digest` and `hash` only: `secretbox` and `password` are absent, so no call can hash a password at Lute's 1 GiB cost outside the VM's memory limit.
- No other `@lute/*` module is offered (`@lute/process`, `@lute/fs`, `@lute/net`, `@lute/vm`, `@lute/luau`, `@lute/io`, `@lute/task`, `@lute/time`, `@lute/system`): declaring or granting one is refused naming it, and `require` of one fails even in an app granted every module the node offers (the roster the node itself lists).
- A name under `@neocloud/` that NeoCloud does not provide is refused at deploy and at `require`, naming the module.
- A module written with its scope in another case (`@LUTE/crypto`, `@NeoCloud/http`, `@NEOC/hex`) is the module it loads: one grant covers every spelling, no spelling is served without that grant, and a manifest or a scan of the code reads it as the same module, so the grants a template or a rollback needs are the same whichever way it is written.

**Status today:** criteria 1 to 9 met on 2026-12-08, on a snapshot of HEAD plus only A5's changes (isolated from other workers' unfinished edits). Focused: `spec/neocloud/test_039_author_and_serve_a_service.luau` passes 8 of 8. Broader: the full `spec/neocloud` run passes 321, fails 0 and skips 13 (Docker, Valkey, Kafka and network services), and the targeted native-module (`test_014`, 5 of 5), module-pages (`test_012_013`, 12 of 12) and examples (`test_examples`, 1 of 1) specs passed with `cargo` on the path. Review found that a scope written in another case (`@LUTE/crypto`) skipped the grant check and was served ungranted; criterion 9 and its regression cover it (red: `evidence/a5-review-red.out`, green: `evidence/a5-review-green.out`). The manual run on a fresh loopback node at port 18115 is in `evidence/a5-manual.out`. The revocation wording and the catalog-count change made after those runs were re-checked by the focused spec and the sandbox tests only.

## Notes

- `@neocloud/*` is the name NEOC-751 gives the platform modules ([neoc decision 033](../../../neoc/requirements/decisions/033-native-modules-are-required-through-luau-aliases.md)). Until that rename reaches storage, the catalog and stored grants keep the `neocloud:` form and `@neocloud/` is accepted wherever a name is.
- Persistence and the revision are checked on a fresh node with its own data directory, never on one that has served before.
- Hosting the vendored native library (Skills) is [A6](../../../../plans/alpha-beta-rc1.md); this story needs no native module.

## Related

- Story: [Start an app from a template](009-start-an-app-from-a-template.md)
- Story: [Start with no modules and grant what an app needs](011-start-with-no-modules-and-grant-what-an-app-needs.md)
- Story: [Run one node with no external services](001-run-one-node-with-no-external-services.md)
- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
- Decision: [Name the platform modules `@neocloud/*` and offer only Lute's digests](../decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md)
