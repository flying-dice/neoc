# mlua-ir, changed for neoc

A copy of https://github.com/flying-dice/mlua-ir at `f54e06639dd3a7bde9806cd82b50620f499f56f2` (branch `lute`): its crates,
`demo`, and what the tests of that read (`lua`, `generated`). The TypeScript parts are left out. To go upstream once the
design is settled. To see the changes, compare `crates/` with that revision.

- A synchronous call reads its arguments from the stack, each by itself, not from a list (`sync_args` in
  `mlua-ir-macros/src/function.rs`). A function of more than 15 parameters still takes a list: mlua's tuples end there.
- A function's results are values, not a list of them (`IntoReturn::Out`).
- `FromLuaArg::refuses`: a type says that a value is certainly not one of it, without composing the message that says why.
- What mlua is given for a method or a function is a pointer to it, not a closure of its own, so that mlua's part is
  compiled once for each kind of arguments, not once for each function. The words for a wrong argument are made in one
  cold function.
- `#[shared((name, doc, function, [argument names]), …)]` on a method or a static of `#[object]`, whose last argument is
  a pointer to a Rust function: each row is one method, and all of them run that one piece of code
  (`mlua-ir/src/shared.rs`). Each has its own name, documentation, argument names and `Call`. For functions that wait
  (`async`) there is no such form.
