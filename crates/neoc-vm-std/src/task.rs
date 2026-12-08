//! Cooperative tasks: `@neoc/task`.
//!
//! The scheduler is [`neoc_vm_core::scheduler`]; this is what a script reaches of it. Tasks run on the same queue
//! as `@lute/task`'s threads, in Lute's order, and `neoc run` lasts until they have all ended (a task still waiting
//! when the script returns is waited for, not cancelled).
//!
//! ```lua
//! local task = require("@neoc/task")
//! local slept = task.wait(0.2) -- seconds; other tasks run meanwhile
//! ```
//!
//! The API's rules:
//! - `spawn`, `defer` and `delay` take a function, with the arguments to call it with after it (`task.spawn(f, a, b)`),
//!   and no coroutine in the function's place.
//! - `Task:await` gives the task's first return value, as it is (a table is that table), or `nil` and a typed
//!   [`TaskError`](task::TaskError) (`cancelled`, or `failed` with the `reason`).
//! - `task.cancel` refuses what is not a `Task` as a wrong argument, with its place.
//! - `task.wait` and `task.delay` take a number only: a numeric string is refused.
//!
//! A body is declared `(...unknown) -> ()`: strict Luau accepts an untyped body of any arity. One whose parameters
//! are typed (`function(a: number)`) is refused by the checker (tying them to `args` would take generic type packs,
//! which the declarations do not have): a script annotates them `unknown` and narrows, or closes over the values.

#[mlua_ir::module("@neoc/task")]
pub mod task {
    use mlua::{Lua, MultiValue, Value};
    use mlua_ir::{Callback, Live, LuaError, Object, Variadic};
    use serde::Serialize;

    use neoc_vm_core::limits::sleep_duration;
    use neoc_vm_core::scheduler::{self, Outcome, TaskHandle};

    mlua_ir::unknown_reason!(
        /// Why what a task returns has no declared shape.
        TaskResult = "whatever the task's function returned: the script's own value, handed back as it is"
    );

    mlua_ir::unknown_reason!(
        /// Why what is passed on to a task's function has no declared shape.
        TaskArgument = "whatever the script passes on to its own function: handed over as it is"
    );

    /// A task's body: a function of the script's, run as a coroutine of its own. It is called with the arguments
    /// given after it; what it returns first is what `Task:await` gives.
    pub type Body = Callback<fn(args: Variadic<Live<TaskArgument>>) -> Variadic<Live<TaskResult>>>;

    /// The arguments for a task's body, as they are (a table is that table, a `nil` is kept).
    fn passed_on(args: Vec<Live<TaskArgument>>) -> MultiValue {
        args.into_iter().map(|arg| arg.value).collect()
    }

