//! YAML documents as plain data: `@neoc/yaml`.
//!
//! | Function                   | What it does                                          |
//! |----------------------------|-------------------------------------------------------|
//! | `decode_string(text)`      | serde-saphyr's `from_slice`, budgeted, of the text   |
//! | `decode(reader)`           | the same, on all of what a reader gives               |
//! | `encode(value)`            | serde-saphyr's `to_string`, of a bounded value        |
//! | `encode_to(value, writer)` | the same, written to a writer                         |
//!
//! These are the four functions of the former `vnd:serde_yaml` module, on the same plain data with the same results and
//! errors: a script that read and wrote YAML through it changes only the name it requires. The module touches no file,
//! network or process: a reader and a writer are `@neoc/io`'s (any value with a `read_all` or a `write` method).
//!
//! A document is read as plain data: mappings are tables with string keys (a number or boolean key is its text), an
//! alias is a copy of what its anchor holds, a timestamp is its text, `.nan` and `.inf` are `null`. A tagged value
//! (`!Tag x`), a key that is a sequence or a mapping, and a text with several documents are refused. Mappings are
//! written with their keys sorted.
//!
//! The API's rules:
//! - A YAML `null` reads as `nil`: a null value in a mapping is a missing key.
//! - A failure is a typed error: `DecodeError` (`syntax` with the line and column, `invalid`) and `EncodeError`
//!   (`unsupported`).
//! - A value that is not plain data (a function, a buffer or userdata anywhere inside) is refused as an argument; plain
//!   data that cannot be written (a table that contains itself, too deep, too large) is `unsupported`.
//! - `decode` and `encode_to` refuse a value that is not a reader, or a writer, as an argument. Their failures are
//!   `ReadError` and `WriteError`, which add `io` to the kinds above.
//!
//! The parser is `serde-saphyr` (safe Rust, maintained; `serde_yaml` and its `unsafe-libyaml` are unmaintained,
//! RUSTSEC-2024-0449), with its file `include` features off and its tags, merge keys, duplicate keys and non-finite
//! numbers set to what `serde_yaml` did, so a document that read before reads the same.
//!
//! Limits (the constants below), all checked before the document is built, none by the size of what is returned:
//! - the text is at most 8 MiB, checked before the parser sees a byte (and the parser's reader cap is the same);
//! - a document holds at most 200,000 nodes and 8 MiB of scalar text, **aliases counted by what they expand to**, so a
//!   few bytes cannot stand for a large table; the parser stops at the limit, with a `syntax` error naming the budget;
//! - collections nest at most 128 levels (more is a `syntax` error, not a stack overflow);
//! - `encode` and `encode_to` read the script's value in one walk of the Lua value and count each node and scalar byte
//!   **before copying it**, against the same limits, the same depth, and being a tree (`unsupported`: too large, too
//!   deep, or containing itself). What is counted is the shape that is written: a list is its items `1..=len`, `nil`
//!   slots included, a vector is a list of its components, a mapping its keys and values.
//!
//! Plain data is this module's own `Plain` type, not `serde_json::Value`, which reads one reserved key as a raw value
//! when any crate in the build turns on `serde_json`'s `raw_value` feature (the `neoc` binary's build does).

// What mlua-ir's macros imply, for the module below: a script's value is read before the call, so a function
// takes it owned (`needless_pass_by_value`); a module is named after what it exposes (`module_inception`); and the
// macro creates async functions itself, which the `host` runs as lifecycle leaves (`disallowed_methods`).
#![allow(
    clippy::needless_pass_by_value,
    clippy::module_inception,
    clippy::disallowed_methods,
    clippy::must_use_candidate,
    clippy::return_self_not_must_use
)]

#[mlua_ir::module("@neoc/yaml")]
pub mod yaml {
    use mlua::{Lua, Table, Value};
    use mlua_ir::{Bytes, Live, LuaError};
    use serde::Serialize;

