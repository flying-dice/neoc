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
| Library    lib:hash                                    |
| Standard   std:time                                    |
| Vendor     vnd:toml                                    |
| Native     fast_hash   (installed on this node)        |
|                              [ Cancel ]                |
+--------------------------------------------------------+
```

- The list shows only what the app declares or has been granted, never every module on the platform.
- Remove is a trash button today and acts at once; a confirmation naming the app and module is intended.
- Intended (decided by the user): a per-app history of module changes with who or what made each (`mcp`, `console`, `cli`, `dev`, `install`).
- Add module is a dialog with a search box and groups (Platform, Standard, Library, Vendor, Native); typing narrows the groups by name or summary, and modules the app already has are left out.
- A native module is listed under Native only when installed on a node; granting one a node lacks is refused (see Open Questions).

## Notes

Needs the prototype stage (see the index Open Questions).

## Related

- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
- Story: [Review and change an app's modules on the Environment page](../stories/012-review-and-change-an-app-s-modules-on-the-environment-page.md)
- Story: [Decide on modules when I deploy directly](../stories/013-decide-on-modules-when-i-deploy-directly.md)
- Story: [Install native modules on a node](../stories/014-install-native-modules-on-a-node.md)
- Story: [Manage one app in the console](../stories/032-manage-one-app-in-the-console.md)
- Decision: [Deny every module by default (zero trust)](../decisions/011-deny-every-module-by-default.md)
- Decision: [Install native modules by the operator only](../decisions/014-install-native-modules-by-operator-only.md)
- Decision: [Let direct deploys propose and people decide](../decisions/015-let-direct-deploys-propose-and-people-decide.md)
