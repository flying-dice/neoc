use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use neoc_vm_core::Life;
use neoc_vm_core::engine::{install_runtime_state, make_bare_engine, set_worker_engine, worker_engine};
use neoc_vm_core::log_sink::set_log_sink;
use neoc_vm_core::mlua::{self, Lua};
use neoc_vm_core::modules::{CallSite, RequirePolicy};
use neoc_vm_core::package::{PackageConfig, install, make_engine};
use neoc_vm_core::resolve::MemorySource;
use neoc_vm_core::scheduler::Scheduler;

/// A deny-by-default policy: only the modules it names are granted.
struct Grants(Vec<&'static str>);

impl RequirePolicy for Grants {
    fn permit(&self, module: &str, _: &CallSite) -> Result<(), String> {
        if self.0.contains(&module) { Ok(()) } else { Err(format!("{module} is not granted")) }
    }
}

/// How the parent engine is built: its grants (`None`: every module) and whether its built-ins are read-only.
struct Parent {
    grants: Option<Vec<&'static str>>,
    read_only: bool,
}

/// Runs `main` (named `main.luau`) on an engine that reads `files`, and gives what it returns as a string.
async fn run(files: &[(&str, &str)], main: &str) -> mlua::Result<String> {
    run_as(&Parent { grants: None, read_only: true }, files, main).await
}

/// [`run`] on a parent built as `parent` says.
async fn run_as(parent: &Parent, files: &[(&str, &str)], main: &str) -> mlua::Result<String> {
    let lua = engine(parent, files, &Life::new())?;
    run_on(&lua, main).await
}

/// An engine built as `parent` says, reading `files`, whose registry is `life`.
fn engine(parent: &Parent, files: &[(&str, &str)], life: &Life) -> mlua::Result<Lua> {
    let files =
        MemorySource::new(files.iter().map(|(name, text)| ((*name).to_owned(), text.as_bytes().to_vec())));
    let config = PackageConfig {
        lua_path: Some(";;".to_owned()),
        lua_cpath: Some(";;".to_owned()),
        policy: parent.grants.clone().map(|grants| Arc::new(Grants(grants)) as Arc<dyn RequirePolicy>),
        ..PackageConfig::default()
    }
    .reading(Arc::new(files));
    let lua: Lua = if parent.read_only {
        make_engine(life.clone(), &config)?
    } else {
        let lua = make_bare_engine()?;
        install_runtime_state(&lua, life.clone())?;
        install(&lua, &config)?;
        lua
    };
    Ok(lua)
}

/// Runs `main` (named `main.luau`) on `lua` and gives what it returns as a string.
async fn run_on(lua: &Lua, main: &str) -> mlua::Result<String> {
    let wrapped = format!("package.__out = (function()\n{main}\nend)()");
    let function = lua.load(wrapped).set_name("@main.luau").into_function()?;
    Scheduler::run(lua, function).await?;
    lua.globals().get::<mlua::Table>("package")?.get::<String>("__out")
}

/// A child module that reports what it was given: whether `@lute/task` loads in it, and whether it may write to a
/// built-in library.
const PROBE: &str = r#"
local loaded, why = pcall(function() return require("@lute/task") end)
local wrote, refused = pcall(function() string.extra = 1 end)
return {
    task = function() return loaded, if loaded then "" else tostring(why) end,
    write = function() return wrote, if wrote then "" else tostring(refused) end,
}
"#;

/// Under a deny-by-default policy, a child is refused a module its parent was not granted, and gets one its parent
/// was; with read-only built-ins in the parent, the child's are read-only too.
#[tokio::test(flavor = "multi_thread")]
async fn a_child_never_gets_more_than_its_parent() {
    let _ = neoc_vm_lute_task::open;
    let main = r#"local vm = require("@lute/vm")
        local c = vm.create("./probe")
        local loaded, why = c.task()
        local wrote, refused = c.write()
        return table.concat({ tostring(loaded), why, tostring(wrote), refused }, "|")"#;

    let narrow = Parent { grants: Some(vec!["@lute/vm"]), read_only: true };
    let out = run_as(&narrow, &[("probe.luau", PROBE)], main).await.unwrap();
    let parts: Vec<&str> = out.split('|').collect();
    assert_eq!(parts[0], "false", "{out}");
    assert!(parts[1].contains("permission denied") && parts[1].contains("@lute/task"), "{out}");
    assert_eq!(parts[2], "false", "{out}");
    assert!(parts[3].contains("readonly"), "{out}");

    let wider = Parent { grants: Some(vec!["@lute/vm", "@lute/task"]), read_only: true };
    let out = run_as(&wider, &[("probe.luau", PROBE)], main).await.unwrap();
    assert!(out.starts_with("true||false|"), "{out}");
}

/// A parent whose built-ins are writable makes a child whose built-ins are writable: the child follows the parent's
/// choice either way.
#[tokio::test(flavor = "multi_thread")]
async fn a_child_follows_its_parents_read_only_choice() {
    let main = r#"local c = require("@lute/vm").create("./probe")
        local wrote = c.write()
        return tostring(wrote)"#;
    let writable = Parent { grants: Some(vec!["@lute/vm"]), read_only: false };
    assert_eq!(run_as(&writable, &[("probe.luau", PROBE)], main).await.unwrap(), "true");
    let frozen = Parent { grants: Some(vec!["@lute/vm"]), read_only: true };
    assert_eq!(run_as(&frozen, &[("probe.luau", PROBE)], main).await.unwrap(), "false");
}

/// The parent's functions call the module's functions as they were when the VM was created, as Lute's do: replacing
/// or removing an entry of the module's table later changes nothing for them.
#[tokio::test(flavor = "multi_thread")]
async fn the_exported_functions_are_the_ones_first_returned() {
    let out = run(
        &[(
            "swap.luau",
            r#"local M = {}
            function M.get() return "old" end
            function M.other() return "other" end
            function M.swap() M.get = function() return "new" end M.other = nil end
            return M"#,
        )],
        r#"local c = require("@lute/vm").create("./swap")
        c.swap()
        return c.get() .. "," .. c.other()"#,
    )
    .await;
    assert_eq!(out.unwrap(), "old,other");
}

/// Arguments and results are copies; the module's state is the child's own; a function the module did not export
/// under a string key is not offered.
#[tokio::test(flavor = "multi_thread")]
async fn values_cross_by_copy_and_functions_run_in_the_child() {
    let out = run(
        &[(
            "child.luau",
            "local counter = 0\nlocal e = {}\nfunction e.bump(t) counter += 1 t.n += counter return t, counter end\n\
             function e.nothing() end\ne.skipped = 5\nreturn e",
        )],
        r##"local vm = require("@lute/vm")
        local c = vm.create("./child")
        local t = setmetatable({ n = 1, s = "x" }, { __index = { kind = "mine" } })
        local given, back, counter = c.bump(t)
        local _, _, second = c.bump({ n = 0 })
        return table.concat({ tostring(t.n), tostring(given.n), tostring(back.n), back.s, tostring(counter),
            tostring(second), tostring(c.skipped), tostring(select("#", c.nothing())),
            tostring(select("#", c.nothing(1, 2))), tostring(rawequal(given, t)), given.kind }, ",")"##,
    )
    .await;
    // what a call answers is what is left on the caller's stack, as in Lute: the caller's own arguments (the same
    // table, metatable and all, which the child's change did not reach), then the child's results
    assert_eq!(out.unwrap(), "1,1,2,x,1,2,nil,0,2,true,mine");
}

/// A module that raises, one that returns no table, an argument that cannot be copied and a function that raises.
#[tokio::test(flavor = "multi_thread")]
async fn failures_read_as_lutes() {
    let out = run(
        &[
            ("raises.luau", "error('boom', 0)"),
            ("notable.luau", "return 1"),
            (
                "calls.luau",
                "return { fail = function() error('bad', 0) end, same = function(...) return ... end }",
            ),
        ],
        r#"local vm = require("@lute/vm")
        local _, raises = pcall(function() return vm.create("./raises") end)
        local _, notable = pcall(function() return vm.create("./notable") end)
        local _, missing = pcall(function() return vm.create("./missing") end)
        local _, native = pcall(vm.create, "./calls")
        local c = vm.create("./calls")
        local _, refused = pcall(c.same, function() end)
        local _, failed = pcall(c.fail)
        return table.concat({ raises, notable, missing, native, refused, failed }, "|")"#,
    )
    .await
    .unwrap();
    let parts: Vec<&str> = out.split('|').collect();
    // the module's own frames follow its message, as Lute's `require` adds them
    assert_eq!(
        parts[0],
        "main.luau:3: Failed to spawn, target module error: boom[C] function error\n./raises.luau:1\n\nstacktrace:\n"
    );
    assert_eq!(parts[1], "main.luau:4: Module ./notable did not return a table");
    assert_eq!(
        parts[2],
        "main.luau:5: Failed to spawn, target module error: error requiring module \"./missing\": could not resolve \
         child component \"missing\"\nstacktrace:\n"
    );
    assert_eq!(
        parts[3],
        "Failed to spawn, target module error: require is not supported in this context\nstacktrace:\n"
    );
    assert!(parts[4].ends_with("Failed to copy arguments between VMs"), "{}", parts[4]);
    assert_eq!(parts[5], "bad");
}

/// A path that is not a string is refused as `luaL_checkstring` refuses it; a number is the path it spells.
#[tokio::test(flavor = "multi_thread")]
async fn a_path_is_read_as_luau_reads_a_string() {
    let out = run(
        &[("12.luau", "return { name = function() return 'twelve' end }")],
        r#"local vm = require("@lute/vm")
        local _, boolean = pcall(vm.create, true)
        local _, none = pcall(vm.create)
        local _, light = pcall(vm.create, newproxy())
        local _, number = pcall(function() return vm.create(12) end)
        local _, float = pcall(function() return vm.create(1.5) end)
        return table.concat({ boolean, none, light, number, float }, "|")"#,
    )
    .await
    .unwrap();
    let prefix = "require path must start with a valid prefix: ./, ../, or @\nstacktrace:\n";
    // a number is read as the string it spells, which Lute's `require` then refuses for want of a prefix
    assert_eq!(
        out,
        format!(
            "invalid argument #1 to 'create' (string expected, got boolean)|\
             missing argument #1 to 'create' (string expected)|\
             invalid argument #1 to 'create' (string expected, got userdata)|\
             main.luau:6: Failed to spawn, target module error: error requiring module \"12\": {prefix}|\
             main.luau:7: Failed to spawn, target module error: error requiring module \"1.5\": {prefix}"
        )
    );
}

/// nil, booleans, integers and nested tables cross both ways by value.
#[tokio::test(flavor = "multi_thread")]
async fn plain_values_cross_both_ways() {
    let out = run(
        &[("echo.luau", "return { echo = function(...) return ... end }")],
        r#"local vm = require("@lute/vm")
        local c = vm.create("./echo")
        local a, b, n, t = c.echo(nil, true, 7, { inner = { false, 2.5 } })
        return table.concat({ tostring(a), tostring(b), tostring(n), tostring(t.inner[1]), tostring(t.inner[2]) }, ",")"#,
    )
    .await
    .unwrap();
    assert_eq!(out, "nil,true,7,false,2.5");
}

/// Calls into one child overlap: each runs on a thread of the child's own while the callers wait, so a short call made
/// second answers before a long one made first.
#[tokio::test(flavor = "multi_thread")]
async fn calls_into_a_child_overlap() {
    // the module crate registers `@lute/task` once it is linked
    let _ = neoc_vm_lute_task::open;
    let out = run(
        &[(
            "slow.luau",
            r#"local task = require("@lute/task")
            return { after = function(tag, seconds) task.wait(seconds) return tag end }"#,
        )],
        r#"local vm, task = require("@lute/vm"), require("@lute/task")
        local c = vm.create("./slow")
        local order = {}
        task.spawn(function() table.insert(order, (select(3, c.after("long", 0.3)))) end)
        task.spawn(function() table.insert(order, (select(3, c.after("short", 0.05)))) end)
        while #order < 2 do task.wait(0.01) end
        return table.concat(order, ",")"#,
    )
    .await;
    assert_eq!(out.unwrap(), "short,long");
}

/// A module that echoes what it is called with.
const ECHO: &str = "return { echo = function(...) return ... end }";

/// A path must start `./`, `../` or `@`, as Lute's resolver demands, though neoc's own `require` searches
/// `package.path` for a bare name.
#[tokio::test(flavor = "multi_thread")]
async fn a_path_needs_a_prefix() {
    let out = run(
        &[("child.luau", ECHO)],
        r#"local vm = require("@lute/vm")
        local out = {}
        for _, path in { "child", "", ".", "child.luau", "@lute/nothere" } do
            table.insert(out, select(2, pcall(function() return vm.create(path) end)))
        end
        return table.concat(out, "|")"#,
    )
    .await
    .unwrap();
    let prefix = "require path must start with a valid prefix: ./, ../, or @\nstacktrace:\n";
    let lines: Vec<&str> = out.split('|').collect();
    assert_eq!(
        lines[0],
        format!(
            "main.luau:5: Failed to spawn, target module error: error requiring module \"child\": {prefix}"
        )
    );
    assert!(lines[1].contains("error requiring module \"\": require path"), "{out}");
    assert!(lines[2].contains("error requiring module \".\": require path"), "{out}");
    assert!(lines[3].contains("error requiring module \"child.luau\": require path"), "{out}");
    // a prefix that names nothing is the resolver's to refuse
    assert!(lines[4].contains("error requiring module \"@lute/nothere\": "), "{out}");
    assert!(!lines[4].contains("require path must start"), "{out}");
}

/// A module that does not load reads as Lute's `require` words it: a syntax error as its message, a value raised that
/// is not a string (neoc's `require` hands a table through) as `unknown error while running module`, no return value
/// as a module that is not a table (Lute names the missing return).
#[tokio::test(flavor = "multi_thread")]
async fn a_module_that_does_not_load_reads_as_lutes_require() {
    let out = run(
        &[
            ("syntax.luau", "local = = 1"),
            ("table.luau", "error({ code = 1 })"),
            ("number.luau", "error(7)"),
            ("nothing.luau", "local x = 1"),
        ],
        r#"local vm = require("@lute/vm")
        local out = {}
        for _, path in { "./syntax", "./table", "./number", "./nothing" } do
            table.insert(out, select(2, pcall(function() return vm.create(path) end)))
        end
        return table.concat(out, "|")"#,
    )
    .await
    .unwrap();
    let lines: Vec<&str> = out.split('|').collect();
    assert_eq!(
        lines[0],
        "main.luau:5: Failed to spawn, target module error: ./syntax.luau:1: Expected identifier when parsing \
         variable name, got '='\nstacktrace:\n"
    );
    let unknown = "main.luau:5: Failed to spawn, target module error: unknown error while running module\nstacktrace:\n";
    assert_eq!(lines[1], unknown);
    assert!(lines[2].contains("target module error: "), "{out}");
    assert_eq!(lines[3], "main.luau:5: Module ./nothing did not return a table");
}

/// A function of the child that raises a value that is not a string (a table, a boolean) fails the call as
/// `async function errored`; a number is a string by the time it is raised; one that
/// returns what cannot be copied fails it as an argument that cannot be copied does.
#[tokio::test(flavor = "multi_thread")]
async fn a_function_that_fails_in_the_child_fails_the_call() {
    let out = run(
        &[(
            "child.luau",
            "return { table = function() error({ code = 1 }) end, number = function() error(7) end,
                     flag = function() error(true) end,
                     returns = function() return function() end end,
                     nested = function() return { f = function() end } end }",
        )],
        r#"local c = require("@lute/vm").create("./child")
        local out = {}
        for _, name in { "table", "number", "flag", "returns", "nested" } do
            table.insert(out, select(2, pcall(c[name])))
        end
        return table.concat(out, "|")"#,
    )
    .await
    .unwrap();
    assert_eq!(
        out,
        "async function errored|./child.luau:1: 7|async function errored|Failed to copy arguments between VMs|\
         Failed to copy arguments between VMs"
    );
}

