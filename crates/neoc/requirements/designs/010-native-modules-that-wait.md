---
type: design
---
# Native modules that wait

How a function of a native module suspends the script thread that calls it, and only that one ([decision 043](../decisions/043-native-modules-wait-through-the-host.md)).

## For a script author

Nothing new. A function of a module that waits is called as any function that waits:

```luau
local object = bucket:get_object():key("report.json"):send():await()
```

## For a module author

`neoc_module::wait`:

```rust
use neoc_module::wait::async_function;

exports.set("get", async_function(lua, |_, url: String| {
    Ok(async move { fetch(&url).await.map_err(mlua::Error::external) })
})?)?;
```

| Function | For |
|---|---|
| `async_function(lua, f)` | One future for each call. `f` runs on the VM's thread and reads the arguments; the future has Rust values only, and is `Send`; what it gives becomes Lua values on the VM's thread. |
| `suspending(lua, start, poll, cancel)` | Work that is not one future for each call, such as a value the script holds and waits for with a method. `start` gives the state from the arguments, `poll` is `Future::poll` with that state, `cancel` hears that a call was let go of. |

The futures are polled on the VM's thread. A library that needs a runtime for its sockets and timers is given one by the module (for tokio: a `Runtime` of the module's, entered while polling). neoc's own runtime cannot be shared: a module links its own copy of tokio.

A future wakes only who polled it last. If a script can wait twice at once for one value, `start` refuses the second.

## Between neoc and the module

One new name in `neoc-abi`: `SUSPENDING = "neoc.suspending"`, a registry key as `ARRAY_METATABLE` is. Its value is a Lua function, `suspending(start, poll, cancel?) -> function`:

| Function | Called | Returns |
|---|---|---|
| `start(...)` | once, with the call's arguments | `true, state`, or `nil, error` |
| `poll(waker, state)` | at once, then each time it is woken | `true, results...` when done, `false` if it will be woken, or `nil, error` |
| `cancel(state)` | once, after the call is let go of before it is done, if the VM is still there | nothing |

`waker` is a light userdata: the address of this, valid until `poll` returns.

```rust
#[repr(C)]
pub struct Waker {
    pub data: *const c_void,
    pub clone: unsafe extern "C" fn(*const c_void) -> *const c_void,
    pub wake: unsafe extern "C" fn(*const c_void),
    pub drop: unsafe extern "C" fn(*const c_void),
}
```

A module keeps it past `poll` by calling `clone`, and gives that back with `drop`. The clone may be used from any thread, after the call has ended and after the VM has gone. It is a C struct because the module's `std::task::Waker` need not be laid out as neoc's: the two may be built by different compilers.

An error crosses as a value and is raised unchanged, so a script catches what it would catch from the module's other functions.

Inside neoc the function is `lifecycle::async_function` over a future that calls the module's `poll` each time it is polled. There is no new scheduling.

## Failure behaviour

| Case | Result |
|---|---|
| The neoc is older than this | `this module needs a neoc whose modules can wait`, from `async_function` and `suspending`, so as the module loads unless the module falls back |
| The thread may not yield | `attempt to yield across metamethod/C-call boundary`; `cancel` is called |
| The thread is closed | `cancel` is called at once; for `async_function` the future is dropped |
| The thread is collected, or an embedder drops the call | `cancel` is called at the scheduler's next step, or before a module's next call starts: nothing may enter the VM while it collects |
| The run ends | The state is freed with the VM, which drops the future; `cancel` is not called |
| Woken late, or many times | Nothing, or one more `poll` |

## Evidence

The prototype is this branch. The scenarios of criteria 17 to 22 pass against it. Fifty waits of two seconds, started together, use about 0.03 s of CPU time in all.

**In an application.** A web service in one Luau file uses the Rust crates `tiny_http`, `postgres`, `redis`, `aws-sdk-s3` and `aws-sdk-dynamodb` as native modules. It was measured in three forms:

- **Blocks**: neoc 0.3.0, where a wait in a module holds the whole script, so requests are handled one at a time.
- **Polls**: this branch, with a script that asks each future `while not f:ready() do task.wait() end`, and asks the server for requests in the same way while any are under way.
- **Waits**: this branch, with the same script and modules as Blocks. Each request has a coroutine, and the loop waits for the next request.

| Request, 16 at once | Blocks /s | Polls /s | Waits /s | Blocks CPU ms | Polls CPU ms | Waits CPU ms |
|---|--:|--:|--:|--:|--:|--:|
| S3: read a document | 1,359 | 968 | 1,233 | 0.19 | 1.61 | 0.35 |
| DynamoDB: a query | 820 | 491 | 673 | 0.21 | 3.14 | 0.39 |
| Create: all four stores | 250 | 213 | 285 | 0.62 | 6.00 | 1.42 |
| Postgres: one row (a blocking call) | 6,979 | 6,292 | 5,176 | 0.10 | 0.11 | 0.15 |
| No store | 20,022 | 34,168 | 14,487 | 0.06 | 0.05 | 0.10 |

CPU time is for each request. Median of three rounds of two seconds, taking turns, Linux arm64 in Docker on one Mac, against LocalStack. Rounds differed by up to about 40%, so only large differences mean anything. The AWS rates are mostly LocalStack's own speed, and it does not go faster for being asked 16 things at once: these figures do not show what overlapping requests gain against a real network.

- Waiting costs 4 to 8 times less CPU time than polling where there is something to wait for.
- It is not free. A wait takes more CPU time than blocking does, and requests that are over in microseconds are slower. Here `tiny_http` has only a blocking call for the next request, so every request also crosses from another thread.
- When only the futures of the handlers waited, and the loop still polled for requests, there was no difference from polling. All of the script has to wait for it to pay.
- Polling needs `@lute/task`. A script that uses only native modules has nothing to poll with, so without this it can only block.

## Open questions

1. **The ABI string.** It stays `neoc-module/1`, because nothing existing changes. The cost: a module that waits is refused by an older neoc with the message above, as it loads, and not by the ABI check before any of its code runs. Raising it to `/2` would refuse every module already built.
2. **Tracing.** A wait in one of neoc's own modules is a span. Should one in a native module be, and under what name?

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Design: [Native module contract](004-native-module-contract.md)
