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
        let dir = std::env::temp_dir().join(format!("neoc-lute-luau-config-{case}-{}", std::process::id()));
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

/// What each entry point says when it is given nothing, or the wrong kind of value, in Lute's words.
#[test]
fn each_entry_point_names_a_missing_or_wrong_argument() -> mlua::Result<()> {
    let text = run(r"local out = {}
        local function try(f, ...) local ok, e = pcall(f, ...) table.insert(out, tostring(ok) .. ':' .. e) end
        try(luau.parse)
        try(luau.parseExpr)
        try(luau.compile)
        try(luau.compile, {})
        try(luau.load)
        try(luau.load, luau.compile('return 1'))
        try(luau.load, 'bytes', '=c')
        try(luau.resolveModule)
        try(luau.resolveModule, './x')
        try(luau.span.create)
        try(luau.span.create, {}, {})
        try(luau.span.create, 'text')
        try(luau.span.create, { beginLine = 1, beginColumn = 1, endLine = 1 })
        return table.concat(out, '\n')")?;
    assert_eq!(
        text,
        "false:missing argument #1 to 'parse' (string expected)\n\
         false:missing argument #1 to 'parseExpr' (string expected)\n\
         false:missing argument #1 to 'compile' (string expected)\n\
         false:invalid argument #1 to 'compile' (string expected, got table)\n\
         false:missing argument #1 to 'load' (CompileResult expected)\n\
         false:missing argument #2 to 'load' (string expected)\n\
         false:invalid argument #1 to 'load' (CompileResult expected, got string)\n\
         false:missing argument #1 to 'resolveModule' (string expected)\n\
         false:missing argument #2 to 'resolveModule' (string expected)\n\
         false:span.create: expected 1 argument, but got 0\n\
         false:span.create: expected 1 argument, but got 2\n\
         false:invalid argument #1 to 'create' (span expected, got string)\n\
         false:invalid argument #1 to 'create' (span expected, got table)"
    );
    Ok(())
}

#[test]
fn parse_expr_tags_each_kind_of_expression() -> mlua::Result<()> {
    let text = run(r#"local tags = {}
        for _, source in { 'nil', 'true', '1', "'s'", '{}', 'function() end', '-x', 'not x', 'a and b', 'x.y',
            'x[1]', 'x:m()', '...', '(a)', '`a{b}`', '-- c\n x' } do
            table.insert(tags, luau.parseExpr(source).tag)
        end
        return table.concat(tags, ' ')"#)?;
    assert_eq!(
        text,
        "nil boolean number string table function unary unary binary indexname index call vararg group \
         interpolatedstring global"
    );
    Ok(())
}

#[test]
fn parse_reports_every_error_with_zero_based_positions() -> mlua::Result<()> {
    let text = run(r"local ok, e = pcall(luau.parse, 'a\nb = = c\n')
        local ok2, e2 = pcall(luau.parseExpr, 'local x = 1')
        local ok3, e3 = pcall(luau.parse, 5)
        return e .. '|' .. e2 .. '|' .. e3")?;
    assert_eq!(
        text,
        "parsing failed:\n(0, 0) - (0, 1): Incomplete statement: expected assignment or a function call\n\
         (1, 4) - (1, 5): Expected identifier when parsing expression, got '='\n\
         |parsing failed:\n(0, 0) - (0, 5): Expected identifier when parsing expression, got 'local'\n\
         (0, 6) - (0, 7): Expected end of file\n\
         |parsing failed:\n(0, 0) - (0, 1): Expected identifier when parsing expression, got '5'\n"
    );
    Ok(())
}

#[test]
fn parse_gives_trivia_locations_and_line_offsets() -> mlua::Result<()> {
    let text = run(r"local result = luau.parse('-- hi\nlocal x = 1 -- one\n\nreturn x')
        local keyword = result.root.statements[1].localKeyword
        local l = keyword.location
        local one = result.root.statements[1].values[1].node.token
        local ret = result.root.statements[2]
        return table.concat({
            keyword.leadingTrivia[1].tag, keyword.leadingTrivia[1].text, keyword.leadingTrivia[2].tag,
            l.beginLine, l.beginColumn, l.endLine, l.endColumn,
            #one.trailingTrivia, one.trailingTrivia[2].tag, one.trailingTrivia[2].text,
            result.lines, table.concat(result.lineOffsets, ','),
            ret.tag, ret.returnKeyword.text, #ret.expressions, result.eof.tag, result.eof.kind,
            luau.parse('--[[ block ]] local t = 1').root.statements[1].localKeyword.leadingTrivia[1].tag,
            #luau.parse('').root.statements,
        }, '|')")?;
    assert_eq!(
        text,
        "comment|-- hi|whitespace|2|1|2|6|3|comment|-- one|4|1,7,26,27|return|return|1|eof|token|blockcomment|0"
    );
    Ok(())
}

#[test]
fn spans_order_by_where_they_begin_then_where_they_end() -> mlua::Result<()> {
    let text = run(r"local function span(a, b, c, d)
            return luau.span.create({ beginLine = a, beginColumn = b, endLine = c, endColumn = d })
        end
        local first, later, nextLine, wide = span(1, 5, 1, 6), span(1, 9, 1, 10), span(2, 1, 2, 2), span(1, 1, 1, 9)
        local same, longer = span(1, 5, 1, 6), span(1, 5, 1, 9)
        local s = luau.span.create({ beginLine = 2, beginColumn = 5, endLine = 3, endColumn = 1 })
        return table.concat({
            tostring(first < later), tostring(later < first), tostring(first < nextLine), tostring(nextLine < first),
            tostring(wide < first), tostring(first < wide), tostring(first < first), tostring(first < same),
            tostring(first < longer), tostring(longer < first),
            s.beginLine, s.beginColumn, s.endLine, s.endColumn, tostring(table.isfrozen(s)),
        }, '|')")?;
    assert_eq!(text, "true|false|true|false|true|false|false|false|true|false|2|5|3|1|true");
    Ok(())
}

#[test]
fn compile_levels_default_and_error_per_field() -> mlua::Result<()> {
    let text = run(r"local source = 'local function f(a) local b = a * 2 return b end\nreturn f(21)'
        local baseline = luau.compile(source, { optimizationlevel = 1, debuglevel = 1, coveragelevel = 0 }).bytecode
        local out = { tostring(luau.compile(source).bytecode == baseline), tostring(luau.compile(source, {}).bytecode == baseline) }
        -- one field at a time from the baseline: each changes the bytecode, and the results stay the same
        for _, case in { { 'optimizationlevel', 0 }, { 'optimizationlevel', 2 }, { 'debuglevel', 0 }, { 'debuglevel', 2 },
            { 'coveragelevel', 1 }, { 'coveragelevel', 2 } } do
            local options = { optimizationlevel = 1, debuglevel = 1, coveragelevel = 0 }
            options[case[1]] = case[2]
            local compiled = luau.compile(source, options)
            table.insert(out, tostring(compiled.bytecode == baseline) .. tostring(luau.load(compiled, '=f')()))
        end
        for _, field in { 'optimizationlevel', 'debuglevel', 'coveragelevel' } do
            local ok, e = pcall(luau.compile, source, { [field] = 'high' })
            table.insert(out, e)
        end
        table.insert(out, tostring(typeof(luau.compile('x = = 1'))))
        return table.concat(out, '|')")?;
    assert_eq!(
        text,
        "true|false|false42|false42|false42|false42|false42|false42|Expected number for field \"optimizationlevel\"|\
         Expected number for field \"debuglevel\"|Expected number for field \"coveragelevel\"|CompileResult"
    );
    Ok(())
}

#[test]
fn load_names_the_chunk_as_luau_does_and_passes_the_arguments() -> mlua::Result<()> {
    let text = run(r#"local function fails(source, name, env)
            local ok, e = pcall(luau.load(luau.compile(source), name, env))
            return e
        end
        local _, bad = pcall(luau.load, luau.compile('x = = 1'), '=bad')
        local out = {
            fails('return y.z', '=named', {}),
            fails('local a = 1\nerror("boom")', 'named'),
            fails('local a = 1\nerror("boom")', '@dir/file.luau'),
            tostring(luau.load(luau.compile('return print ~= nil'), '=c')()),
            tostring(luau.load(luau.compile('return print == nil'), '=c', {})()),
            table.concat({ luau.load(luau.compile('return ...'), '=c', nil)(1, 2, 3) }, ','),
            bad,
        }
        return table.concat(out, '|')"#)?;
    assert_eq!(
        text,
        "named:1: attempt to index nil with 'z'|[string \"named\"]:2: boom|dir/file.luau:2: boom|true|true|1,2,3|\
         bad:1: Expected identifier when parsing expression, got '='"
    );
    Ok(())
}

/// A folder with the files of `files` (path and text), and its path as a script writes it.
fn project(name: &str, files: &[(&str, &str)]) -> mlua::Result<(std::path::PathBuf, String)> {
    let dir = std::env::temp_dir().join(format!("neoc-lute-luau-{name}-{}", std::process::id()));
    for (path, text) in files {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().expect("a file has a folder"))
            .map_err(mlua::Error::external)?;
        std::fs::write(file, text).map_err(mlua::Error::external)?;
    }
    let base = dir.to_string_lossy().replace('\\', "/");
    Ok((dir, base))
}

#[test]
fn resolve_module_finds_init_modules_and_aliases() -> mlua::Result<()> {
    let (dir, base) = project(
        "aliases",
        &[
            ("main.luau", "return 1"),
            ("sub/init.luau", "return 2"),
            ("sub/inner.luau", "return 3"),
            ("libs/thing.luau", "return 4"),
            (".luaurc", r#"{ "aliases": { "libs": "./libs" } }"#),
            ("other/main.luau", "return 5"),
            ("other/pkg/mod.luau", "return 6"),
            ("other/.config.luau", r#"return { luau = { aliases = { pkg = "./pkg" } } }"#),
        ],
    )?;
    let text = run(&format!(
        r"local base = '{base}'
        local out = {{}}
        for _, case in {{
            {{ './sub', '/main.luau' }}, {{ './sub/inner', '/main.luau' }}, {{ '@libs/thing', '/main.luau' }},
            {{ '@pkg/mod', '/other/main.luau' }}, {{ '../sub/inner', '/other/main.luau' }},
        }} do
            local ok, result = pcall(luau.resolveModule, case[1], '@' .. base .. case[2])
            table.insert(out, tostring(ok) .. ':' .. result:sub(#base + 1))
        end
        return table.concat(out, '|')"
    ));
    std::fs::remove_dir_all(&dir).map_err(mlua::Error::external)?;
    assert_eq!(
        text?,
        "true:/sub/init.luau|true:/sub/inner.luau|true:/libs/thing.luau|true:/other/pkg/mod.luau|\
         true:/sub/inner.luau"
    );
    Ok(())
}

#[test]
fn resolve_module_refuses_in_lutes_words() -> mlua::Result<()> {
    let (dir, base) = project("refusals", &[("main.luau", "return 1"), ("dep.luau", "return 2")])?;
    let text = run(&format!(
        r"local main = '@{base}/main.luau'
        local out = {{}}
        for _, case in {{
            {{ './missing', main }}, {{ '@nobody/thing', main }}, {{ 'dep', main }}, {{ './dep', '{base}/main.luau' }},
            {{ './dep.luau', main }}, {{ '', main }},
        }} do
            local ok, e = pcall(luau.resolveModule, case[1], case[2])
            table.insert(out, tostring(ok) .. ':' .. e)
        end
        return table.concat(out, '\n')"
    ));
    std::fs::remove_dir_all(&dir).map_err(mlua::Error::external)?;
    assert_eq!(
        text?,
        "false:could not resolve child component \"missing\"\n\
         false:@nobody is not a valid alias\n\
         false:require path must start with a valid prefix: ./, ../, or @\n\
         false:requirer chunkname must start with '@'\n\
         false:could not resolve child component \"dep.luau\"\n\
         false:require path must start with a valid prefix: ./, ../, or @"
    );
    Ok(())
}
