//! The bridge against `serde_json`, and against a small deserializer that reports every kind of value serde has.

use ::serde::de::value::{Error as ValueError, SeqDeserializer};
use ::serde::de::{self, Deserializer, IntoDeserializer, Visitor};
use mlua::{Lua, LuaSerdeExt, Value};

use super::*;
use crate::testing::lua;

/// The JSON for the value of a Luau expression, or why it cannot be written.
fn json(lua: &Lua, luau: &str, options: &Options) -> Result<String, String> {
    let value: Value = lua.load(format!("return {luau}")).eval().unwrap();
    to_json(lua, value, options)
}

fn to_json(lua: &Lua, value: Value, options: &Options) -> Result<String, String> {
    encode(lua, value, options, |slot| serde_json::to_string(slot).map_err(|e| e.to_string())).unwrap()
}

/// Reads JSON text onto the stack, then the trailing check `serde_json` wants.
fn from_json(lua: &Lua, text: &str, options: &Options) -> Result<Value, String> {
    decode(lua, options, |push| {
        let mut de = serde_json::Deserializer::from_str(text);
        push.value(&mut de)?;
        de.end().map_err(|e| e.to_string())
    })
    .unwrap()
}

fn json_ok(lua: &Lua, luau: &str) -> String {
    json(lua, luau, &Options::JSON).unwrap_or_else(|e| panic!("{luau}: {e}"))
}

fn json_err(lua: &Lua, luau: &str, options: &Options) -> String {
    json(lua, luau, options).expect_err(luau)
}

fn nested(levels: usize) -> String {
    format!("{}{}", "[".repeat(levels), "]".repeat(levels))
}