/// A table is copied down to a depth where Lute's own recursive copy would overflow its stack; beyond it, and for a
/// table that holds itself, the copy is refused. A function as a key or a value, anywhere in a table, refuses it too.
#[tokio::test(flavor = "multi_thread")]
async fn a_table_copies_only_so_deep() {
    let out = run(
        &[("echo.luau", ECHO)],
        r#"local c = require("@lute/vm").create("./echo")
        local function nested(depth)
            local top = {}
            local at = top
            for _ = 1, depth do
                at.next = {}
                at = at.next
            end
            return top
        end
        local function depthof(t)
            local depth = 0
            while t.next do
                depth += 1
                t = t.next
            end
            return depth
        end
        local out = {}
        local _, copy = c.echo(nested(150))
        table.insert(out, depthof(copy))
        table.insert(out, select(2, pcall(c.echo, nested(250))))
        local cycle = {}
        cycle.self = cycle
        table.insert(out, select(2, pcall(c.echo, cycle)))
        table.insert(out, select(2, pcall(c.echo, { [function() end] = 1 })))
        table.insert(out, select(2, pcall(c.echo, { 1, { 2, function() end } })))
        return table.concat(out, "|")"#,
    )
    .await
    .unwrap();
    let refused = "Failed to copy arguments between VMs";
    assert_eq!(out, format!("150|{refused}|{refused}|{refused}|{refused}"));
}

