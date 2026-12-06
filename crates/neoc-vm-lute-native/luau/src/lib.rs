//! `@lute/luau`, as Lute's `lute/luau` builds it (`luteopen_luau`): Luau's parser exposed as Lute's syntax tree
//! (`parse`, `parseExpr`, `span`), its compiler (`compile`, `load`) and its module resolver (`resolveModule`).
//!
//! The module is Lute's own C++ (`cpp/`, from Lute v1.0.0), compiled against the Luau that mlua links and called by the
//! engine as a C function: walking Luau's C++ syntax tree has no safe Rust route, since mlua binds Luau's VM and
//! compiler but not its parser. What changed from Lute's C++ is listed at the top of each file in `cpp/`.
//!
//! - `typeofModule` is absent: it runs Luau's type checker (`Analysis`), which neoc does not build.
//! - `load` runs only what `compile` returned in the same process: the result is a userdata only `compile` makes, as in
//!   Lute, so bytecode read from a file or a string cannot be run (neoc's decision 015, never run Luau bytecode a person
//!   hands over, since Luau does not verify it).
//! - `resolveModule` resolves on the file system as Lute does, with Luau's require navigator and `.luaurc` aliases.
//!   It can test whether a file exists anywhere on disk, not only in the folder `require` is confined to. A
//!   `.config.luau` it runs gets 2 seconds, as in Luau's own `require` (Lute sets no limit): one that runs longer is
//!   stopped, and `resolveModule` raises "configuration execution timed out".
//! - `parse` reads Luau 0.740's grammar, which Lute's 0.716 does not: `const x = 1` and `const function f() end`
//!   keep their keyword (`localKeyword.text` is `"const"`), so `@std/syntax` prints them back unchanged.
//! - Two crashes of Lute's own file are fixed: `load` refuses an environment that is not a table, and a `[[...]]`
//!   string singleton type parses (as `quoteStyle = "block"`) instead of ending the process.
//!
//! The build (`build.rs`) refuses a `Cargo.lock` whose `luau0-src` is not the one the headers in `luau/` came from.

// The C++ half is entered through the Lua C API: registering its entry point as a C function is unsafe by nature.
// This crate is where that is done, and the one `unsafe` block below is all of it.
#![allow(unsafe_code)]

use std::ffi::c_int;

use neoc_vm_core::mlua::{self, Lua, Table, ffi};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "luau", open }
}