#[test]
fn encodes_every_kind_of_value() {
    let lua = lua();
    for (luau, want) in [
        ("nil", "null"),
        ("true", "true"),
        ("42", "42"),
        ("-3.0", "-3"),
        ("1.5", "1.5"),
        ("2^53", "9007199254740992"),
        ("2^60", "1.152921504606847e+18"),
        ("'a\"b'", r#""a\"b""#),
        ("{ 1, 'two', { 3 } }", r#"[1,"two",[3]]"#),
        ("{ a = { b = false } }", r#"{"a":{"b":false}}"#),
        ("{ [1.5] = 'x' }", r#"{"1.5":"x"}"#),
        ("{ [-2] = 'x' }", r#"{"-2":"x"}"#),
        ("{ [0] = 'x' }", r#"{"0":"x"}"#),
        ("{}", "{}"),
        ("setmetatable({}, {})", "{}"),
    ] {
        assert_eq!(json_ok(&lua, luau), want, "{luau}");
    }
    let mixed = json_ok(&lua, "{ [1] = 'a', note = 'b' }");
    assert!(mixed.contains(r#""1":"a""#) && mixed.contains(r#""note":"b""#), "{mixed}");
    assert_eq!(to_json(&lua, Value::NULL, &Options::JSON).unwrap(), "null");
}

#[test]
fn an_array_marked_by_neoc_stays_an_array_even_empty() {
    let lua = lua();
    let doc = from_json(&lua, r#"{"ports":[],"none":{}}"#, &Options::JSON).unwrap();
    let text = to_json(&lua, doc, &Options::JSON).unwrap();
    assert!(text.contains(r#""ports":[]"#) && text.contains(r#""none":{}"#), "{text}");
    // mlua's own arrays carry the same marker in a state set up as neoc's: it publishes mlua's array metatable
    let listed = lua.to_value(&Vec::<u8>::new()).unwrap();
    assert_eq!(to_json(&lua, listed, &Options::JSON).unwrap(), "[]");
}

#[test]
fn without_a_published_marker_an_empty_table_follows_the_option() {
    let lua = Lua::new();
    assert_eq!(json(&lua, "setmetatable({}, {})", &Options::JSON).unwrap(), "{}");
    let arrays = Options { empty_table: EmptyTable::Array, ..Options::JSON };
    assert_eq!(json(&lua, "{}", &arrays).unwrap(), "[]");
    assert_eq!(json(&lua, "{ a = {} }", &arrays).unwrap(), r#"{"a":[]}"#);
}

#[test]
fn refuses_what_the_format_cannot_hold_and_says_why() {
    let lua = lua();
    for (luau, reason) in [
        ("function() end", "cannot encode a function"),
        ("0 / 0", "NaN"),
        ("math.huge", "infinity"),
        ("{ [1] = 'a', [3] = 'c' }", "sparse array"),
        ("{ [true] = 'yes' }", "not a string or number"),
        ("'\\255'", "not UTF-8"),
        ("{ ['\\255'] = 1 }", "not UTF-8"),
        ("coroutine.create(function() end)", "thread"),
        ("buffer.create(1)", "buffer"),
        ("vector.create(1, 2, 3)", "vector"),
        ("{ { print } }", "function"),
        ("{ a = { print } }", "function"),
        ("(function() local t = {} t.self = t return t end)()", "nests deeper than 127 levels"),
    ] {
        let err = json_err(&lua, luau, &Options::JSON);
        assert!(err.contains(reason), "{luau}: {err}");
    }
    let userdata =
        to_json(&lua, Value::LightUserData(mlua::LightUserData(std::ptr::dangling_mut())), &Options::JSON);
    assert!(userdata.unwrap_err().contains("userdata"));
    let userdata = to_json(&lua, Value::UserData(lua.create_any_userdata(0u8).unwrap()), &Options::JSON);
    assert!(userdata.unwrap_err().contains("userdata"));
}

#[test]
fn each_option_changes_one_rule() {
    let lua = lua();
    let refuse_keys = Options { number_keys: NumberKeys::Refuse, ..Options::JSON };
    assert!(json_err(&lua, "{ [1.5] = 'x' }", &refuse_keys).contains("not a string"));
    assert_eq!(json(&lua, "{ a = 1 }", &refuse_keys).unwrap(), r#"{"a":1}"#);

    // serde_json writes a non-finite number as null: what matters is that the format, not the bridge, decides
    let allow = Options { non_finite: NonFinite::Allow, ..Options::JSON };
    assert_eq!(json(&lua, "{ math.huge, 0 / 0 }", &allow).unwrap(), "[null,null]");

    let no_null = Options { null: Null::Refuse, ..Options::JSON };
    assert!(json_err(&lua, "nil", &no_null).contains("cannot encode null"));
    assert!(to_json(&lua, Value::NULL, &no_null).unwrap_err().contains("cannot encode null"));
    assert!(from_json(&lua, "[1,null]", &no_null).unwrap_err().contains("cannot decode null"));

    let shallow = Options { max_depth: 2, ..Options::JSON };
    assert_eq!(json(&lua, "{ { 1 } }", &shallow).unwrap(), "[[1]]");
    assert!(json_err(&lua, "{ { { 1 } } }", &shallow).contains("deeper than 2 levels"));
    assert!(from_json(&lua, "[[1]]", &shallow).is_ok());
    assert!(from_json(&lua, "[[[1]]]", &shallow).unwrap_err().contains("deeper than 2 levels"));
    assert!(from_json(&lua, r#"{"a":{"b":{}}}"#, &shallow).unwrap_err().contains("deeper than 2 levels"));
    assert_eq!(Options::default(), Options::JSON);
}

#[test]
fn max_depth_is_what_serde_json_reads_back() {
    let lua = lua();
    let deepest = format!("return {}1{}", "{".repeat(crate::MAX_DEPTH), "}".repeat(crate::MAX_DEPTH));
    let value: Value = lua.load(&deepest).eval().unwrap();
    let text = to_json(&lua, value, &Options::JSON).unwrap();
    serde_json::from_str::<serde_json::Value>(&text).expect("serde_json reads MAX_DEPTH levels back");
    assert!(serde_json::from_str::<serde_json::Value>(&nested(crate::MAX_DEPTH + 1)).is_err());
    assert!(from_json(&lua, &nested(crate::MAX_DEPTH), &Options::JSON).is_ok());
    let deeper = format!("return {}1{}", "{".repeat(crate::MAX_DEPTH + 1), "}".repeat(crate::MAX_DEPTH + 1));
    let value: Value = lua.load(&deeper).eval().unwrap();
    assert!(to_json(&lua, value, &Options::JSON).unwrap_err().contains("nests deeper"));
}

#[test]
fn decodes_every_kind_of_json_value() {
    let lua = lua();
    let doc = from_json(
        &lua,
        r#"{"s":"x","t":true,"n":-3,"u":18446744073709551615,"f":2.5,"z":null,"a":[1,[]],"o":{}}"#,
        &Options::JSON,
    )
    .unwrap();
    let doc = doc.as_table().unwrap().clone();
    lua.globals().set("doc", &doc).unwrap();
    lua.load(
        r#"
        assert(doc.s == "x" and doc.t == true and doc.n == -3 and doc.u == 2^64 and doc.f == 2.5)
        assert(type(doc.z) == "userdata" and doc.z ~= nil)
        assert(#doc.a == 2 and next(doc.o) == nil)
        "#,
    )
    .exec()
    .unwrap();
    // mlua's array metatable hides itself from getmetatable (`__metatable = false`): compare from Rust
    let marker: mlua::Table = lua.named_registry_value(crate::ARRAY_METATABLE).unwrap();
    let array: mlua::Table = doc.get("a").unwrap();
    assert_eq!(array.metatable(), Some(marker.clone()));
    assert_eq!(array.get::<mlua::Table>(2).unwrap().metatable(), Some(marker));
    assert_eq!(doc.get::<mlua::Table>("o").unwrap().metatable(), None);
    assert_eq!(
        from_json(&lua, r#""top""#, &Options::JSON).unwrap(),
        Value::String(lua.create_string("top").unwrap())
    );
}

#[test]
fn text_that_cannot_be_read_leaves_nothing_and_says_why() {
    let lua = lua();
    for text in ["{bad}", r#"{"a":1} trailing"#, "", r#"[1,{"a":}]"#] {
        assert!(from_json(&lua, text, &Options::JSON).is_err(), "{text:?}");
    }
    let nothing = decode(&lua, &Options::JSON, |_| Ok(())).unwrap();
    assert!(nothing.unwrap_err().contains("exactly one value"));
}

/// Every kind of value serde can report, for the visitor methods `serde_json` never calls.
#[derive(Clone)]
enum V {
    Bool(bool),
    I64(i64),
    U64(u64),
    F64(f64),
    I128(i128),
    Str(&'static str),
    Bytes(&'static [u8]),
    Unit,
    None,
    Some(Box<V>),
    Newtype(Box<V>),
    Seq(Vec<V>),
    Map(Vec<(V, V)>),
}

impl<'de> Deserializer<'de> for V {
    type Error = ValueError;

    fn deserialize_any<W: Visitor<'de>>(self, visitor: W) -> Result<W::Value, ValueError> {
        match self {
            V::Bool(v) => visitor.visit_bool(v),
            V::I64(v) => visitor.visit_i64(v),
            V::U64(v) => visitor.visit_u64(v),
            V::F64(v) => visitor.visit_f64(v),
            V::I128(v) => visitor.visit_i128(v),
            V::Str(v) => visitor.visit_str(v),
            V::Bytes(v) => visitor.visit_bytes(v),
            V::Unit => visitor.visit_unit(),
            V::None => visitor.visit_none(),
            V::Some(v) => visitor.visit_some(*v),
            V::Newtype(v) => visitor.visit_newtype_struct(*v),
            V::Seq(items) => visitor.visit_seq(SeqDeserializer::new(items.into_iter())),
            V::Map(entries) => visitor.visit_map(de::value::MapDeserializer::new(entries.into_iter())),
        }
    }

    ::serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit unit_struct
        newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}

impl IntoDeserializer<'_, ValueError> for V {
    type Deserializer = V;

    fn into_deserializer(self) -> V {
        self
    }
}

fn read(lua: &Lua, value: V) -> Result<Value, String> {
    decode(lua, &Options::JSON, |push| push.value(value)).unwrap()
}

#[test]
fn every_value_serde_reports_is_pushed() {
    let lua = lua();
    let value = V::Seq(vec![
        V::Bool(false),
        V::I64(-1),
        V::U64(2),
        V::F64(0.5),
        V::Str("s"),
        V::Bytes(b"\xff"),
        V::Unit,
        V::None,
        V::Some(Box::new(V::I64(3))),
        V::Newtype(Box::new(V::Str("n"))),
    ]);
    lua.globals().set("seq", read(&lua, value).unwrap()).unwrap();
    lua.load(
        r#"
        assert(seq[1] == false and seq[2] == -1 and seq[3] == 2 and seq[4] == 0.5 and seq[5] == "s")
        assert(seq[6] == "\255" and type(seq[7]) == "userdata" and seq[7] == seq[8] and seq[9] == 3 and seq[10] == "n")
        "#,
    )
    .exec()
    .unwrap();
}

#[test]
fn keys_are_strings_numbers_or_booleans() {
    let lua = lua();
    let map = V::Map(vec![
        (V::Bool(true), V::I64(1)),
        (V::I64(-2), V::I64(2)),
        (V::U64(3), V::I64(3)),
        (V::F64(4.5), V::I64(4)),
        (V::Str("five"), V::I64(5)),
        (V::Bytes(b"six"), V::I64(6)),
        (V::Newtype(Box::new(V::Str("seven"))), V::I64(7)),
    ]);
    lua.globals().set("map", read(&lua, map).unwrap()).unwrap();
    lua.load(
        r"
        assert(map[true] == 1 and map[-2] == 2 and map[3] == 3 and map[4.5] == 4)
        assert(map.five == 5 and map.six == 6 and map.seven == 7)
        ",
    )
    .exec()
    .unwrap();
    let nan = read(&lua, V::Map(vec![(V::F64(f64::NAN), V::Unit)])).unwrap_err();
    assert!(nan.contains("NaN as a key"), "{nan}");
    let unit = read(&lua, V::Map(vec![(V::Unit, V::Unit)])).unwrap_err();
    assert!(unit.contains("a string, number or boolean key"), "{unit}");
}

#[test]
fn a_value_lua_cannot_hold_is_refused_by_name() {
    let lua = lua();
    let wide = read(&lua, V::Seq(vec![V::I64(1), V::I128(1)])).unwrap_err();
    assert!(wide.contains("a value Lua can hold"), "{wide}");
}