/// Strings cross as bytes, whatever they hold; numbers cross as doubles.
#[tokio::test(flavor = "multi_thread")]
async fn bytes_and_numbers_cross_unchanged() {
    let out = run(
        &[("echo.luau", ECHO)],
        r#"local c = require("@lute/vm").create("./echo")
        local _, text = c.echo("a\0b\xff")
        local _, nan = c.echo(0/0)
        local _, inf = c.echo(-math.huge)
        local _, big = c.echo(2 ^ 53)
        return table.concat({ #text, tostring(text == "a\0b\xff"), tostring(nan ~= nan), tostring(inf), string.format("%.0f", big) }, "|")"#,
    )
    .await
    .unwrap();
    assert_eq!(out, "4|true|true|-inf|9007199254740992");
}

/// Where the engine has no way to build another, `create` says so.
#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_cannot_build_a_vm_says_so() {
    let lua = make_bare_engine().unwrap();
    install_runtime_state(&lua, Life::new()).unwrap();
    lua.globals().set("vm", super::open(&lua).unwrap()).unwrap();
    let function = lua
        .load("__out = select(2, pcall(function() return vm.create('./x') end))")
        .set_name("@main.luau")
        .into_function()
        .unwrap();
    Scheduler::run(&lua, function).await.unwrap();
    assert_eq!(
        lua.globals().get::<String>("__out").unwrap(),
        "main.luau:1: Failed to spawn, this engine cannot build a VM for the module"
    );
}

/// Called with no tokio runtime to spawn the child on, `create` says so.
#[test]
fn a_vm_needs_a_runtime_to_run_on() {
    use std::future::Future;
    use std::task::{Context, Waker};

    let lua = engine(&Parent { grants: None, read_only: true }, &[], &Life::new()).unwrap();
    let function = lua
        .load("package.__out = select(2, pcall(function() return require('@lute/vm').create('./x') end))")
        .set_name("@main.luau")
        .into_function()
        .unwrap();
    let mut run = std::pin::pin!(Scheduler::run(&lua, function));
    let _ = run.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    assert_eq!(
        lua.globals().get::<mlua::Table>("package").unwrap().get::<String>("__out").unwrap(),
        "main.luau:1: Failed to spawn, there is no runtime to run the VM on"
    );
}

/// A factory that cannot build the child fails `create` with the reason.
#[tokio::test(flavor = "multi_thread")]
async fn a_child_that_cannot_be_built_fails_create() {
    let lua =
        engine(&Parent { grants: None, read_only: true }, &[("echo.luau", ECHO)], &Life::new()).unwrap();
    set_worker_engine(&lua, Arc::new(|_| Err(mlua::Error::runtime("no room for another VM"))));
    let out = run_on(
        &lua,
        r#"return select(2, pcall(function() return require("@lute/vm").create("./echo") end))"#,
    )
    .await
    .unwrap();
    assert_eq!(
        out,
        "main.luau:2: Failed to spawn, target module error: runtime error: no room for another VM"
    );
}

/// A child whose loop fails after it started (here the engine refuses the memory a call's arguments need) answers
/// the call it was running as it stops, and refuses the next.
#[tokio::test(flavor = "multi_thread")]
async fn a_child_that_fails_after_it_started_answers_no_more() {
    let lua =
        engine(&Parent { grants: None, read_only: true }, &[("echo.luau", ECHO)], &Life::new()).unwrap();
    let build = worker_engine(&lua).expect("worker engine");
    set_worker_engine(
        &lua,
        Arc::new(move |life| {
            let child = build(life)?;
            child.set_memory_limit(child.used_memory() + 4_000_000)?;
            Ok(child)
        }),
    );
    let out = run_on(
        &lua,
        r#"local c = require("@lute/vm").create("./echo")
        local _, first = pcall(c.echo, string.rep("x", 8000000))
        local _, second = pcall(c.echo, 1)
        return tostring(first) .. "|" .. tostring(second)"#,
    )
    .await
    .unwrap();
    assert_eq!(out, "the VM stopped before it answered|the VM is no longer running");
}

/// A call whose answer is dropped marks the child stopped before it returns, so the next call refuses without queueing
/// a request, whether or not the child has dropped its receiver yet (here it is held open).
#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_answer_stops_the_child_before_the_next_call() {
    let lua = engine(&Parent { grants: None, read_only: true }, &[], &Life::new()).unwrap();
    let (calls, mut requests) = tokio::sync::mpsc::unbounded_channel();
    let call =
        super::forwarder(&lua, "echo".to_owned(), Arc::new(calls), Arc::new(AtomicBool::new(false))).unwrap();
    lua.globals().set("call", call).unwrap();
    // the child drops every reply it is sent, keeping the receiver open, and counts the requests
    let seen = Arc::new(AtomicUsize::new(0));
    let child = tokio::spawn({
        let seen = seen.clone();
        async move {
            while let Some(request) = requests.recv().await {
                seen.fetch_add(1, Ordering::SeqCst);
                drop(request);
            }
        }
    });
    let out = run_on(
        &lua,
        r#"local _, first = pcall(call, 1)
        local _, second = pcall(call, 2)
        return tostring(first) .. "|" .. tostring(second)"#,
    )
    .await
    .unwrap();
    assert_eq!(out, "the VM stopped before it answered|the VM is no longer running");
    child.abort();
    assert_eq!(seen.load(Ordering::SeqCst), 1, "the second call queued no request");
}

