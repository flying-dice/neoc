# 2026-12-07 · An unreadable module fails with its name and reason; Lute reads it as empty

When a module file is there but its user may not read it, `require` in neoc fails with a plain string error that names the module and gives the operating system's reason, and never calls the file missing:

```sh
printf 'return "secret"\n' > secret.luau
printf 'print(pcall(require, "./secret"))\n' > main.luau
chmod 000 secret.luau
neoc run --no-prompt main.luau
# false	could not read module "./secret.luau": permission denied
```

The reason is the one the read itself gave. A file that opens and then fails to read (an I/O error on a mounted file system, say) is named for that error, not for what a second open would say. A source with no reason of its own, such as a custom `ModuleSource`, gives `it is gone or unreadable`.

Lute v1.0.0 does something else: it reads the unreadable file as empty and then complains about the empty file's return value, so its message names the wrong cause (``module ./secret must return a single value ...``). That is a Lute bug, not behaviour neoc copies. It shows on the native binary and on Lute's Linux image alike, and it is logged with its reproduction in [the Lute issue](../../../.issues/lute/an-unreadable-module-is-read-as-empty.md).

It holds for a user the file mode applies to. Root, and any user or file system that bypasses file modes, reads the file normally, so `chmod 000` shows nothing there; try it as an ordinary user. A custom `ModuleSource` now answers a failed read through `read_or_why`; the earlier `readable` method, which only the unreleased `lute` branch had, is gone ([embedding](../../../crates/neoc/README.md)).

[Feature: A module file that cannot be read is named, with the reason, and is not called missing](../../../crates/neoc/features/030-run-my-lute-project-unchanged.feature) · [Story 030](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)
