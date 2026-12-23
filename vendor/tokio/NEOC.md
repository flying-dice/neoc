# tokio 1.55.0 as published, with one addition

`runtime::hosted` ([src/runtime/hosted.rs](src/runtime/hosted.rs)): a `multi_thread` runtime with no threads of its own. Whoever hosts it runs its ready tasks, any of
them at once, and turns its driver when the driver's descriptor is readable or a timer is due. `Builder::build_hosted` makes one. Every other runtime is as published.

**Why.** Each native module links a tokio of its own. With threads of their own too, a request that waits in one module and goes on in another crosses between
them, and a machine has modules × cores threads. In plain Rust, one row by key from Postgres costs 21 µs of CPU with everything on one runtime, 51 µs with the
pool on a second one, and 24 µs with that second one hosted (one connection, 2 cores).

**Why not tokio's own `event_loop`.** It is for a `current_thread` runtime: one thread at a time would run all that a module does.

**Who uses it.** Modules only, through the generated `[patch.crates-io]`. neoc's own tokio is the published one: the two meet in `neoc_abi::Threads`, which is
C, so neither has to be of the other's version. Where the host lends nothing, or on Windows, a module's runtime has its own threads as before.

**What differs from the published source**, beside that file: `Handle.host` and its use in `schedule_task` and `block_in_place`; `Launch::parker`; `builder.rs`
builds with or without a host; the driver's `event_fd` and `has_io_backlog` are there without `tokio_unstable`. The tests, benches and examples are left out; [hosted](hosted/) has the tests of the addition.

**Known limit.** Tasks that compute for long hold a thread, as on any one tokio. With more of them than cores, others wait longer than when each module had
threads that the system could switch between: with 8 handlers computing 2.25 ms each on 2 cores, p99 of a Postgres read went from 21 to 27.5 ms; with one it went from 4.0 to 2.7.
