//! What a function takes with it: read on the script's VM ([`Parcel::pack`]), made again on another ([`Parcel::unpack`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::{CStr, c_int, c_void};
use std::sync::Arc;

use mlua::{AnyUserData, Function, LightUserData, Lua, Table, Value, ffi};

use crate::{Host, MODULES, source_of};

unsafe extern "C-unwind" {
    fn neoc_closure_place(state: *mut ffi::lua_State, index: c_int) -> c_int;
    fn neoc_closure_captures(state: *mut ffi::lua_State, index: c_int) -> c_int;
    fn neoc_closure_varies(state: *mut ffi::lua_State, index: c_int, n: c_int) -> c_int;
    fn neoc_closure_variable(state: *mut ffi::lua_State, index: c_int, n: c_int) -> *const c_void;
    fn neoc_closure_join(state: *mut ffi::lua_State, to: c_int, n: c_int, from: c_int, m: c_int);
    fn neoc_closure_make(state: *mut ffi::lua_State, index: c_int, place: c_int) -> c_int;
}

/// One value, which names others by their place in [`Parcel::items`]: values may hold each other.
enum Item {
    Nil,
    Boolean(bool),
    Integer(i64),
    Number(f64),
    Vector(mlua::Vector),
    Text(Box<[u8]>),
    Function {
        chunk: usize,
        place: c_int,
        captured: Box<[Captured]>,
    },
    Table {
        pairs: Box<[(usize, usize)]>,
        metatable: Option<usize>,
        /// It cannot be changed.
        frozen: bool,
    },
    Buffer(Box<[u8]>),
    Module {
        name: Box<str>,
        from: Box<str>,
    },
    /// What a module, or the globals, have under these names.
    Within {
        module: Option<usize>,
        names: Box<[Name]>,
    },
    Shared(Shared),
    /// Being read: something it holds, holds it.
    Open,
    /// It could not go, and this is why. Whatever needs it fails the same way.
    Refused(String),
    /// Something a module has that could not go: an object that raises the reason when it is used.
    Missing(String),
}

/// What a function captured.
#[derive(Clone, Copy)]
enum Captured {
    Value(usize),
    /// A variable that is assigned again, by its place in [`Parcel::variables`]: functions may have it together.
    Variable(usize),
}

/// A key on the way from a module to something in it.
#[derive(Clone)]
enum Name {
    Text(Box<[u8]>),
    Index(i64),
}

struct Shared(neoc_abi::Shared);
// SAFETY: what a module shares may be used from any thread, functions and data: `neoc_abi::SHARE` asks it.
unsafe impl Send for Shared {}
// SAFETY: as above.
unsafe impl Sync for Shared {}
impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: its own data, once.
        unsafe { (self.0.drop)(self.0.data) }
    }
}

/// A global a script made: its name, and the value that went along or why it could not.
type Global = (Box<[u8]>, Result<usize, String>);
/// Where each value that modules hold is found again: the module it is in, and the way there.
type Places = HashMap<*const c_void, (Option<usize>, Vec<Name>)>;

/// How a module was required: its name, and the chunk that asked for it.
type Required = (Box<str>, Box<str>);

struct Chunk {
    name: String,
    source: Arc<[u8]>,
    /// The globals its script made: each a value that went along, or why it could not.
    globals: Vec<Global>,
    whose: Whose,
}

pub struct Parcel {
    items: Vec<Item>,
    chunks: Vec<Chunk>,
    /// The value each variable had.
    variables: Vec<usize>,
    /// Which items are Luau modules, with the name and the chunk they were required by: in the other VM they are too.
    modules: HashMap<usize, Required>,
}

fn refused(what: &str, why: &str) -> mlua::Error {
    mlua::Error::runtime(format!("a function that other threads call cannot have {what}: {why}"))
}

/// The words of an error, without the stack it was raised on.
fn said(error: &mlua::Error) -> String {
    let text = match error {
        mlua::Error::RuntimeError(text) => text.clone(),
        mlua::Error::CallbackError { cause, .. } => return said(cause),
        error => error.to_string(),
    };
    // a module's own mlua has put its words for the kind of error before
    let text = text.split("\nstack traceback:").next().unwrap_or_default();
    text.trim_start_matches("runtime error: ").to_owned()
}

