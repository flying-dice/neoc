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
         invalid argument #1 to 'create' (string expected, got no value)|\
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