    /// Why a task has no result.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum TaskError {
        /// The task was cancelled before it ended.
        #[error("the task was cancelled")]
        Cancelled,
        /// The task raised an error, or a host function it called panicked.
        #[error("{reason}")]
        Failed {
            /// What was raised, as text.
            reason: String,
        },
    }

    /// A task: a function the scheduler runs alongside the others.
    #[derive(Clone, Object)]
    pub struct Task {
        handle: TaskHandle,
    }

    impl From<TaskHandle> for Task {
        fn from(handle: TaskHandle) -> Self {
            Self { handle }
        }
    }

    #[mlua_ir::object]
    impl Task {
        /// Cancel the task. `true` when this call cancelled it, `false` when it had already ended.
        pub fn cancel(&self) -> bool {
            self.handle.cancel()
        }

        /// Whether the task has ended: it returned, failed or was cancelled.
        pub fn is_finished(&self) -> bool {
            self.handle.is_finished()
        }

        /// Wait for the task to end: the first value its function returned (as it is: a table is that table), or
        /// `nil` and why there is none. A task that has ended answers at once, every time.
        ///
        /// ```luau
        /// local value, err = task.spawn(function() return 42 end):await()
        /// assert(value == 42 and err == nil)
        /// ```
        pub async fn r#await(&self) -> Result<Live<TaskResult>, TaskError> {
            match self.handle.outcome().await {
                Outcome::Returned(values) => Ok(Live::new(values.into_iter().next().unwrap_or(Value::Nil))),
                Outcome::Failed(reason) => Err(TaskError::Failed { reason }),
                Outcome::Cancelled => Err(TaskError::Cancelled),
            }
        }
    }

    /// Start `body` as a task, called with `args`. It runs at once, inside this call, until it first waits; the
    /// rest runs alongside the caller.
    ///
    /// ```luau
    /// local order = {}
    /// local t = task.spawn(function()
    ///     table.insert(order, "task")
    ///     task.wait(0)
    ///     return "done"
    /// end)
    /// table.insert(order, "caller")
    /// assert(t:await() == "done" and order[1] == "task")
    /// ```
    pub fn spawn(lua: &Lua, body: Body, args: Variadic<Live<TaskArgument>>) -> mlua::Result<Task> {
        scheduler::spawn(lua, body.into_function(), passed_on(args.0)).map(Task::from)
    }

    /// Queue `body`, called with `args`, to run after the code that is running now reaches a wait or ends.
    /// Deferred tasks start in the order they were queued, and take turns at their waits: one that waits lets the
    /// next one run, as Lute's `task.defer` does.
    pub fn defer(lua: &Lua, body: Body, args: Variadic<Live<TaskArgument>>) -> mlua::Result<Task> {
        scheduler::defer(lua, body.into_function(), passed_on(args.0)).map(Task::from)
    }

    /// Run `body`, called with `args`, once `secs` seconds have passed. `secs` is read as `wait` reads it: not a
    /// number and negative are no delay, and more than 100 years is 100 years.
    ///
    /// ```luau
    /// local late = task.delay(60, function() end)
    /// assert(late:cancel() and late:is_finished())
    /// ```
    pub fn delay(lua: &Lua, secs: f64, body: Body, args: Variadic<Live<TaskArgument>>) -> mlua::Result<Task> {
        let after = sleep_duration(secs);
        scheduler::delay(lua, after, body.into_function(), passed_on(args.0)).map(Task::from)
    }

    /// Wait `secs` seconds without blocking other tasks; the seconds that actually passed. Not a number and
    /// negative are no wait at all (the task still gives the others a turn), and more than 100 years is 100 years.
    /// The wait is a timer of the scheduler's, as `@lute/task`'s is: it always yields, even when its time has passed
    /// by the time it is first polled, and it ends in a turn of its own, behind every task queued before it, in a task
    /// and in a function the host calls itself (a `NeoCloud` handler) alike. Where the script may not yield (in a
    /// `table.sort` comparator or a metamethod) it fails as Lute's does ("attempt to yield across metamethod/C-call
    /// boundary") and leaves no timer behind.
    ///
    /// ```luau
    /// local slept = task.wait(0.01)
    /// assert(slept >= 0.01)
    /// ```
    #[host("Timer")]
    pub async fn wait(lua: Lua, secs: f64) -> f64 {
        let start = tokio::time::Instant::now();
        scheduler::sleep(&lua, sleep_duration(secs)).await;
        start.elapsed().as_secs_f64()
    }

    /// `task:cancel()`, as a function.
    pub fn cancel(task: Task) -> bool {
        task.handle.cancel()
    }
}

#[cfg(test)]
mod tests {
    use mlua::Lua;

    use super::task::TaskError;