/// A failure the child's own tasks report goes where the parent's log lines go.
#[tokio::test(flavor = "multi_thread")]
async fn a_child_reports_to_its_parents_log() {
    let _ = neoc_vm_lute_task::open;
    let lua = engine(
        &Parent { grants: None, read_only: true },
        &[(
            "feed.luau",
            r#"require("@lute/task").spawn(function() error("the child's feed went away") end)
            return {}"#,
        )],
        &Life::new(),
    )
    .unwrap();
    let lines = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = lines.clone();
    set_log_sink(
        &lua,
        Arc::new(move |level: &str, line: &str| sink.lock().unwrap().push(format!("{level} {line}"))),
    );
    run_on(
        &lua,
        r#"require("@lute/vm").create("./feed")
        return "created""#,
    )
    .await
    .unwrap();
    let lines = lines.lock().unwrap().clone();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("error ") && lines[0].contains("the child's feed went away"), "{lines:?}");
}

/// Lute turns backslashes into slashes before it checks the prefix, so `.\child` and `..\child` are relative paths
/// (and `\child`, which becomes `/child`, is not); a bare name is still refused.
#[tokio::test(flavor = "multi_thread")]
async fn a_path_is_normalised_before_its_prefix_is_checked() {
    let out = run(
        &[("child.luau", ECHO), ("sub/child.luau", "return { name = function() return 'sub' end }")],
        r#"local vm = require("@lute/vm")
        local out = {}
        for _, path in { ".\\child", ".\\sub\\child", "./sub\\child", "..\\child", "\\child", "child" } do
            local ok, result = pcall(function() return vm.create(path) end)
            table.insert(out, if ok then "loaded" else result)
        end
        return table.concat(out, "|")"#,
    )
    .await
    .unwrap();
    let lines: Vec<&str> = out.split('|').collect();
    assert_eq!(&lines[..3], ["loaded", "loaded", "loaded"], "{out}");
    // `..\child` is a relative path: it is looked up, not refused for its prefix
    assert!(!lines[3].contains("require path must start"), "{out}");
    for (line, path) in [(lines[4], "\\child"), (lines[5], "child")] {
        assert!(
            line.contains(&format!(
                "error requiring module \"{path}\": require path must start with a valid prefix"
            )),
            "{out}"
        );
    }
}