    use super::{MAX_INPUT_BYTES, Plain, Reading, Refusal, parse_options, stream_method, wide};
    mlua_ir::unknown_reason!(
        /// Why a decoded document has no declared shape.
        YamlText = "whatever the YAML text holds: its shape is the text's, not this API's"
    );
    mlua_ir::unknown_reason!(
        /// Why a value to encode has no declared shape.
        PlainData = "any plain data a script built (tables, strings, numbers, booleans, nil): a YAML document holds whatever it is given"
    );
    mlua_ir::unknown_reason!(
        /// Why a stream has no declared shape.
        Stream = "a `@neoc/io` Reader or Writer: userdata owned by neoc, taken as it is"
    );

    /// Why a text is not a YAML document this module reads.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum DecodeError {
        /// The text breaks YAML's grammar at a place, or holds there what plain data cannot (a tagged value, a key
        /// that is a sequence or a mapping, an alias with no anchor, nesting past the parser's limit).
        #[error("line {line}, column {column}: {reason}")]
        Syntax {
            /// The line the parser stopped on, counting from 1.
            line: u32,
            /// The column, counting from 1.
            column: u32,
            /// What is wrong.
            reason: String,
        },
        /// The text as a whole is refused: it holds more than one document, say.
        #[error("{reason}")]
        Invalid {
            /// What is wrong.
            reason: String,
        },
    }

    /// Why a value cannot be written as YAML.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum EncodeError {
        /// The value holds something YAML has no form for.
        #[error("{reason}")]
        Unsupported {
            /// What the encoder said.
            reason: String,
        },
    }

    fn decode_error(error: &serde_saphyr::Error) -> DecodeError {
        let text = error
            .render_with_options(serde_saphyr::render_options! { snippets: serde_saphyr::SnippetMode::Off });
        // the parser ends its text with the place (and, for an alias, where it was defined); the place is in the fields
        let reason = text.split_once(" at line ").map_or(text.as_str(), |(reason, _)| reason).to_owned();
        if matches!(error.without_snippet(), serde_saphyr::Error::MultipleDocuments { .. }) {
            return DecodeError::Invalid { reason: "the text holds more than one YAML document".to_owned() };
        }
        match error.location() {
            Some(location) => {
                DecodeError::Syntax { line: wide(location.line()), column: wide(location.column()), reason }
            }
            None => DecodeError::Invalid { reason },
        }
    }

    /// Why a reader does not give a YAML document this module reads.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum ReadError {
        /// The reader failed.
        #[error("{reason}")]
        Io {
            /// What the reader said.
            reason: String,
        },
        /// The text breaks YAML's grammar at a place, or holds there what plain data cannot (a tagged value, a key
        /// that is a sequence or a mapping, an alias with no anchor, nesting past the parser's limit).
        #[error("line {line}, column {column}: {reason}")]
        Syntax {
            /// The line the parser stopped on, counting from 1.
            line: u32,
            /// The column, counting from 1.
            column: u32,
            /// What is wrong.
            reason: String,
        },
        /// The text as a whole is refused: it holds more than one document, say.
        #[error("{reason}")]
        Invalid {
            /// What is wrong.
            reason: String,
        },
    }

    impl From<DecodeError> for ReadError {
        fn from(error: DecodeError) -> Self {
            match error {
                DecodeError::Syntax { line, column, reason } => ReadError::Syntax { line, column, reason },
                DecodeError::Invalid { reason } => ReadError::Invalid { reason },
            }
        }
    }

    /// Why a value was not written to a writer as YAML.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum WriteError {
        /// The writer failed.
        #[error("{reason}")]
        Io {
            /// What the writer said.
            reason: String,
        },
        /// The value holds something YAML has no form for.
        #[error("{reason}")]
        Unsupported {
            /// What the encoder said.
            reason: String,
        },
    }

    impl From<EncodeError> for WriteError {
        fn from(error: EncodeError) -> Self {
            match error {
                EncodeError::Unsupported { reason } => WriteError::Unsupported { reason },
            }
        }
    }

    fn parse(text: &[u8]) -> Result<Plain, DecodeError> {
        if text.len() > MAX_INPUT_BYTES {
            return Err(DecodeError::Invalid {
                reason: format!(
                    "the document is {} bytes, more than the limit of {MAX_INPUT_BYTES}",
                    text.len()
                ),
            });
        }
        serde_saphyr::from_slice_with_options::<Plain>(text, parse_options()).map_err(|e| decode_error(&e))
    }

    /// A parsed document as the script's value.
    fn document(lua: &Lua, plain: &Plain) -> mlua::Result<Live<YamlText>> {
        mlua_ir::to_serde(plain, lua).map(Live::new)
    }

    /// A script's value as plain data: counted against the limits while it is read, before anything it holds is copied
    /// (see [`Reading`]). What is past a limit, too deep or cyclic is `unsupported`; what is not plain data is refused as
    /// the argument it is.
    fn plain_data(lua: &Lua, op: &str, value: &Value) -> mlua::Result<Result<Plain, EncodeError>> {
        match Reading::new(lua).read(value, 0) {
            Ok(plain) => Ok(Ok(plain)),
            Err(Refusal::Unsupported(reason)) => Ok(Err(EncodeError::Unsupported { reason })),
            Err(Refusal::Argument(reason)) => {
                Err(mlua::Error::runtime(format!("yaml.{op}: argument #1 'value': {reason}")))
            }
        }
    }

    fn write(value: &Plain) -> Result<String, EncodeError> {
        serde_saphyr::to_string(value).map_err(|error| EncodeError::Unsupported { reason: error.to_string() })
    }

    /// Read `reader` to its end and parse what it gave as a YAML document, as `decode_string` does. A reader is any
    /// value with a `read_all` method, as `@neoc/io` readers have.
    ///
    /// ```luau
    /// local reader = { read_all = function() return "name: alice\n" end }
    /// local doc = assert(yaml.decode(reader)) :: { name: string }
    /// assert(doc.name == "alice")
    /// ```
    pub fn decode(lua: &Lua, reader: Live<Stream>) -> mlua::Result<Result<Live<YamlText>, ReadError>> {
        let Some(read_all) = stream_method(&reader.value, "read_all") else {
            return Err(mlua::Error::runtime(format!(
                "yaml.decode: argument #1 'reader': expected a Reader, got {}",
                reader.value.type_name()
            )));
        };
        let (bytes, failure): (Option<mlua::LuaString>, Option<Table>) =
            read_all.call(reader.value.clone())?;
        let Some(bytes) = bytes else {
            let reason = failure.as_ref().map_or_else(|| "the reader failed".to_owned(), failure_reason);
            return Ok(Err(ReadError::Io { reason }));
        };
        match parse(&bytes.as_bytes()) {
            Ok(plain) => Ok(Ok(document(lua, &plain)?)),
            Err(error) => Ok(Err(error.into())),
        }
    }

    /// Parse a YAML document as plain data: whatever the text holds. An empty text and `null` are `nil` (with no
    /// error).
    ///
    /// ```luau
    /// local doc = assert(yaml.decode_string("name: alice\ntags: [a, b]\n"))
    /// local config = doc :: { name: string, tags: { string } } -- this script's own knowledge of its file
    /// assert(config.name == "alice" and config.tags[2] == "b")
    /// local _, err = yaml.decode_string("key: [unclosed")
    /// assert(err ~= nil and err.kind == "syntax" and err.line == 2)
    /// ```
    pub fn decode_string(lua: &Lua, text: Bytes) -> mlua::Result<Result<Live<YamlText>, DecodeError>> {
        match parse(&text.0) {
            Ok(plain) => Ok(Ok(document(lua, &plain)?)),
            Err(error) => Ok(Err(error)),
        }
    }

    /// Write plain data as a YAML document: a table without holes is a sequence, any other table a mapping, `nil`
    /// is `null`. A number that is not finite is written `null`.
    ///
    /// ```luau
    /// assert(yaml.encode({ name = "bob", tags = { "a", "b" } }) == "name: bob\ntags:\n- a\n- b\n")
    /// ```
    pub fn encode(lua: &Lua, value: Live<PlainData>) -> mlua::Result<Result<String, EncodeError>> {
        Ok(plain_data(lua, "encode", &value.value)?.and_then(|plain| write(&plain)))
    }

    /// Write plain data to `writer` as a YAML document, as `encode` writes it. Nothing is written when the value
    /// cannot be encoded. A writer is any value with a `write` method, as `@neoc/io` writers have.
    ///
    /// ```luau
    /// local written = ""
    /// local writer = { write = function(_, text) written ..= text end }
    /// assert(yaml.encode_to({ name = "bob" }, writer))
    /// assert(written == "name: bob\n")
    /// ```
    pub fn encode_to(
        lua: &Lua,
        value: Live<PlainData>,
        writer: Live<Stream>,
    ) -> mlua::Result<Result<(), WriteError>> {
        let value = match plain_data(lua, "encode_to", &value.value)? {
            Ok(value) => value,
            Err(error) => return Ok(Err(error.into())),
        };
        let Some(write_bytes) = stream_method(&writer.value, "write") else {
            return Err(mlua::Error::runtime(format!(
                "yaml.encode_to: argument #2 'writer': expected a Writer, got {}",
                writer.value.type_name()
            )));
        };
        let text = match write(&value) {
            Ok(text) => text,
            Err(error) => return Ok(Err(error.into())),
        };
        let results: mlua::MultiValue = write_bytes.call((writer.value.clone(), text))?;
        // a failed write is `nil, err`; a successful one returns nothing or `true`
        let mut results = results.into_iter();
        let failed = matches!(results.next(), Some(Value::Nil));
        match (failed, results.next()) {
            (true, Some(Value::Table(error))) => Ok(Err(WriteError::Io { reason: failure_reason(&error) })),
            (true, _) => Ok(Err(WriteError::Io { reason: "the writer failed".to_owned() })),
            _ => Ok(Ok(())),
        }
    }

    fn failure_reason(error: &Table) -> String {
        error.get::<String>("reason").or_else(|_| error.get::<String>("message")).unwrap_or_default()
    }
}

