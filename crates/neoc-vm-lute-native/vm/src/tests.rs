use std::sync::Arc;

use neoc_vm_core::Life;
use neoc_vm_core::engine::{install_runtime_state, make_bare_engine};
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
        make_engine(Life::new(), &config)?
    } else {
        let lua = make_bare_engine()?;
        install_runtime_state(&lua, Life::new())?;
        install(&lua, &config)?;
        lua
    };
    let wrapped = format!("package.__out = (function()\n{main}\nend)()");
    let function = lua.load(wrapped).set_name("@main.luau").into_function()?;
    Scheduler::run(&lua, function).await?;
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
        return table.concat({ boolean, none, light, vm.create(12).name() }, "|")"#,
    )
    .await
    .unwrap();
    assert_eq!(
        out,
        "invalid argument #1 to 'create' (string expected, got boolean)|\
         missing argument #1 to 'create' (string expected)|\
         invalid argument #1 to 'create' (string expected, got userdata)|twelve"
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