unsafe extern "C-unwind" {
    /// `cpp/luau.cpp`: pushes the module's table, as Lute's `luteopen_luau` does. A `lua_CFunction`.
    fn neoc_luteopen_luau(state: *mut ffi::lua_State) -> c_int;
}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or its functions.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    // SAFETY: `neoc_luteopen_luau` is a `lua_CFunction` compiled against the headers of the Luau linked here (the
    // build checks the version), so the engine may call it like any C function: it uses only the Lua C API on the
    // state it is given and returns the count of values it pushed (1, the table). Its functions and the errors they
    // raise (C++ exceptions, as mlua's Luau is built) stay inside the engine's protected calls: the engine calls them,
    // never Rust code directly, so no exception crosses a Rust frame. What a script passes them is checked before it
    // reaches a Luau call that trusts its type: `load` takes only a compile result's userdata and a table (or nothing)
    // as its environment, the rest take strings or span tables read through the checked C API; the syntax walk keeps
    // the Lua stack balanced for every node Luau 0.740 builds (its feature-flagged syntax is off) and raises an error,
    // never reads outside the source, when a position is missing. Each is marked `neoc:` in `cpp/` and tested below.
    let opener = unsafe { lua.create_c_function(neoc_luteopen_luau) }?;
    opener.call(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(code: &str) -> mlua::Result<String> {
        let lua = Lua::new();
        lua.globals().set("luau", open(&lua)?)?;
        lua.load(code).eval::<String>()
    }

    #[test]
    fn the_module_offers_what_is_built() -> mlua::Result<()> {
        let text = run(r"local names = {}
            for name in luau do table.insert(names, name) end
            table.sort(names)
            return table.concat(names, ',') .. '|' .. tostring(table.isfrozen(luau))")?;
        assert_eq!(text, "compile,load,parse,parseExpr,resolveModule,span|true");
        Ok(())
    }

    #[test]
    fn parse_gives_lutes_tree_with_trivia() -> mlua::Result<()> {
        let text = run(r"local result = luau.parse('-- hi\nlocal x = 1')
            local stat = result.root.statements[1]
            local keyword = stat.localKeyword
            return table.concat({
                stat.tag, keyword.text, keyword.leadingTrivia[1].tag, keyword.leadingTrivia[1].text,
                stat.values[1].node.tag, tostring(stat.values[1].node.value), tostring(result.lines),
                tostring(table.isfrozen(result.root)),
            }, '|')")?;
        assert_eq!(text, "local|local|comment|-- hi|number|1|2|true");
        Ok(())
    }

    #[test]
    fn a_parse_error_is_lutes_message() -> mlua::Result<()> {
        let text = run("local ok, e = pcall(luau.parse, 'local') return type(e) .. ':' .. e")?;
        assert!(text.starts_with("string:"), "{text}");
        assert!(text.contains("parsing failed:\n(0, 5) - (0, 5): "), "{text}");
        Ok(())
    }

    #[test]
    fn parse_expr_and_spans() -> mlua::Result<()> {
        let text = run(r"local e = luau.parseExpr('a + b')
            local a = luau.span.create({ beginLine = 1, beginColumn = 1, endLine = 1, endColumn = 2 })
            local b = luau.span.create({ beginLine = 1, beginColumn = 3, endLine = 1, endColumn = 4 })
            return e.tag .. '|' .. e.operator.text .. '|' .. tostring(a < b) .. '|' .. tostring(b < a)")?;
        assert_eq!(text, "binary|+|true|false");
        Ok(())
    }

    #[test]
    fn load_runs_what_compile_returned() -> mlua::Result<()> {
        let text = run(r"local compiled = luau.compile('return x + 1')
            local f = luau.load(compiled, '=chunk', { x = 41 })
            return typeof(compiled) .. '|' .. type(compiled.bytecode) .. '|' .. tostring(f())")?;
        assert_eq!(text, "CompileResult|string|42");
        Ok(())
    }

    #[test]
    fn load_refuses_bytes_that_did_not_come_from_compile() -> mlua::Result<()> {
        let text = run(r"local bytes = luau.compile('return 1').bytecode
            local ok, e = pcall(luau.load, bytes, '=chunk')
            local ok2, e2 = pcall(luau.load, { bytecode = bytes }, '=chunk')
            return tostring(ok) .. '|' .. e .. '|' .. tostring(ok2) .. '|' .. e2")?;
        assert!(text.starts_with("false|"), "{text}");
        assert!(text.contains("CompileResult expected"), "{text}");
        assert!(text.contains("|false|"), "{text}");
        Ok(())
    }

    #[test]
    fn load_refuses_an_environment_that_is_not_a_table() -> mlua::Result<()> {
        // each once killed the process: `luau_load` read the value as a table pointer
        let text = run(r"local compiled = luau.compile('return 1')
            local out = {}
            for _, env in { 42, 'some string', true, false, function() end, compiled } do
                local ok, e = pcall(luau.load, compiled, '=c', env)
                table.insert(out, tostring(ok) .. ':' .. tostring(string.find(e, 'table expected', 1, true) ~= nil))
            end
            local f = luau.load(compiled, '=c', nil)
            table.insert(out, tostring(f()))
            return table.concat(out, ',')")?;
        assert_eq!(text, "false:true,false:true,false:true,false:true,false:true,false:true,1");
        Ok(())
    }

    #[test]
    fn parse_keeps_the_const_keyword() -> mlua::Result<()> {
        let text = run(r"local stat = luau.parse('const x = 1').root.statements[1]
            local func = luau.parse('const function f() end').root.statements[1]
            local plain = luau.parse('local y = 2').root.statements[1]
            return table.concat({
                stat.tag, stat.localKeyword.text, stat.variables[1].node.name.text,
                func.tag, func.localKeyword.text, plain.localKeyword.text,
            }, '|')")?;
        assert_eq!(text, "local|const|x|localfunction|const|local");
        Ok(())
    }

    #[test]
    fn a_block_string_singleton_type_parses() -> mlua::Result<()> {
        // Lute pushed nothing for these: the walk's stack drifted and, repeated, ended the process
        let text = run(r"local alias = luau.parse('type T = [==[x]==]').root.statements[1]
            local key = luau.parse('type U = { [ [[k]] ]: number, z: string }').root.statements[1].type.entries[1].key
            local many = {}
            for i = 1, 300 do table.insert(many, 'type T' .. i .. ' = [[x]] | { [ [[y]] ]: number }') end
            local ok = pcall(luau.parse, table.concat(many, '\n'))
            return table.concat({
                alias.tag, alias.type.tag, alias.type.quoteStyle, tostring(alias.type.blockDepth), alias.type.token.text,
                key.quoteStyle, tostring(key.blockDepth), key.token.text, tostring(ok),
            }, '|')")?;
        assert_eq!(text, "typealias|string|block|2|x|block|0|k|true");
        Ok(())
    }

    /// A block string over several lines, as a table type's key or as an expression: its span and its token's end
    /// on the line where it ends, not on its first line.
    #[test]
    fn a_multi_line_block_string_ends_on_its_last_line() -> mlua::Result<()> {
        let text = run(
            r"local entry = luau.parse('type U = { [ [[a\nbc]] ]: number }').root.statements[1].type.entries[1]
            local expr = luau.parse('local s = [[x\nyz]]').root.statements[1].values[1].node
            local function span(s) return `{s.beginLine}:{s.beginColumn}-{s.endLine}:{s.endColumn}` end
            return table.concat({
                span(entry.key.location), span(entry.key.token.location), span(entry.colon.location),
                span(expr.token.location),
            }, '|')",
        )?;
        assert_eq!(text, "1:14-2:3|1:14-2:3|2:7-2:8|1:11-2:3");
        Ok(())
    }

    #[test]
    fn span_numbers_out_of_range_are_clamped() -> mlua::Result<()> {
        let text = run(
            r"local s = luau.span.create({ beginLine = 0/0, beginColumn = 1e300, endLine = -1e300, endColumn = 3 })
            return tostring(s.beginLine) .. '|' .. tostring(s.endColumn)",
        )?;
        assert_eq!(text, "0|3");
        Ok(())
    }

    #[test]
    fn resolve_module_stops_a_config_that_never_ends() -> mlua::Result<()> {
        // on the config's main thread, and in a coroutine it starts (whose errors `wrap` passes on)
        for (case, config) in [
            ("main", "while true do end\nreturn {}"),
            ("coroutine", "coroutine.wrap(function() while true do end end)()\nreturn {}"),
        ] {
            let dir =
                std::env::temp_dir().join(format!("neoc-lute-luau-config-{case}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).map_err(mlua::Error::external)?;
            std::fs::write(dir.join(".config.luau"), config).map_err(mlua::Error::external)?;
            std::fs::write(dir.join("main.luau"), "return 1").map_err(mlua::Error::external)?;
            let main = dir.join("main.luau").to_string_lossy().replace('\\', "/");
            let started = std::time::Instant::now();
            let text = run(&format!(
                r"local ok, e = pcall(luau.resolveModule, '@alias/thing', '@{main}')
                return tostring(ok) .. '|' .. e"
            ));
            let took = started.elapsed();
            std::fs::remove_dir_all(&dir).map_err(mlua::Error::external)?;
            let text = text?;
            assert!(text.starts_with("false|"), "{case}: {text}");
            assert!(text.contains("configuration execution timed out"), "{case}: {text}");
            assert!(took < std::time::Duration::from_secs(10), "{case}: took {took:?}");
        }
        Ok(())
    }

    #[test]
    fn resolve_module_finds_files_as_lute_does() -> mlua::Result<()> {
        let dir = std::env::temp_dir().join(format!("neoc-lute-luau-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(mlua::Error::external)?;
        std::fs::write(dir.join("main.luau"), "return 1").map_err(mlua::Error::external)?;
        std::fs::write(dir.join("dep.luau"), "return 2").map_err(mlua::Error::external)?;
        let main = dir.join("main.luau").to_string_lossy().replace('\\', "/");
        let text = run(&format!(
            r"local main = '{main}'
            local dep = luau.resolveModule('./dep', '@' .. main)
            local this = luau.resolveModule('@self', '@' .. main)
            local ok, e = pcall(luau.resolveModule, './missing', '@' .. main)
            local ok2, e2 = pcall(luau.resolveModule, './dep', main)
            return dep:sub(-9) .. '|' .. tostring(this == main) .. '|' .. tostring(ok) .. '|' .. e2"
        ));
        std::fs::remove_dir_all(&dir).map_err(mlua::Error::external)?;
        assert_eq!(text?, "/dep.luau|true|false|requirer chunkname must start with '@'");
        Ok(())
    }
}
