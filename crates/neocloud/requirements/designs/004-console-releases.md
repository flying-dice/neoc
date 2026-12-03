---
type: design
---

# Console: Releases and a held release

## UX mockup

First sketch to settle intent; it is not the prototyped design.

```text
notes > Releases
+ Source ---------------------------+ + Webhook --------------------------------+
| github.com  acme/apps   signed in  | | POST https://node/api/webhooks/notes/***  |
| asset: notes-*.tar.gz              | | [Copy]  The URL is the secret.            |
| [x] Auto-deploy [x] Preview        | +-------------------------------------------+
|     prereleases                    |
| [Change source] [Remove token]     |
| [Sync now] [Remove from catalog]   |
+------------------------------------+

 Release   Archive               Revision        Status           Action
 1.3.0     notes-1.3.0.tar.gz    af6e3284        NEEDS APPROVAL   [ Accept and deploy ]
           asks for: neocloud:sql  The live version keeps running until you accept.
 1.2.0     notes-1.2.0.tar.gz    9c01b7aa  live  deployed         [ Open ] [ Preview ] [ Deploy ]
 1.3.0-rc1 notes-1.3.0-rc1...    71aa09f0        preview          [ Open ] [ Deploy ]
 1.1.0     notes-1.1.0.tar.gz    not built       failed: no main.luau   [ Preview ] [ Deploy ]
```

- A held release lists the extra modules beside what is granted today.
- A release with no matching archive says `no archive for this app` and cannot be deployed.
- Only the newest held release is listed as waiting; an older one is `superseded` (shown with a note) but can still be deployed by hand.
- On the Deployments page a rollback held for approval shows the revision as held with the modules it needs and an *Accept and roll back* action; the live revision keeps its badge.
- Auto-deploy off: the project card shows the newer version and "1.3.0 is newer than the live 1.2.0" and nothing deploys by itself.
- Change source keeps the stored token when left blank; a new host asks for it again.

## Notes

Needs the prototype stage (see the index Open Questions).

## Related

- Story: [Preview a revision before it is live](../stories/006-preview-a-revision-before-it-is-live.md)
- Story: [Keep an app in step with its releases](../stories/016-keep-an-app-in-step-with-its-releases.md)
- Story: [Choose automatic deploys or pick the version](../stories/017-choose-automatic-deploys-or-pick-the-version.md)
- Story: [Hold a release that asks for more modules](../stories/018-hold-a-release-that-asks-for-more-modules.md)
- Story: [Change an app's source](../stories/019-change-an-app-s-source.md)
- Story: [Manage one app in the console](../stories/032-manage-one-app-in-the-console.md)
- Decision: [Keep the source with the project](../decisions/007-keep-the-source-with-the-project.md)
- Decision: [Hold releases that ask for more modules](../decisions/012-hold-releases-that-ask-for-more.md)