/// What Luau says of a function, asked with it on the stack.
struct Closure {
    place: c_int,
    /// Each captured variable: its name, its value and, if it is assigned again, which variable it is.
    captured: Vec<(String, Value, Option<*const c_void>)>,
}

impl Closure {
    fn of(lua: &Lua, function: &Function) -> mlua::Result<Self> {
        let (mut place, mut count) = (0, 0);
        // SAFETY: only reads the function, the one value on the stack.
        unsafe {
            lua.exec_raw::<()>(function, |state| {
                place = neoc_closure_place(state, 1);
                count = neoc_closure_captures(state, 1);
            })?;
        }
        let mut captured = Vec::new();
        for n in (1..=count).take_while(|_| place >= 0) {
            let (mut name, mut varies) = (String::new(), None);
            // SAFETY: as above; `lua_getupvalue` pushes the value it names, which is what is returned.
            let value = unsafe {
                lua.exec_raw::<Value>(function, |state| {
                    if neoc_closure_varies(state, 1, n) != 0 {
                        varies = Some(neoc_closure_variable(state, 1, n));
                    }
                    let named = ffi::lua_getupvalue(state, 1, n);
                    if !named.is_null() {
                        name = CStr::from_ptr(named).to_string_lossy().into_owned();
                    }
                    ffi::lua_remove(state, 1);
                })?
            };
            captured.push((name, value, varies));
        }
        Ok(Self { place, captured })
    }
}

struct Packing<'a> {
    lua: &'a Lua,
    parcel: Parcel,
    /// Where each value with an identity is.
    known: HashMap<*const c_void, usize>,
    variables: HashMap<*const c_void, usize>,
    /// The chunk of the function that is moved.
    root: String,
    depth: usize,
    /// Where everything reached from the globals and the modules is found, once it is asked for.
    places: Option<Places>,
    /// The tables that Luau modules hold.
    held: HashSet<*const c_void>,
}

/// How deep values may hold each other: each level is a few calls here, on a thread that may have 2 MB of stack.
const DEEPEST: usize = 100;

/// Whose a value is, which says what becomes of one that can be changed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// The function's that is moved: it is refused, for the script would think that threads share it.
    Its,
    /// A Luau module's: each VM has its own, as each thread has its own `thread_local!` in Rust.
    Modules,
}
use Whose::{Its, Modules};

impl Parcel {
    /// Reads `function` and all it needs. It is the first item.
    pub fn pack(lua: &Lua, function: &Function) -> mlua::Result<Self> {
        let parcel =
            Self { items: Vec::new(), chunks: Vec::new(), variables: Vec::new(), modules: HashMap::new() };
        let mut packing = Packing {
            lua,
            parcel,
            known: HashMap::new(),
            variables: HashMap::new(),
            root: function.info().source.unwrap_or_default(),
            depth: 0,
            places: None,
            held: HashSet::new(),
        };
        packing.value(&Value::Function(function.clone()), "this function", Its)?;
        Ok(packing.parcel)
    }
}

