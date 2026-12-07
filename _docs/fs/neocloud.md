# Files and folders in a NeoCloud app

NeoCloud apps are not offered `@lute/fs` today. An app is offered an `@lute/*` module only if it is granted one, and none is granted to apps yet ([story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)). For how `@lute/fs` behaves in a standalone script, including how `fs.watch` differs from Lute's on macOS, see the [neoc guide](neoc.md).