/// A load diagnostic that is not UTF-8 is kept, its stray byte replaced, not turned into a conversion error.
#[tokio::test(flavor = "multi_thread")]
async fn a_load_diagnostic_that_is_not_utf8_is_kept() {
    // an alias whose target holds a byte that is not UTF-8: the resolver's own error names the component it could not
    // resolve, byte for byte, so the byte reaches `load_module` (the module's own raised errors are made valid first)
    let out = run(
        &[
            ("main.luau", ""),
            (".config.luau", r#"return { luau = { aliases = { odd = "./a\255b" } } }"#),
            ("child.luau", ECHO),
        ],
        r#"return select(2, pcall(function() return require("@lute/vm").create("@odd/child") end))"#,
    )
    .await
    .unwrap();
    assert!(out.contains("target module error: "), "{out}");
    assert!(out.contains('\u{FFFD}'), "{out}");
}

/// The resolver's message names the path the script gave, whatever separators it used.
#[tokio::test(flavor = "multi_thread")]
async fn a_missing_module_is_named_as_the_script_wrote_it() {
    let out = run(
        &[("child.luau", ECHO)],
        r#"local out = {}
        for _, path in { ".\\missing", ".\\lib\\missing", "./missing" } do
            table.insert(out, select(2, pcall(function() return require("@lute/vm").create(path) end)))
        end
        return table.concat(out, "|")"#,
    )
    .await
    .unwrap();
    for path in [".\\missing", ".\\lib\\missing", "./missing"] {
        assert!(out.contains(&format!("error requiring module \"{path}\": could not resolve")), "{out}");
    }
}