impl Packing<'_> {
    fn add(&mut self, item: Item) -> usize {
        self.parcel.items.push(item);
        self.parcel.items.len() - 1
    }

    /// Something a module has goes along whatever it is: what cannot raises the reason when it is used.
    fn part(&mut self, value: &Value, what: &str, whose: Whose) -> mlua::Result<usize> {
        match self.value(value, what, whose) {
            Err(error) if whose == Modules => Ok(self.add(Item::Missing(said(&error)))),
            done => done,
        }
    }

    fn value(&mut self, value: &Value, what: &str, whose: Whose) -> mlua::Result<usize> {
        let item = match value {
            Value::Nil => Item::Nil,
            Value::Boolean(b) => Item::Boolean(*b),
            Value::Integer(n) => Item::Integer(*n),
            Value::Number(n) => Item::Number(*n),
            Value::Vector(v) => Item::Vector(*v),
            Value::String(text) => Item::Text(text.as_bytes().to_vec().into()),
            Value::Function(_) | Value::Table(_) | Value::UserData(_) | Value::Buffer(_) => {
                return self.object(value, what, whose);
            }
            Value::Thread(_) => return Err(refused(what, "a coroutine belongs to the VM it runs in")),
            _ => return Err(refused(what, "it belongs to the VM it is in")),
        };
        Ok(self.add(item))
    }

    fn object(&mut self, value: &Value, what: &str, whose: Whose) -> mlua::Result<usize> {
        let at = value.to_pointer();
        if let Some(known) = self.known.get(&at) {
            return match &self.parcel.items[*known] {
                Item::Refused(why) => Err(mlua::Error::runtime(why)),
                _ => Ok(*known),
            };
        }
        if self.depth == DEEPEST {
            return Err(refused(what, "it is too deep in other values"));
        }
        let index = self.add(Item::Open);
        self.known.insert(at, index);
        self.depth += 1;
        let read = self.read(value, what, whose, index);
        self.depth -= 1;
        match read {
            Ok(item) => {
                self.parcel.items[index] = item;
                Ok(index)
            }
            Err(error) => {
                self.parcel.items[index] = Item::Refused(said(&error));
                Err(error)
            }
        }
    }

    fn read(&mut self, value: &Value, what: &str, mut whose: Whose, index: usize) -> mlua::Result<Item> {
        // an object is shared where it can be: found again through a module, it would be another one
        let shared = if let Value::UserData(object) = value { Some(self.shared(object, what)) } else { None };
        if let Some(Ok(item)) = shared {
            return Ok(item);
        }
        if let Some(((name, from), written)) = self.module(value)? {
            if !written {
                return Ok(Item::Module { name, from });
            }
            self.parcel.modules.insert(index, (name, from));
            whose = Modules;
        }
        if let Value::Function(function) = value
            && Closure::of(self.lua, function)?.place >= 0
        {
            return self.function(function, what, whose);
        }
        self.look()?;
        let at = value.to_pointer();
        if let Some((module, names)) = self.places.as_ref().and_then(|places| places.get(&at)).cloned() {
            return Ok(Item::Within { module, names: names.into() });
        }
        match (value, shared) {
            (Value::Function(_), _) => Err(refused(what, "it is a Rust function that no module has by name")),
            (Value::Table(table), _) => {
                let whose = if self.held.contains(&at) { Modules } else { whose };
                self.table(table, what, whose)
            }
            (Value::Buffer(buffer), _) if whose == Modules => Ok(Item::Buffer(buffer.to_vec().into())),
            (Value::Buffer(_), _) => {
                Err(refused(what, "a buffer can be changed, so two threads cannot both have it"))
            }
            (_, Some(refused)) => refused,
            _ => Err(refused(what, "it belongs to the VM it is in")),
        }
    }

    /// How a module was required, and whether it is written in Luau: such a one is taken along, for what it made is to
    /// be shared and not made again. Any other is required again.
    fn module(&self, value: &Value) -> mlua::Result<Option<(Required, bool)>> {
        let modules = self.lua.named_registry_value::<Option<Table>>(MODULES)?;
        let how = modules.map(|modules| modules.raw_get::<Option<Table>>(value)).transpose()?.flatten();
        let Some(how) = how else { return Ok(None) };
        let (name, from): (String, String) = (how.raw_get(1)?, how.raw_get(2)?);
        Ok(Some(((name.into(), from.into()), how.raw_get(3)?)))
    }

    /// Finds everything the built-in globals and the native modules have, by where it is, and what tables Luau modules
    /// hold. Once.
    fn look(&mut self) -> mlua::Result<()> {
        if self.places.is_some() {
            return Ok(());
        }
        self.places = Some(HashMap::new());
        let mut places = HashMap::new();
        let mut left: VecDeque<(Table, Option<usize>, Vec<Name>)> = VecDeque::new();
        let mut held: Vec<Table> = Vec::new();
        let mut globals = self.lua.globals();
        // a script's own globals read through to the built-ins, which are the ones every VM has
        while let Some(Value::Table(below)) =
            globals.metatable().map(|meta| meta.raw_get::<Value>("__index")).transpose()?
        {
            globals = below;
        }
        left.push_back((globals, None, Vec::new()));
        if let Some(modules) = self.lua.named_registry_value::<Option<Table>>(MODULES)? {
            for pair in modules.pairs::<Value, Table>() {
                let (module, how) = pair?;
                let Value::Table(table) = &module else { continue };
                if how.raw_get(3)? {
                    held.push(table.clone());
                } else {
                    let at = self.value(&module, "a module", Its)?;
                    left.push_back((table.clone(), Some(at), Vec::new()));
                }
            }
        }
        while let Some((table, module, path)) = left.pop_front() {
            for pair in table.pairs::<Value, Value>() {
                let (key, value) = pair?;
                let name = match &key {
                    Value::String(text) => Name::Text(text.as_bytes().to_vec().into()),
                    Value::Integer(n) => Name::Index(*n),
                    _ => continue,
                };
                if !matches!(value, Value::Table(_) | Value::Function(_) | Value::UserData(_)) {
                    continue;
                }
                let std::collections::hash_map::Entry::Vacant(place) = places.entry(value.to_pointer())
                else {
                    continue;
                };
                let path: Vec<Name> = path.iter().cloned().chain([name]).collect();
                place.insert((module, path.clone()));
                if let Value::Table(inner) = value {
                    left.push_back((inner, module, path));
                }
            }
        }
        while let Some(table) = held.pop() {
            if !places.contains_key(&table.to_pointer()) && self.held.insert(table.to_pointer()) {
                for pair in table.pairs::<Value, Value>() {
                    if let (_, Value::Table(inner)) = pair? {
                        held.push(inner);
                    }
                }
            }
        }
        self.places = Some(places);
        Ok(())
    }

    fn function(&mut self, function: &Function, what: &str, whose: Whose) -> mlua::Result<Item> {
        let closure = Closure::of(self.lua, function)?;
        let source = function.info().source.unwrap_or_default();
        // one of another file is a module's, though the moved function has it and not the module
        let whose = if source == self.root { whose } else { Modules };
        let chunk = self.chunk(function, &source, what, whose)?;
        let mut captured = Vec::new();
        for (name, value, varies) in closure.captured {
            let what = if name.is_empty() { "a captured variable".to_owned() } else { format!("`{name}`") };
            match varies {
                None => captured.push(Captured::Value(self.part(&value, &what, whose)?)),
                Some(variable) if whose == Modules => {
                    let next = self.parcel.variables.len();
                    let at = *self.variables.entry(variable).or_insert(next);
                    if at == next {
                        // its place first: the value may be a function that has the variable
                        self.parcel.variables.push(usize::MAX);
                        self.parcel.variables[at] = self.part(&value, &what, whose)?;
                    }
                    captured.push(Captured::Variable(at));
                }
                Some(_) => {
                    return Err(refused(
                        &what,
                        "it is assigned more than once, and each thread would have its own; assign it once, or share \
                         an object that may be changed by several threads",
                    ));
                }
            }
        }
        Ok(Item::Function { chunk, place: closure.place, captured: captured.into() })
    }

    fn chunk(&mut self, function: &Function, name: &str, what: &str, whose: Whose) -> mlua::Result<usize> {
        if let Some(at) = self.parcel.chunks.iter().position(|chunk| chunk.name == name) {
            return Ok(at);
        }
        let source = source_of(self.lua, name);
        let Some(source) = source else {
            return Err(refused(what, "its source is not known, so it cannot be made again"));
        };
        self.parcel.chunks.push(Chunk { name: name.to_owned(), source, globals: Vec::new(), whose });
        let at = self.parcel.chunks.len() - 1;
        let mut globals = Vec::new();
        let own = function.environment().map_or_else(|| self.lua.create_table(), Ok)?;
        for pair in own.pairs::<Value, Value>() {
            let (Value::String(name), value) = pair? else { continue };
            let what = format!("the global `{}`", name.to_string_lossy());
            // a built-in that is no script's own is there already
            if self.is_built_in(&value)? {
                continue;
            }
            let value = self.value(&value, &what, whose).map_err(|error| said(&error));
            globals.push((name.as_bytes().to_vec().into(), value));
        }
        self.parcel.chunks[at].globals = globals;
        Ok(at)
    }

    fn is_built_in(&mut self, value: &Value) -> mlua::Result<bool> {
        if !matches!(value, Value::Table(_) | Value::Function(_) | Value::UserData(_)) {
            return Ok(false);
        }
        self.look()?;
        let at = value.to_pointer();
        Ok(self
            .places
            .as_ref()
            .and_then(|places| places.get(&at))
            .is_some_and(|(module, _)| module.is_none()))
    }

    fn table(&mut self, table: &Table, what: &str, whose: Whose) -> mlua::Result<Item> {
        let frozen = table.is_readonly();
        if !frozen && whose == Its {
            return Err(refused(
                what,
                "it is a table that can be changed, and each thread would have its own; `table.freeze` it, or share \
                 an object that may be changed by several threads",
            ));
        }
        let mut pairs = Vec::new();
        for pair in table.pairs::<Value, Value>() {
            let (key, value) = pair?;
            let what = match &key {
                Value::String(name) => format!("{what}.{}", name.to_string_lossy()),
                _ => format!("something in {what}"),
            };
            pairs.push((self.part(&key, &what, whose)?, self.part(&value, &what, whose)?));
        }
        let metatable = table
            .metatable()
            .map(|meta| self.part(&Value::Table(meta), &format!("the metatable of {what}"), whose));
        Ok(Item::Table { pairs: pairs.into(), metatable: metatable.transpose()?, frozen })
    }

    fn shared(&mut self, object: &AnyUserData, what: &str) -> mlua::Result<Item> {
        let why = "it is an object that only one thread may use";
        // SAFETY: only reads a field, which is then returned.
        let share = unsafe {
            self.lua.exec_raw::<Option<Function>>(object, |state| {
                ffi::lua_getfield(state, 1, c"__share".as_ptr());
                ffi::lua_remove(state, 1);
            })
        };
        // an object with no such method may give nil or an error for a name it does not know
        let Ok(Some(share)) = share else { return Err(refused(what, why)) };
        self.lua.set_app_data(Offered(None));
        share.call::<()>(object).map_err(|e| refused(what, &said(&e)))?;
        let offered = self.lua.remove_app_data::<Offered>().and_then(|offered| offered.0);
        offered.map(Item::Shared).ok_or_else(|| refused(what, why))
    }
}

