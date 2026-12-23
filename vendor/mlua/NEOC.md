# mlua, changed for neoc

mlua 0.12.2 as published on crates.io, without its tests, benches and examples. Changes are marked `neoc:` in the source.

- For modules that write Luau's C functions themselves: `Lua::on_state` (which coroutine called), `Lua::raise` (an error, as
  mlua raises its own), `Lua::place` (the VM's own `Lua`, without counting) and `Lua::allocates_freely`.
- `Lua::collecting`: what a module's value refers to in the VM is let go of later when Luau's collector ends the value. The
  collector also runs when the VM is closed, after the coroutine that holds those references may have been freed; and mlua's own
  mark for this was written into the host's data, which need not be laid out as the module's.
- `RawLua::table_may_overflow`: a write to a table is made under protection when the VM holds a gigabyte or more. Luau raises
  "table overflow" for more than 2^26 places, limit or no limit, and mlua made that write directly where no limit is set: the
  error came to a `catch_unwind` and ended the process.
