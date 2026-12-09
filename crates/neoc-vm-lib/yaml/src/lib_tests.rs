//! Unit tests of `@neoc/yaml`: the former `vnd:serde_yaml` module's tests, ported (the same scripts and expectations,
//! with the module required as `@neoc/yaml`), kept out of lib.rs so that coverage measures the module, not its tests.

use mlua::prelude::*;

/// A Luau engine with the module as the global `yaml`, and test streams: `writer` keeps what it is given,
/// `broken_reader` and `broken_writer` fail as a stream does (`nil, err`).
fn engine() -> Lua {
    let lua = neoc_vm_core::make_engine().expect("engine");
    let module: LuaTable = lua.load(r#"return require("@neoc/yaml")"#).eval().unwrap();
    lua.globals().set("yaml", module).unwrap();
    lua.load(
        r#"
        written = ""
        reader_of = function(text) return { read_all = function() return text end } end
        writer = { write = function(_, text) written ..= text end }
        broken_reader = { read_all = function() return nil, { kind = "broken_pipe", reason = "the pipe is closed" } end }
        broken_writer = { write = function() return nil, { kind = "other", reason = "read-only" } end }
        "#,
    )
    .exec()
    .unwrap();
    lua
}

fn eval<T: FromLuaMulti>(code: &str) -> T {
    engine().load(code).eval().unwrap()
}

#[test]
fn decodes_mappings_sequences_and_scalars() {
    let ok: bool = eval(
        r#"
        local doc, err = yaml.decode_string("name: alice\nage: 30\nratio: 0.5\non: true\nnums: [1, 2, 3]\ndb:\n  host: localhost\njobs:\n  - id: 1\n  - id: 2\n")
        assert(err == nil)
        assert(doc.name == "alice" and doc.age == 30 and doc.ratio == 0.5 and doc.on == true)
        assert(#doc.nums == 3 and doc.nums[3] == 3 and doc.db.host == "localhost" and doc.jobs[2].id == 2)
        local list = assert(yaml.decode_string("- a\n- b\n"))
        assert(list[1] == "a" and list[2] == "b")
        assert(yaml.decode_string("hello\n") == "hello")
        assert(yaml.decode_string("true\n") == true and yaml.decode_string("42") == 42)
        return true
        "#,
    );
    assert!(ok);
}

#[test]
fn null_is_nil() {
    let ok: bool = eval(
        r##"
        local doc = assert(yaml.decode_string("key: null\nother: ~\nkept: 1\nlist: [1, null, 3]\n"))
        assert(doc.key == nil and doc.other == nil and doc.kept == 1)
        assert(doc.list[1] == 1 and doc.list[2] == nil and doc.list[3] == 3)
        for _, text in { "", "~", "null", "# only a comment\n" } do
            local value, err = yaml.decode_string(text)
            assert(value == nil and err == nil)
        end
        return true
        "##,
    );
    assert!(ok);
}

#[test]
fn yaml_specifics_are_flattened_to_plain_data() {
    let seen: Vec<String> = eval(
        r#"
        local doc = assert(yaml.decode_string('1: one\ntrue: yes\nat: 2001-12-14t21:59:43.10-05:00\nhex: 0x10\nbase: &x [1]\ncopy: *x\nnan: .nan\ntext: |\n  two\n  lines\n'))
        assert(doc.nan == nil and doc.hex == 16)
        doc.copy[1] = 2
        assert(doc.base[1] == 1, "an alias is a copy")
        return { doc["1"], doc["true"], doc.at, doc.text }
        "#,
    );
    assert_eq!(seen, ["one", "yes", "2001-12-14t21:59:43.10-05:00", "two\nlines\n"]);
}

#[test]
fn invalid_yaml_is_a_typed_error() {
    let (kind, line, column, reason, text): (String, u32, u32, String, String) = eval(
        r#"
        local doc, err = yaml.decode_string("ok: 1\nkey: *nope")
        assert(doc == nil and err.op == "@neoc/yaml.decode_string")
        return err.kind, err.line, err.column, err.reason, tostring(err)
        "#,
    );
    assert_eq!(
        (kind.as_str(), line, column, reason.as_str()),
        ("syntax", 2, 6, "alias references unknown anchor")
    );
    assert!(
        text.contains("yaml.decode_string")
            && text.contains("line 2, column 6: alias references unknown anchor"),
        "got: {text}"
    );

    let unclosed: (u32, String) =
        eval(r#"local _, err = yaml.decode_string("key: [unclosed"); return err.line, err.reason"#);
    assert_eq!(unclosed.0, 1);
    assert!(unclosed.1.contains("unclosed bracket"), "got: {}", unclosed.1);
}

#[test]
fn what_plain_data_cannot_hold_is_refused() {
    let kinds: Vec<String> = eval(
        r#"
        local out = {}
        for _, text in { "!Tag x", "a: !Tag {b: 1}", "? [1, 2]\n: v", "a: \255", "a: 1\n---\nb: 2" } do
            local doc, err = yaml.decode_string(text)
            assert(doc == nil and type(err.reason) == "string")
            table.insert(out, err.kind)
        end
        return out
        "#,
    );
    assert_eq!(kinds, ["syntax", "syntax", "syntax", "invalid", "invalid"]);
}

/// `serde_yaml` stops nesting at its recursion limit.
#[test]
fn deeply_nested_yaml_is_an_error_not_a_stack_overflow() {
    let reason: String = eval(
        r#"
        local doc, err = yaml.decode_string(("["):rep(100000) .. ("]"):rep(100000))
        assert(doc == nil and err.kind == "syntax")
        return err.reason
        "#,
    );
    assert!(reason.contains("recursion limit"), "got: {reason}");
}

#[test]
fn encodes_plain_data() {
    let seen: Vec<String> = eval(
        r#"
        return {
            yaml.encode({ name = "bob", age = 25, ratio = 1.5, on = true, tags = { "a", "b" }, server = { host = "localhost" } }),
            yaml.encode(42),
            yaml.encode(true),
            yaml.encode("hello"),
            yaml.encode(nil),
            yaml.encode({ 1, { id = 2 } }),
            yaml.encode({ text = "two\nlines", n = 0 / 0 }),
        }
        "#,
    );
    assert_eq!(
        seen,
        [
            "age: 25\nname: bob\n\"on\": true\nratio: 1.5\nserver:\n  host: localhost\ntags:\n- a\n- b\n",
            "42\n",
            "true\n",
            "hello\n",
            "null\n",
            "- 1\n- id: 2\n",
            "\"n\": null\ntext: |-\n  two\n  lines\n",
        ]
    );
}

#[test]
fn round_trips() {
    let ok: bool = eval(
        r#"
        local original = { user = { name = "carol", active = true, scores = { 1, 2.5 } }, list = { { id = 1 }, { id = 2 } } }
        local decoded = assert(yaml.decode_string((assert(yaml.encode(original)))))
        assert(decoded.user.name == "carol" and decoded.user.active == true and decoded.user.scores[2] == 2.5)
        assert(decoded.list[2].id == 2)
        return yaml.decode_string((yaml.encode(42))) == 42
        "#,
    );
    assert!(ok);
}

/// A buffer is refused, never turned into a sequence of numbers.
#[test]
fn a_buffer_is_refused() {
    let refused: Vec<String> = eval(
        r"
        local deep = { buffer.create(2) }
        for _ = 2, 100 do
            deep = { inner = deep }
        end
        local out = {}
        for _, value in { buffer.create(2), { list = { 1, buffer.create(2) } }, deep } do
            local ok, err = pcall(yaml.encode, value)
            assert(not ok)
            table.insert(out, tostring(err))
        end
        return out
        ",
    );
    assert_eq!(refused.len(), 3);
    assert!(
        refused.iter().all(|e| e.contains("yaml.encode: argument #1 'value'") && e.contains("byte array")),
        "{refused:#?}"
    );
}

#[test]
fn what_is_not_plain_data_is_refused_as_an_argument() {
    let ok: bool = eval(
        r#"
        for _, value in { print, { f = print }, { list = { 1, print } }, coroutine.create(print) } do
            local ok, err = pcall(yaml.encode, value)
            assert(not ok and tostring(err):find("yaml.encode: argument #1 'value'", 1, true))
            assert(not pcall(yaml.encode_to, value, writer) and written == "")
        end
        return not pcall(yaml.decode_string, 42) and not pcall(yaml.decode_string, nil)
        "#,
    );
    assert!(ok);
}

/// A table that contains itself, or nests too deep, is plain data that cannot be written: `unsupported`, found while
/// the value is still a Lua value, with nothing sent to a writer.
#[test]
fn a_cycle_or_too_deep_a_value_is_unsupported() {
    let reasons: Vec<String> = eval(
        r#"
        local function nest(levels)
            local value = {}
            for _ = 2, levels do value = { value } end
            return value
        end
        local cyclic = { name = "loop" }
        cyclic.self = cyclic
        local indirect = { { } }
        indirect[1][1] = indirect
        -- 128 levels are written; the 129th is not
        assert(yaml.encode(nest(128)) ~= nil)
        local out = {}
        for _, value in { cyclic, indirect, nest(129), nest(100000) } do
            local text, err = yaml.encode(value)
            assert(text == nil and err ~= nil and err.kind == "unsupported" and err.op == "@neoc/yaml.encode")
            local ok, failed = yaml.encode_to(value, writer)
            assert(ok == nil and failed ~= nil and failed.kind == "unsupported" and written == "")
            table.insert(out, err.reason)
        end
        return out
        "#,
    );
    assert!(reasons[0].contains("contains itself") && reasons[1].contains("contains itself"), "{reasons:#?}");
    assert!(reasons[2].contains("nests more than 128 levels") && reasons[3] == reasons[2], "{reasons:#?}");
}

/// The same table reached twice is written twice and counted twice; only a table reached from itself is a cycle.
#[test]
fn a_shared_table_is_not_a_cycle_and_counts_each_time() {
    let ok: bool = eval(
        r#"
        local shared = { 1, 2, 3 }
        local text = assert(yaml.encode({ a = shared, b = shared }))
        assert(text == "a:\n- 1\n- 2\n- 3\nb:\n- 1\n- 2\n- 3\n", text)
        -- 4 nodes in `shared`, referenced 50000 times, is 200000 nodes and more than the limit allows
        local many = {}
        for i = 1, 50000 do many[i] = shared end
        local none, err = yaml.encode(many)
        assert(none == nil and err ~= nil and err.kind == "unsupported")
        local fewer = {}
        for i = 1, 49999 do fewer[i] = shared end
        assert(yaml.encode(fewer) ~= nil)
        return true
        "#,
    );
    assert!(ok);
}

/// What is counted is the shape that is written, not the occupied slots: a list written with its `nil` slots is `null`s,
/// each a node, and a vector is a list of its components.
#[test]
fn nil_slots_and_vector_components_are_counted_as_the_nodes_they_are_written_as() {
    let seen: Vec<String> = eval(
        r#"
        local MAX_NODES = 200000
        -- a list with a hole is written to its length: `null` for the hole
        assert(yaml.encode({ 1, nil, 3 }) == "- 1\n- null\n- 3\n")
        -- a list of `n` slots with only the last occupied is `n` nodes and the list: at the limit with 199999 slots, over it
        -- with 200000
        local function sparse(slots)
            local list = table.create(slots)
            list[slots] = 1
            return list
        end
        local text = assert(yaml.encode(sparse(MAX_NODES - 1)))
        assert(#text == 7 * (MAX_NODES - 2) + 4, #text)
        local none, past = yaml.encode(sparse(MAX_NODES))
        assert(none == nil and past ~= nil and past.kind == "unsupported")
        -- a vector is 1 node and 3 components: 50000 of them in a list are 250001 nodes
        local many = {}
        for i = 1, 50000 do many[i] = vector.create(1, 2, 3) end
        local no_list, too_many = yaml.encode(many)
        assert(no_list == nil and too_many ~= nil and too_many.kind == "unsupported")
        local fewer = {}
        for i = 1, 49999 do fewer[i] = vector.create(1, 2, 3) end
        assert(yaml.encode(fewer) ~= nil)
        return { assert(yaml.encode(vector.create(1, 2.5, 3))), assert(yaml.encode({ v = vector.create(0, 0, 0) })) }
        "#,
    );
    assert_eq!(seen, ["- 1.0\n- 2.5\n- 3.0\n", "v:\n- 0.0\n- 0.0\n- 0.0\n"]);
}

/// A vector is written as a list, one more collection level: as a leaf it is the 128th level at most, as a table is.
#[test]
fn a_vector_at_the_leaf_counts_as_a_level_of_nesting() {
    let reason: String = eval(
        r"
        local function wrap(levels, leaf)
            local value = leaf
            for _ = 1, levels do value = { value } end
            return value
        end
        local v = vector.create(1, 2, 3)
        assert(yaml.encode(v) ~= nil)
        -- 127 tables and the vector are 128 levels; 128 tables and the vector are 129
        assert(yaml.encode(wrap(127, v)) ~= nil and yaml.encode(wrap(127, {})) ~= nil)
        local none, past = yaml.encode(wrap(128, v))
        assert(none == nil and past ~= nil and past.kind == 'unsupported' and past.op == '@neoc/yaml.encode')
        local ok, refused = yaml.encode_to(wrap(128, v), writer)
        assert(ok == nil and refused ~= nil and refused.kind == 'unsupported' and written == '')
        return past.reason
        ",
    );
    assert!(reason.contains("nests more than 128 levels"), "{reason}");
}

#[test]
fn text_at_the_scalar_byte_limit_is_written_and_one_byte_more_is_refused() {
    let seen: String = eval(
        r#"
        local limit = 8 * 1024 * 1024
        -- a key counts with its value: `k` and limit - 1 bytes
        local at = assert(yaml.encode({ k = string.rep("a", limit - 1) }))
        assert(#at > limit - 1)
        local none, past = yaml.encode({ k = string.rep("a", limit) })
        assert(none == nil and past ~= nil and past.kind == "unsupported")
        local _, refused = yaml.encode_to({ k = string.rep("a", limit) }, writer)
        assert(refused ~= nil and refused.kind == "unsupported" and written == "")
        return past.reason
        "#,
    );
    assert!(seen.contains("bytes of text"), "{seen}");
}

#[test]
fn decode_reads_a_reader_to_its_end() {
    let ok: bool = eval(
        r##"
        local doc, err = yaml.decode(reader_of("# skipped\nname: alice\ntags: [a, b]\n"))
        assert(err == nil)
        assert(doc.name == "alice" and doc.tags[2] == "b")
        local empty, none = yaml.decode(reader_of(""))
        return empty == nil and none == nil
        "##,
    );
    assert!(ok);
}

#[test]
fn what_a_reader_gives_can_fail_three_ways() {
    let seen: Vec<String> = eval(
        r#"
        local doc, syntax = yaml.decode(reader_of("key: [unclosed"))
        assert(doc == nil and syntax.kind == "syntax" and syntax.line >= 1)
        local _, invalid = yaml.decode(reader_of("a: 1\n---\nb: 2\n"))
        assert(invalid.kind == "invalid")
        local _, failed = yaml.decode(broken_reader)
        assert(failed.kind == "io" and failed.reason == "the pipe is closed")
        local _, nameless = yaml.decode({ read_all = function() return nil end })
        assert(nameless.kind == "io" and nameless.reason == "the reader failed")
        return { syntax.op, invalid.op, tostring(failed) }
        "#,
    );
    assert_eq!(seen[0], "@neoc/yaml.decode");
    assert_eq!(seen[1], "@neoc/yaml.decode");
    assert!(seen[2].contains("yaml.decode") && seen[2].contains("io: the pipe is closed"), "{seen:#?}");
}

#[test]
fn encode_to_writes_what_encode_gives() {
    let (ok, written): (bool, String) = eval(
        r#"
        local ok, err = yaml.encode_to({ name = "bob", tags = { "a", "b" } }, writer)
        return ok == true and err == nil, written
        "#,
    );
    assert!(ok);
    assert_eq!(written, "name: bob\ntags:\n- a\n- b\n");
}

#[test]
fn encode_to_fails_typed_and_refuses_what_is_not_plain_data() {
    let (seen, written): (Vec<String>, String) = eval(
        r#"
        local ok, failed = yaml.encode_to({ a = 1 }, broken_writer)
        assert(ok == nil and failed.kind == "io" and failed.reason == "read-only")
        local _, nameless = yaml.encode_to({ a = 1 }, { write = function() return nil end })
        assert(nameless.kind == "io" and nameless.reason == "the writer failed")
        local raised, refused = pcall(yaml.encode_to, { data = buffer.create(2) }, writer)
        assert(not raised and not pcall(yaml.encode_to, { f = print }, writer))
        return { tostring(failed), tostring(refused) }, written
        "#,
    );
    assert_eq!(written, "", "nothing reaches the writer");
    assert!(seen[0].contains("yaml.encode_to") && seen[0].contains("io: read-only"), "{seen:#?}");
    assert!(
        seen[1].contains("yaml.encode_to: argument #1 'value'") && seen[1].contains("byte array"),
        "{seen:#?}"
    );
}

#[test]
fn a_reader_is_a_reader_and_a_writer_a_writer() {
    let seen: Vec<String> = eval(
        r#"
        local ok1, not_reader = pcall(yaml.decode, writer)
        local ok2, not_writer = pcall(yaml.encode_to, { x = 1 }, reader_of("a: 1"))
        assert(not ok1 and not ok2 and not pcall(yaml.decode, "a: 1") and not pcall(yaml.encode_to, 1))
        return { tostring(not_reader), tostring(not_writer) }
        "#,
    );
    assert!(seen[0].contains("yaml.decode: argument #1 'reader': expected a Reader"), "{seen:#?}");
    assert!(seen[1].contains("yaml.encode_to: argument #2 'writer': expected a Writer"), "{seen:#?}");
}

/// An `@neoc/io` object is userdata with methods.
struct Source;

impl LuaUserData for Source {
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("read_all", |_, _, ()| Ok("name: alice\n"));
        methods.add_method("write", |_, _, _text: String| -> LuaResult<()> {
            Err(LuaError::runtime("the sink exploded"))
        });
    }
}

#[test]
fn a_userdata_reader_and_a_reader_that_raises_are_handled() {
    // an io object is userdata with methods; a method that raises is the call's own failure
    let lua = neoc_vm_core::make_engine().expect("engine");
    let module: LuaTable = lua.load(r#"return require("@neoc/yaml")"#).eval().unwrap();
    let decode: LuaFunction = module.get("decode").unwrap();
    let encode_to: LuaFunction = module.get("encode_to").unwrap();

    let source = lua.create_userdata(Source).unwrap();
    let doc: LuaTable = decode.call(source.clone()).unwrap();
    assert_eq!(doc.get::<String>("name").unwrap(), "alice");
    let raised = encode_to.call::<LuaValue>((lua.create_table().unwrap(), source)).unwrap_err();
    assert!(raised.to_string().contains("the sink exploded"), "{raised}");
}

#[test]
fn mappings_are_written_with_their_keys_sorted_and_lists_in_order() {
    let text: String = eval(
        r"return assert(yaml.encode({ b = { { z = 1, a = 2 } }, a = 0, c = { inner = { x = 1, w = 2 } } }))",
    );
    assert_eq!(text, "a: 0\nb:\n- a: 2\n  z: 1\nc:\n  inner:\n    w: 2\n    x: 1\n");
}

/// `serde_json`'s `raw_value` feature (on in the build, and in these tests) makes `serde_json::Value` take one key as
/// the start of a raw value. A mapping with that key is an ordinary mapping here, read and written as any other.
#[test]
fn the_key_serde_json_reserves_is_an_ordinary_key() {
    let reserved = "$serde_json::private::RawValue";
    // the hazard is real in this build: `Value` does not read that mapping as it is
    let as_value =
        serde_json::from_str::<serde_json::Value>(&format!(r#"{{"{reserved}": "1", "other": 2}}"#));
    assert!(as_value.is_err() || as_value.is_ok_and(|value| value.get("other").is_none()));
    let ok: bool = eval(&format!(
        r#"
        local key = "{reserved}"
        local text = `"{{key}}": "1"` .. "\nother: 2\n"
        local doc = assert(yaml.decode_string(text)) :: any
        assert(doc[key] == "1" and doc.other == 2)
        local written = assert(yaml.encode({{ [key] = "1", other = 2 }}))
        local again = assert(yaml.decode_string(written)) :: any
        assert(again[key] == "1" and again.other == 2)
        local from_reader = assert(yaml.decode(reader_of(written))) :: any
        assert(from_reader[key] == "1" and from_reader.other == 2)
        return true
        "#
    ));
    assert!(ok);
}

/// A description a YAML parser would misread (a mapping, a comment, a tag, a number, a boolean, `null`) is quoted on
/// the way out and the same string on the way back.
#[test]
fn text_with_yaml_syntax_round_trips_byte_for_byte() {
    let ok: bool = eval(
        r##"
        local texts = {
            "key: value", "ends: ", "has # not a comment", "# starts as one", "- looks like a list", "-", "? ?",
            "@at", "`tick", "!tag", "&anchor", "*alias", "[flow]", "{flow}", "a, b", "%directive", "|", ">",
            "'single'", '"double"', "it's \"mixed\"", "line one\nline two", "trailing newline\n", "\n", "  padded  ", "\ttab",
            "null", "Null", "~", "yes", "No", "on", "OFF", "true", "1", "1.5", "1e3", "0x10", "0o7", ".inf", ".nan",
            "2001-12-14", "12:30:45", "", " ", "---", "...", "a: b: c", "émoji ✓ 日本語", "back\slash", "\u{7f}",
        }
        for _, text in texts do
            local written = assert(yaml.encode({ description = text }))
            local read = assert(yaml.decode_string(written))
            assert(read.description == text, string.format("%q came back %q from %q", text, tostring(read.description), written))
            local lone = assert(yaml.decode_string((assert(yaml.encode(text)))))
            assert(lone == text, string.format("%q alone came back %q", text, tostring(lone)))
        end
        return true
        "##,
    );
    assert!(ok);
}

/// The limits in lib.rs, as a script sees them: a document at a limit reads, one past it is refused before it is built.
const LIMITS: &str = r#"
    local MAX_INPUT_BYTES = 8 * 1024 * 1024
    local MAX_NODES = 200000
    local function flow(count) -- a sequence of `count` scalars: one node for the sequence and one for each
        return "[" .. string.rep("1,", count - 1) .. "1]"
    end
"#;

#[test]
fn input_at_the_byte_limit_reads_and_one_byte_more_is_refused() {
    let seen: Vec<String> = eval(&format!(
        r#"{LIMITS}
        local at = "k: " .. string.rep("a", MAX_INPUT_BYTES - 4) .. "\n"
        assert(#at == MAX_INPUT_BYTES)
        local doc, err = yaml.decode_string(at)
        assert(err == nil and #doc.k == MAX_INPUT_BYTES - 4)
        local _, past = yaml.decode_string(at .. " ")
        assert(past ~= nil and past.kind == "invalid" and past.op == "@neoc/yaml.decode_string")
        -- a reader's text is held to the same limit, with the error a reader gives
        local _, from_reader = yaml.decode(reader_of(at .. " "))
        assert(from_reader ~= nil and from_reader.kind == "invalid")
        local ok, from_reader_at = yaml.decode(reader_of(at))
        assert(from_reader_at == nil and #ok.k == MAX_INPUT_BYTES - 4)
        return {{ past.reason, from_reader.reason }}
        "#
    ));
    assert!(
        seen.iter().all(|reason| reason.contains("8388609 bytes, more than the limit of 8388608")),
        "{seen:#?}"
    );
}

#[test]
fn a_document_at_the_node_limit_reads_and_one_node_more_is_refused() {
    let seen: String = eval(&format!(
        r#"{LIMITS}
        local doc, err = yaml.decode_string(flow(MAX_NODES - 1))
        assert(err == nil and #doc == MAX_NODES - 1, tostring(err))
        local none, past = yaml.decode_string(flow(MAX_NODES))
        assert(none == nil and past ~= nil and past.kind == "syntax")
        local _, from_reader = yaml.decode(reader_of(flow(MAX_NODES)))
        assert(from_reader ~= nil and from_reader.kind == "syntax")
        return past.reason
        "#
    ));
    assert!(seen.contains("budget breached"), "{seen}");
}

/// Aliases are counted by what they expand to, in nodes and in bytes, not by the bytes of the text that spells them.
#[test]
fn aliases_count_for_what_they_expand_to() {
    let seen: Vec<String> = eval(
        r#"
        local big = string.rep("x", 1024 * 1024)
        local lines = { `a: &a "{big}"` }
        for i = 1, 9 do table.insert(lines, `b{i}: *a`) end
        local text = table.concat(lines, "\n")
        assert(#text < 1100 * 1024, "the text is small beside what it stands for")
        local doc, err = yaml.decode_string(text)
        assert(doc == nil and err ~= nil and err.kind == "syntax")
        -- seven copies are 7 MiB of text: inside the 8 MiB budget
        local fewer = yaml.decode_string(table.concat(lines, "\n", 1, 7)) :: { b6: string }
        assert(#fewer.b6 == 1024 * 1024)
        return { err.reason }
        "#,
    );
    assert!(seen[0].contains("budget breached"), "{seen:#?}");
}

#[test]
fn a_value_at_the_node_limit_is_written_and_one_node_more_is_refused() {
    let seen: String = eval(&format!(
        r#"{LIMITS}
        local function list(count)
            local items = table.create(count, 1)
            return items
        end
        local text, err = yaml.encode(list(MAX_NODES - 1))
        assert(err == nil and text ~= nil and #text > 0, tostring(err))
        local none, past = yaml.encode(list(MAX_NODES))
        assert(none == nil and past ~= nil and past.kind == "unsupported" and past.op == "@neoc/yaml.encode")
        -- nothing reaches a writer when the value is too large
        local _, refused = yaml.encode_to(list(MAX_NODES), writer)
        assert(refused ~= nil and refused.kind == "unsupported" and written == "")
        return past.reason
        "#
    ));
    assert!(seen.contains("more than 200000 nodes"), "{seen}");
}

#[test]
fn what_the_parser_does_not_read_is_refused_or_ordinary() {
    let seen: Vec<String> = eval(
        r#"
        local out = {}
        -- a tag is not plain data (the standard `!!str` is not a custom tag)
        for _, text in { "!Custom x", "a: !Custom {b: 1}", "a: 1\na: 2" } do
            local doc, err = yaml.decode_string(text)
            assert(doc == nil and err ~= nil and err.kind == "syntax", text)
        end
        -- `.inf` and `.nan` are `null`, and a merge key is an ordinary key
        local doc = assert(yaml.decode_string("a: .inf\nb: .nan\nm: {<<: {x: 1}}\n")) :: { a: any, b: any, m: { ["<<"]: { x: number } } }
        assert(doc.a == nil and doc.b == nil and doc.m["<<"].x == 1)
        -- an include is a tag like any other, refused: nothing names another file
        local _, include = yaml.decode_string("a: !include other.yaml\n")
        assert(include ~= nil and include.kind == "syntax")
        return out
        "#,
    );
    assert!(seen.is_empty());
}