/// What an object that was asked to share itself gave.
struct Offered(Option<Shared>);

/// The function objects share themselves with: [`neoc_abi::SHARED`].
pub fn offers(lua: &Lua) -> mlua::Result<Function> {
    lua.create_function(|lua, at: LightUserData| {
        // SAFETY: only a module can call this, with the address of one it gives up.
        let shared = Shared(unsafe { at.0.cast_const().cast::<neoc_abi::Shared>().read() });
        if let Some(mut offered) = lua.app_data_mut::<Offered>() {
            offered.0 = Some(shared);
        }
        Ok(())
    })
}

struct Unpacking<'a> {
    lua: &'a Lua,
    host: &'a dyn Host,
    parcel: &'a Parcel,
    made: Vec<Option<Value>>,
    chunks: Vec<Option<Function>>,
    /// A function that has each variable, and one that gives it a value.
    variables: Vec<Option<(Function, Function)>>,
    /// What has been made and does not hold its values yet: values may hold each other to any depth.
    empty: Vec<Empty>,
}

enum Empty {
    Table(Table, usize),
    Function(Function, usize),
    Variable(Function, usize),
    /// The globals of a chunk.
    Globals(Table, usize),
}

impl Parcel {
    /// Makes the function in another VM.
    pub fn unpack(&self, lua: &Lua, host: &dyn Host) -> mlua::Result<Function> {
        let mut unpacking = Unpacking {
            lua,
            host,
            parcel: self,
            made: vec![None; self.items.len()],
            chunks: vec![None; self.chunks.len()],
            variables: vec![None; self.variables.len()],
            empty: Vec::new(),
        };
        let made = unpacking.make(0)?;
        while let Some(empty) = unpacking.empty.pop() {
            unpacking.fill(empty)?;
        }
        match made {
            Value::Function(function) => Ok(function),
            _ => Err(mlua::Error::runtime("what was moved is not a function")),
        }
    }
}