fn wide(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The most bytes of text a document may hold, checked before the parser sees any of it.
const MAX_INPUT_BYTES: usize = 8 << 20;
/// The most nodes (scalars, sequences and mappings, each key and value counted) a document may hold, as parsed and as
/// written. An alias counts every node it stands for, so this bounds what a document expands to.
const MAX_NODES: usize = 200_000;
/// The most bytes of scalar text, keys included, a document may hold, as parsed (aliases expanded) and as written.
const MAX_SCALAR_BYTES: usize = 8 << 20;
/// How deeply collections may nest: the depth `serde_yaml` allowed, so what read before reads now.
const MAX_DEPTH: usize = 128;

/// The parser's options: the limits above enforced by the parser itself, before the document is built, an alias that is expanded stays inside the budget, and a merge key (`<<`) is an ordinary key, as it was
/// under `serde_yaml`. Nothing here reads a file or reaches a network: the crate's `include` features are off.
fn parse_options() -> serde_saphyr::Options {
    let mut budget = serde_saphyr::Budget::default();
    budget.max_reader_input_bytes = Some(MAX_INPUT_BYTES);
    budget.max_nodes = MAX_NODES;
    budget.max_total_scalar_bytes = MAX_SCALAR_BYTES;
    budget.max_depth = MAX_DEPTH;
    budget.flow_nesting_limit = MAX_DEPTH;
    let mut options = serde_saphyr::Options::default();
    options.budget = Some(budget);
    options.merge_keys = serde_saphyr::options::MergeKeyPolicy::AsOrdinary;
    options.duplicate_keys = serde_saphyr::options::DuplicateKeyPolicy::Error;
    // a tagged value is not plain data; `.nan` and `.inf` read as `null`, as they did
    options.reject_unsupported_tags = true;
    // `yes` and `on` are text, as they were: only `true` and `false` are booleans
    options.strict_booleans = true;
    options.non_finite_float_policy = serde_saphyr::options::NonFiniteFloatPolicy::PassThrough;
    options.with_snippet = false;
    options
}

/// `value`'s method `name`, when it is a table or userdata that has one: how a `Reader` or `Writer` is told from
/// whatever else a script passes.
fn stream_method(value: &mlua::Value, name: &str) -> Option<mlua::Function> {
    use mlua::ObjectLike;
    let found: mlua::Value = match value {
        mlua::Value::Table(table) => table.get(name).ok()?,
        mlua::Value::UserData(data) => data.get(name).ok()?,
        _ => return None,
    };
    match found {
        mlua::Value::Function(function) => Some(function),
        _ => None,
    }
}

/// Why a script's value is not written: it is not plain data (an argument that is refused, `Argument`), or it is
/// plain data that cannot be written (`Unsupported`: too large, too deep, or containing itself).
enum Refusal {
    Argument(String),
    Unsupported(String),
}

/// Plain data as this module holds it: what a YAML document reads as and what a script's table is written as. Its own
/// type, not `serde_json::Value`: with `serde_json`'s `raw_value` feature on (another crate in the build can turn it on
/// for all), `Value` treats one reserved key as the start of a raw value and reparses it, which changes an ordinary
/// mapping that has that key. A mapping keeps its keys sorted, which is how it is written.
enum Plain {
    Null,
    Bool(bool),
    Int(i64),
    Uint(u64),
    Float(f64),
    Text(String),
    List(Vec<Plain>),
    Map(std::collections::BTreeMap<String, Plain>),
}

impl serde::Serialize for Plain {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::{SerializeMap, SerializeSeq};
        match self {
            Plain::Null => serializer.serialize_unit(),
            Plain::Bool(value) => serializer.serialize_bool(*value),
            Plain::Int(value) => serializer.serialize_i64(*value),
            Plain::Uint(value) => serializer.serialize_u64(*value),
            Plain::Float(value) => serializer.serialize_f64(*value),
            Plain::Text(value) => serializer.serialize_str(value),
            Plain::List(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            Plain::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

/// Reads a document as [`Plain`]. The parser has already held the document to its node, scalar-byte and depth budgets
/// (see [`parse_options`]), and counts what an alias expands to, so this allocates only what those allow. `.nan` and
/// `.inf` read as `null`, as they always have.
impl<'de> serde::Deserialize<'de> for Plain {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Plain;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("any plain data")
            }

            fn visit_unit<E>(self) -> Result<Plain, E> {
                Ok(Plain::Null)
            }

            fn visit_none<E>(self) -> Result<Plain, E> {
                Ok(Plain::Null)
            }

            fn visit_some<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Plain, D::Error> {
                serde::Deserialize::deserialize(deserializer)
            }

            fn visit_bool<E>(self, value: bool) -> Result<Plain, E> {
                Ok(Plain::Bool(value))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Plain, E> {
                Ok(Plain::Int(value))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Plain, E> {
                Ok(Plain::Uint(value))
            }

            fn visit_f64<E>(self, value: f64) -> Result<Plain, E> {
                Ok(if value.is_finite() { Plain::Float(value) } else { Plain::Null })
            }

            fn visit_str<E>(self, value: &str) -> Result<Plain, E> {
                Ok(Plain::Text(value.to_owned()))
            }

            fn visit_string<E>(self, value: String) -> Result<Plain, E> {
                Ok(Plain::Text(value))
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Plain, A::Error> {
                // no capacity from `size_hint`: the document's own count is not to be believed
                let mut items = Vec::new();
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(Plain::List(items))
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Plain, A::Error> {
                let mut entries = std::collections::BTreeMap::new();
                while let Some((key, value)) = map.next_entry::<String, Plain>()? {
                    entries.insert(key, value);
                }
                Ok(Plain::Map(entries))
            }
        }

        deserializer.deserialize_any(Visitor)
    }
}

/// Reads a script's value as [`Plain`] in one walk of the Lua value, **counting each node and scalar byte before it is
/// copied**, so a value over a limit is refused with only what the limit allows allocated. The shape is the one mlua's
/// serde conversion gives it, which is what `encode` has always written:
///
/// - a table with mlua's array metatable, or with a positive raw length, is a list of its items `1..=len`, **a `nil`
///   slot included (it is a `null`, and a node)**; its other keys are not written;
/// - any other table is a mapping of its keys, which must be strings, and its values;
/// - a vector is a list of its components, each a node;
/// - a number that is not finite is `null`; a string that is not UTF-8, a buffer, a function, a thread, userdata and
///   a key that is not a string are not plain data.
///
/// A table reached from itself is refused; one reached twice by two routes is read, and counted, twice, as it is
/// written twice. A table nested past [`MAX_DEPTH`] levels is refused.
struct Reading {
    nodes: usize,
    bytes: usize,
    path: Vec<*const std::ffi::c_void>,
    arrays: mlua::Table,
}

impl Reading {
    fn new(lua: &mlua::Lua) -> Self {
        use mlua::LuaSerdeExt;
        Self { nodes: 0, bytes: 0, path: Vec::new(), arrays: lua.array_metatable() }
    }

    fn count(&mut self, nodes: usize, bytes: usize) -> Result<(), Refusal> {
        self.nodes += nodes;
        self.bytes = self.bytes.saturating_add(bytes);
        if self.nodes > MAX_NODES {
            return Err(Refusal::Unsupported(format!(
                "the value holds more than {MAX_NODES} nodes, the most a YAML document may hold"
            )));
        }
        if self.bytes > MAX_SCALAR_BYTES {
            return Err(Refusal::Unsupported(format!(
                "the value holds more than {MAX_SCALAR_BYTES} bytes of text, the most a YAML document may hold"
            )));
        }
        Ok(())
    }

    fn text(&mut self, text: &mlua::LuaString) -> Result<String, Refusal> {
        self.count(0, text.as_bytes().len())?;
        text.to_str().map(|text| text.to_owned()).map_err(|_| Self::bytes())
    }

    /// A collection at `depth` collections down is refused when that is [`MAX_DEPTH`] already.
    fn nesting(depth: usize) -> Result<(), Refusal> {
        if depth >= MAX_DEPTH {
            return Err(Refusal::Unsupported(format!(
                "the value nests more than {MAX_DEPTH} levels, the most a YAML document may hold"
            )));
        }
        Ok(())
    }

    fn bytes() -> Refusal {
        Refusal::Argument("invalid type: byte array, expected any valid JSON value".to_owned())
    }

    fn read(&mut self, value: &mlua::Value, depth: usize) -> Result<Plain, Refusal> {
        use mlua::Value;
        self.count(1, 0)?;
        Ok(match value {
            Value::Boolean(value) => Plain::Bool(*value),
            Value::Integer(value) => Plain::Int(*value),
            Value::Number(value) if value.is_finite() => Plain::Float(*value),
            // `nil`, `nan` and `inf` are `null`, as is the null light userdata
            Value::Nil | Value::Number(_) => Plain::Null,
            Value::LightUserData(data) if data.0.is_null() => Plain::Null,
            Value::String(text) => Plain::Text(self.text(text)?),
            Value::Vector(vector) => {
                // a vector is written as a list, one more collection level, as a table is
                Self::nesting(depth)?;
                self.count(3, 0)?;
                let component = |value: f32| {
                    let value = f64::from(value);
                    if value.is_finite() { Plain::Float(value) } else { Plain::Null }
                };
                Plain::List(vec![component(vector.x()), component(vector.y()), component(vector.z())])
            }
            Value::Buffer(_) => return Err(Self::bytes()),
            Value::Table(table) => self.table(table, depth)?,
            other => {
                return Err(Refusal::Argument(format!("expected plain data, got {}", other.type_name())));
            }
        })
    }

    fn table(&mut self, table: &mlua::Table, depth: usize) -> Result<Plain, Refusal> {
        use mlua::Value;
        let argument = |error: mlua::Error| Refusal::Argument(error.to_string());
        Self::nesting(depth)?;
        let at = table.to_pointer();
        if self.path.contains(&at) {
            return Err(Refusal::Unsupported("the value contains itself".to_owned()));
        }
        self.path.push(at);
        let items = i64::try_from(table.raw_len()).unwrap_or(i64::MAX);
        let is_list =
            items > 0 || table.metatable().is_some_and(|meta| meta.to_pointer() == self.arrays.to_pointer());
        let plain = if is_list {
            let mut list = Vec::new();
            for index in 1..=items {
                let item: Value = table.raw_get(index).map_err(argument)?;
                list.push(self.read(&item, depth + 1)?);
            }
            Plain::List(list)
        } else {
            let mut entries = std::collections::BTreeMap::new();
            for entry in table.pairs::<Value, Value>() {
                let (key, item) = entry.map_err(argument)?;
                let Value::String(name) = &key else {
                    return Err(Refusal::Argument(format!(
                        "invalid type: {}, expected a string",
                        key.type_name()
                    )));
                };
                self.count(1, 0)?;
                let name = self.text(name)?;
                entries.insert(name, self.read(&item, depth + 1)?);
            }
            Plain::Map(entries)
        };
        self.path.pop();
        Ok(plain)
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
