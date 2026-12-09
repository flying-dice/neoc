---
type: design
---

# Console: Environment modules

## UX mockup

First sketch to settle intent; it is not the prototyped design.

```text
notes > Environment
Variables   GREETING = hello                          [ Add ]
Secrets     API_KEY  (write-only)                     [ Set ] [ Delete ]
            (variables ship with a revision; secrets apply at once)

Modules                                               [ Add module ]
  neocloud:http   granted                             [ Remove ]
  neocloud:kv     granted                             [ Remove ]
  neocloud:sql    declared, PENDING   (notice: [ Grant requested modules ])
  hello_native    granted (native)                    [ Remove ]

+--- Add module ----------------------------------------+
| [ search modules... "ha" ]                             |
| Platform   neocloud:cache  neocloud:cron  ...          |
| neoc       @neoc/hash  @neoc/time                      |
| Native     fast_hash   (from the app's .app.ntar)      |
|                              [ Cancel ]                |
+--------------------------------------------------------+
```

- The list shows only what the app declares or has been granted, never every module on the platform.
- Remove is a trash button that opens a confirmation naming the app and the module and what stops working; Cancel leaves everything as it was.
- Under the list, a compact history shows each grant and revoke with who or what made it (`mcp`, `console`, `cli`, `dev`, `install`) and when, newest first.
- Add module is a dialog with a search box and groups (Platform, neoc, Lute, Native; neoc's built-in modules are one group since they became `@neoc/*`, story 030 M5); typing narrows the groups by name or summary, and modules the app already has are left out.
- A native module is listed under Native only when a node offers it; since NEOC-728 none does, so the group is empty and granting one is refused ([decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md)).

## Notes

Needs the prototype stage (see the index Open Questions).

## Related

- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
- Story: [Review and change an app's modules on the Environment page](../stories/012-review-and-change-an-app-s-modules-on-the-environment-page.md)
- Story: [Decide on modules when I deploy directly](../stories/013-decide-on-modules-when-i-deploy-directly.md)
- Story: [Install native modules on a node](../stories/014-install-native-modules-on-a-node.md)
- Story: [Manage one app in the console](../stories/032-manage-one-app-in-the-console.md)
- Decision: [Deny every module by default (zero trust)](../decisions/011-deny-every-module-by-default.md)
- Decision: [Install native modules by the operator only](../decisions/014-install-native-modules-by-operator-only.md) (superseded by [decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md))
- Decision: [Let direct deploys propose and people decide](../decisions/015-let-direct-deploys-propose-and-people-decide.md)