impl Unpacking<'_> {
    fn make(&mut self, at: usize) -> mlua::Result<Value> {
        if let Some(made) = &self.made[at] {
            return Ok(made.clone());
        }
        let parcel = self.parcel;
        let value = match &parcel.items[at] {
            Item::Nil => Value::Nil,
            Item::Open => return Err(mlua::Error::runtime("this function was not moved whole")),
            Item::Refused(why) => return Err(mlua::Error::runtime(why)),
            Item::Boolean(b) => Value::Boolean(*b),
            Item::Integer(n) => Value::Integer(*n),
            Item::Number(n) => Value::Number(*n),
            Item::Vector(v) => Value::Vector(*v),
            Item::Text(text) => Value::String(self.lua.create_string(text)?),
            Item::Function { chunk, place, .. } => self.function(at, *chunk, *place)?,
            Item::Table { .. } => {
                let table = self.lua.create_table()?;
                self.empty.push(Empty::Table(table.clone(), at));
                Value::Table(table)
            }
            Item::Buffer(bytes) => Value::Buffer(self.lua.create_buffer(bytes)?),
            Item::Missing(why) => Value::Table(self.missing(why)?),
            Item::Module { name, from } => {
                // as that chunk required it: a path is read from its folder
                let require = self.host.load(self.lua, b"return require(...)", from)?;
                require.call(&**name)?
            }
            Item::Within { module, names } => {
                let mut found = match module {
                    Some(module) => self.make(*module)?,
                    None => {
                        // the built-ins, whatever a script's own globals would shadow
                        Value::Table(self.lua.globals())
                    }
                };
                for name in names {
                    let Value::Table(table) = &found else { break };
                    found = match name {
                        Name::Text(text) => table.get(self.lua.create_string(text)?)?,
                        Name::Index(n) => table.get(*n)?,
                    };
                }
                found
            }
            Item::Shared(shared) => {
                // SAFETY: the module that shared it pushes one object, or raises.
                unsafe {
                    self.lua.exec_raw::<Value>((), |state| (shared.0.open)(state.cast(), shared.0.data))?
                }
            }
        };
        if let Some((name, from)) = parcel.modules.get(&at) {
            crate::keep_module(self.lua, &value, name, from, true)?;
        }
        self.made[at] = Some(value.clone());
        Ok(value)
    }

    fn function(&mut self, at: usize, chunk: usize, place: c_int) -> mlua::Result<Value> {
        let main = self.chunk(chunk)?;
        // SAFETY: the main function is the one value on the stack, and what is pushed over it is returned.
        let made = unsafe {
            self.lua.exec_raw::<Option<Function>>(main, |state| {
                if neoc_closure_make(state, 1, place) == 0 {
                    ffi::lua_pushnil(state);
                }
                ffi::lua_remove(state, 1);
            })?
        };
        let made = made.ok_or_else(|| mlua::Error::runtime("the script is not the one that was moved"))?;
        self.empty.push(Empty::Function(made.clone(), at));
        Ok(Value::Function(made))
    }

    /// Gives something that was made what it holds.
    fn fill(&mut self, empty: Empty) -> mlua::Result<()> {
        let parcel = self.parcel;
        match empty {
            Empty::Table(table, at) => {
                let Item::Table { pairs, metatable, frozen } = &parcel.items[at] else { return Ok(()) };
                for (key, value) in pairs {
                    let (key, value) = (self.make(*key)?, self.make(*value)?);
                    table.raw_set(key, value)?;
                }
                if let Some(Value::Table(meta)) = metatable.map(|meta| self.make(meta)).transpose()? {
                    table.set_metatable(Some(meta))?;
                }
                table.set_readonly(*frozen);
            }
            Empty::Function(made, at) => {
                let Item::Function { captured, .. } = &parcel.items[at] else { return Ok(()) };
                for (n, item) in (1..).zip(captured) {
                    match item {
                        Captured::Value(item) => {
                            let value = self.make(*item)?;
                            // SAFETY: the function, then the value, which `lua_setupvalue` takes off the stack.
                            unsafe {
                                self.lua.exec_raw::<()>((&made, value), |state| {
                                    ffi::lua_setupvalue(state, 1, n);
                                    ffi::lua_settop(state, 0);
                                })?;
                            }
                        }
                        Captured::Variable(variable) => {
                            let has = self.variable(*variable)?;
                            // SAFETY: two functions written in Luau, and `has` has the one variable.
                            unsafe {
                                self.lua.exec_raw::<()>((&made, has), |state| {
                                    neoc_closure_join(state, 1, n, 2, 1);
                                    ffi::lua_settop(state, 0);
                                })?;
                            }
                        }
                    }
                }
            }
            Empty::Variable(give, item) => give.call::<()>(self.make(item)?)?,
            Empty::Globals(own, chunk) => {
                let chunk = &parcel.chunks[chunk];
                for (name, value) in &chunk.globals {
                    if let Ok(item) = value {
                        own.raw_set(self.lua.create_string(name)?, self.make(*item)?)?;
                    }
                }
                // to assign one would change it in this VM only, which nobody would notice
                own.set_readonly(chunk.whose == Its);
            }
        }
        Ok(())
    }

    /// A function that has the variable, and no other.
    fn variable(&mut self, at: usize) -> mlua::Result<Function> {
        if let Some((has, _)) = &self.variables[at] {
            return Ok(has.clone());
        }
        let (has, give): (Function, Function) = self
            .lua
            .load("local v; return function() return v end, function(new) v = new end")
            .set_name("=moved")
            .call(())?;
        self.empty.push(Empty::Variable(give.clone(), self.parcel.variables[at]));
        self.variables[at] = Some((has.clone(), give));
        Ok(has)
    }

    /// An object that raises `why` whatever is done with it.
    fn missing(&self, why: &str) -> mlua::Result<Table> {
        let raise: Function = self
            .lua
            .load("local error, why = error, ...; return function() error(why, 2) end")
            .set_name("=moved")
            .call(why)?;
        let meta = self.lua.create_table()?;
        for does in [
            "__index",
            "__newindex",
            "__call",
            "__iter",
            "__len",
            "__tostring",
            "__concat",
            "__eq",
            "__lt",
            "__le",
            "__add",
            "__sub",
            "__mul",
            "__div",
            "__idiv",
            "__mod",
            "__pow",
            "__unm",
        ] {
            meta.raw_set(does, &raise)?;
        }
        let missing = self.lua.create_table()?;
        missing.set_metatable(Some(meta))?;
        Ok(missing)
    }

    fn chunk(&mut self, at: usize) -> mlua::Result<Function> {
        if let Some(made) = &self.chunks[at] {
            return Ok(made.clone());
        }
        let parcel = self.parcel;
        let chunk = &parcel.chunks[at];
        let main = self.host.load(self.lua, &chunk.source, &chunk.name)?;
        crate::keep_source(self.lua, &chunk.name, &chunk.source)?;
        self.chunks[at] = Some(main.clone());
        if let Some(own) = main.environment() {
            let missing = self.lua.create_table()?;
            for (name, value) in &chunk.globals {
                if let Err(why) = value {
                    missing.raw_set(self.lua.create_string(name)?, why.as_str())?;
                }
            }
            // a global that could not come is not nil: whoever reads it is told why
            if !missing.is_empty()
                && let Some(Value::Table(below)) =
                    own.metatable().map(|meta| meta.raw_get::<Value>("__index")).transpose()?
            {
                let read = self.lua.create_function(move |_, (_, name): (Table, Value)| {
                    match missing.raw_get::<Option<String>>(&name)? {
                        Some(why) => Err(mlua::Error::runtime(why)),
                        None => below.get::<Value>(name),
                    }
                })?;
                let meta = self.lua.create_table()?;
                meta.raw_set("__index", read)?;
                own.set_metatable(Some(meta))?;
            }
            self.empty.push(Empty::Globals(own, at));
        }
        Ok(main)
    }
}