    fn engine() -> Lua {
        let lua = neoc_vm_core::make_engine().expect("engine");
        let task: mlua::Table = lua.load(r#"return require("@neoc/task")"#).eval().unwrap();
        lua.globals().set("task", task).unwrap();
        lua
    }

    /// The engine with its log lines taken (as an embedder takes them), and the lines it got.
    fn engine_with_sink() -> (Lua, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        let lua = engine();
        let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = lines.clone();
        neoc_vm_core::log_sink::set_log_sink(
            &lua,
            std::sync::Arc::new(move |level, line| kept.lock().unwrap().push(format!("{level} {line}"))),
        );
        (lua, lines)
    }

    /// A program that runs for good never reaches `wait_all`: a task that fails while nothing waits for it is said
    /// where the log lines go, with what it raised and no stack.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_background_task_that_fails_unwatched_is_logged_at_once() {
        let (lua, lines) = engine_with_sink();
        lua.load(r#"task.spawn(function() task.wait(0) error("the feed went away") end) task.wait(0.05)"#)
            .exec_async()
            .await
            .unwrap();
        let lines = lines.lock().unwrap();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("error {"), "{lines:?}");
        assert!(lines[0].contains(r#""msg":"a background task failed""#), "{lines:?}");
        assert!(lines[0].contains("the feed went away") && !lines[0].contains("traceback"), "{lines:?}");
    }

    /// A task something waits for hands its failure to the one waiting: nothing is logged.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_task_that_is_awaited_hands_its_failure_over_and_logs_nothing() {
        let (lua, lines) = engine_with_sink();
        lua.load(r#"local t = task.spawn(function() task.wait(0) error("handled") end) pcall(t.await, t)"#)
            .exec_async()
            .await
            .unwrap();
        assert!(lines.lock().unwrap().is_empty(), "{:?}", lines.lock().unwrap());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn wait_gives_the_time_that_passed() {
        let lua = engine();
        let (slept, zero, negative, nan): (f64, f64, f64, f64) = lua
            .load("return task.wait(0.05), task.wait(0), task.wait(-1), task.wait(0/0)")
            .eval_async()
            .await
            .unwrap();
        assert!((0.05..0.5).contains(&slept), "{slept}");
        for clamped in [zero, negative, nan] {
            assert!((0.0..0.05).contains(&clamped), "{clamped}");
        }
    }

    /// `Duration::from_secs_f64` panics on infinity and on anything past ~1.8e19 s. Every such argument must be a
    /// clamped sleep, not a panic. (A panic inside a task fails the task without a word here, so this test pins the
    /// observable shape; `limits::tests::sleeps_never_panic` is the check on the conversion itself.)
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn hostile_waits_clamp_instead_of_panicking() {
        let lua = engine();
        let (done, pending): (i64, i64) = lua
            .load(
                r"
                local hostile = { 0/0, -1/0, -1, -1e300, 1/0, 1e300, 1.8e19, 2^63 }
                local handles = {}
                for _, secs in ipairs(hostile) do
                    handles[#handles + 1] = task.spawn(function() task.wait(secs) end)
                end
                task.wait(0.05)
                -- NaN and negatives are zero (done); infinite and huge ones are still sleeping
                local done, pending = 0, 0
                for _, h in ipairs(handles) do
                    if h:is_finished() then done = done + 1 else pending = pending + 1 end
                    h:cancel()
                end
                return done, pending
                ",
            )
            .eval_async()
            .await
            .expect("hostile durations");
        assert_eq!(
            (done, pending),
            (4, 4),
            "a wait that is not a time ends at once, an endless one is a long one"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_task_is_cancelled_once_by_either_spelling() {
        let lua = engine();
        let seen: Vec<bool> = lua
            .load(
                r"
                local pending, other = task.delay(60, function() end), task.delay(60, function() end)
                local out = { pending:is_finished(), task.cancel(pending), pending:is_finished(), task.cancel(pending) }
                table.insert(out, other:cancel())
                table.insert(out, other:cancel())
                return out
                ",
            )
            .eval_async()
            .await
            .unwrap();
        assert_eq!(seen, [false, true, true, false, true, false]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_cancelled_task_never_runs() {
        let lua = engine();
        let (ran, kind, hostile): (bool, String, bool) = lua
            .load(
                r"
                local ran = false
                local pending = task.delay(0, function() ran = true end)
                task.cancel(pending)
                task.wait(0.05)
                local value, err = pending:await()
                assert(value == nil)
                -- a delay that is not a time is no delay, as a wait is
                local hostile = task.delay(0/0, function() return true end):await()
                return ran, err.kind, hostile
                ",
            )
            .eval_async()
            .await
            .unwrap();
        assert!(!ran);
        assert_eq!(kind, "cancelled");
        assert!(hostile);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn what_is_not_a_task_or_a_number_is_refused_with_its_place() {
        let lua = engine();
        let refused: Vec<String> = lua
            .load(
                r#"
                local out = {}
                for _, call in {
                    function() task.cancel(nil) end,
                    function() task.cancel(42) end,
                    function() task.wait("1") end,
                    function() task.wait() end,
                    function() task.spawn(42) end,
                    function() task.delay("1", function() end) end,
                } do
                    local ok, err = pcall(call)
                    assert(not ok)
                    table.insert(out, tostring(err))
                end
                return out
                "#,
            )
            .eval_async()
            .await
            .unwrap();
        assert!(refused[0].contains("@neoc/task.cancel: argument #1 'task'"), "{refused:#?}");
        assert!(refused[1].contains("@neoc/task.cancel: argument #1 'task'"), "{refused:#?}");
        assert!(
            refused[2].contains("@neoc/task.wait: argument #1 'secs': expected a number"),
            "{refused:#?}"
        );
        assert!(
            refused[3].contains("@neoc/task.wait: argument #1 'secs': expected a number"),
            "{refused:#?}"
        );
        assert!(
            refused[4].contains("@neoc/task.spawn: argument #1 'body': expected a function"),
            "{refused:#?}"
        );
        assert!(
            refused[5].contains("@neoc/task.delay: argument #1 'secs': expected a number"),
            "{refused:#?}"
        );
    }

    /// Varargs: what follows the function is what it is called with, `nil`s and live values included.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_arguments_after_the_body_are_passed_to_it() {
        let lua = engine();
        let (sum, deferred, delayed, counts, same): (i64, String, i64, Vec<i64>, bool) = lua
            .load(
                r##"
                local sum = task.spawn(function(a, b) return a + b end, 1, 2):await()
                local deferred = task.defer(function(a, b) return a .. b end, "x", "y"):await()
                local delayed = task.delay(0, function(a, b, c) return a * b * c end, 2, 3, 4):await()
                local function count(...) return select("#", ...) end
                local counts = {
                    task.spawn(count):await(),
                    task.spawn(count, nil):await(),
                    task.defer(count, 1, nil, nil):await(),
                    task.delay(0, count, nil, 2, nil):await(),
                }
                local t = {}
                local same = task.spawn(function(a, f) return a == t and f == count end, t, count):await()
                return sum, deferred, delayed, counts, same
                "##,
            )
            .eval_async()
            .await
            .unwrap();
        assert_eq!((sum, deferred.as_str(), delayed), (3, "xy", 24));
        assert_eq!(counts, [0, 1, 3, 3]);
        assert!(same);
    }

    /// The error `await` gives: its kinds and what `tostring` says.
    #[test]
    fn a_task_error_is_a_typed_table() {
        let lua = engine();
        let failed = TaskError::Failed { reason: "boom".to_owned() };
        for (name, error) in [("failed", failed), ("cancelled", TaskError::Cancelled)] {
            let value = mlua_ir::error_value(&error, &lua, "@neoc/task.Task:await").unwrap();
            lua.globals().set(name, value).unwrap();
        }
        let (kind, reason, text, cancelled): (String, String, String, String) =
            lua.load("return failed.kind, failed.reason, tostring(failed), cancelled.kind").eval().unwrap();
        assert_eq!((kind.as_str(), reason.as_str(), cancelled.as_str()), ("failed", "boom", "cancelled"));
        assert_eq!(text, "@neoc/task.Task:await: failed: boom");
    }
}
