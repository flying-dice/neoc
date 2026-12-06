use std::sync::Arc;

use neoc_vm_core::Life;
use neoc_vm_core::mlua::{self, Lua};
use neoc_vm_core::package::{PackageConfig, make_engine};
use neoc_vm_core::resolve::MemorySource;
use neoc_vm_core::scheduler::Scheduler;

/// Runs `main` (named `main.luau`) on an engine that reads `files`, and gives what it returns as a string.
async fn run(files: &[(&str, &str)], main: &str) -> mlua::Result<String> {
    let files =
        MemorySource::new(files.iter().map(|(name, text)| ((*name).to_owned(), text.as_bytes().to_vec())));
    let config = PackageConfig {
        lua_path: Some(";;".to_owned()),
        lua_cpath: Some(";;".to_owned()),
        ..PackageConfig::default()
    }
    .reading(Arc::new(files));
    let lua: Lua = make_engine(Life::new(), &config)?;
    let wrapped = format!("package.__out = (function()\n{main}\nend)()");
    let function = lua.load(wrapped).set_name("main.luau").into_function()?;
    Scheduler::run(&lua, function).await?;
    lua.globals().get::<mlua::Table>("package")?.get::<String>("__out")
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
        local t = { n = 1, s = "x" }
        local back, counter = c.bump(t)
        local _, second = c.bump({ n = 0 })
        return table.concat({ tostring(t.n), tostring(back.n), back.s, tostring(counter), tostring(second),
            tostring(c.skipped), tostring(select("#", c.nothing())) }, ",")"##,
    )
    .await;
    assert_eq!(out.unwrap(), "1,2,x,1,2,nil,0");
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
        local _, raises = pcall(vm.create, "./raises")
        local _, notable = pcall(vm.create, "./notable")
        local c = vm.create("./calls")
        local _, refused = pcall(c.same, function() end)
        local _, failed = pcall(c.fail)
        return table.concat({ raises:match("^[^\n]*"), notable, refused, failed }, "|")"#,
    )
    .await
    .unwrap();
    let parts: Vec<&str> = out.split('|').collect();
    assert_eq!(parts[0], "Failed to spawn, target module error: boom");
    assert_eq!(parts[1], "Module ./notable did not return a table");
    assert!(parts[2].ends_with("Failed to copy arguments between VMs"), "{}", parts[2]);
    assert_eq!(parts[3], "bad");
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
        task.spawn(function() table.insert(order, c.after("long", 0.3)) end)
        task.spawn(function() table.insert(order, c.after("short", 0.05)) end)
        while #order < 2 do task.wait(0.01) end
        return table.concat(order, ",")"#,
    )
    .await;
    assert_eq!(out.unwrap(), "short,long");
}
