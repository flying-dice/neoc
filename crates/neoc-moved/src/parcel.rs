//! What a function takes with it: read on the script's VM ([`Parcel::pack`]), made again on another ([`Parcel::unpack`]).

use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, c_int, c_void};
use std::sync::Arc;

use mlua::{AnyUserData, Function, LightUserData, Lua, Table, Value, ffi};

use crate::{Host, MODULES, source_of};

unsafe extern "C-unwind" {
    fn neoc_closure_place(state: *mut ffi::lua_State, index: c_int) -> c_int;
    fn neoc_closure_captures(state: *mut ffi::lua_State, index: c_int) -> c_int;
    fn neoc_closure_varies(state: *mut ffi::lua_State, index: c_int, n: c_int) -> c_int;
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
        captured: Box<[usize]>,
    },
    Table {
        pairs: Box<[(usize, usize)]>,
        metatable: Option<usize>,
    },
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

struct Chunk {
    name: String,
    source: Arc<[u8]>,
    /// The globals its script made: each a value that went along, or why it could not.
    globals: Vec<Global>,
}

pub struct Parcel {
    items: Vec<Item>,
    chunks: Vec<Chunk>,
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
    /// Each captured variable: its name, its value and whether it is assigned again.
    captured: Vec<(String, Value, bool)>,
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
            let (mut name, mut varies) = (String::new(), false);
            // SAFETY: as above; `lua_getupvalue` pushes the value it names, which is what is returned.
            let value = unsafe {
                lua.exec_raw::<Value>(function, |state| {
                    varies = neoc_closure_varies(state, 1, n) != 0;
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
    /// Where everything reached from the globals and the modules is found, once it is asked for.
    places: Option<Places>,
}

impl Parcel {
    /// Reads `function` and all it needs. It is the first item.
    pub fn pack(lua: &Lua, function: &Function) -> mlua::Result<Self> {
        let parcel = Self { items: Vec::new(), chunks: Vec::new() };
        let mut packing = Packing { lua, parcel, known: HashMap::new(), places: None };
        packing.value(&Value::Function(function.clone()), "this function")?;
        Ok(packing.parcel)
    }
}

impl Packing<'_> {
    fn add(&mut self, item: Item) -> usize {
        self.parcel.items.push(item);
        self.parcel.items.len() - 1
    }

    fn value(&mut self, value: &Value, what: &str) -> mlua::Result<usize> {
        let item = match value {
            Value::Nil => Item::Nil,
            Value::Boolean(b) => Item::Boolean(*b),
            Value::Integer(n) => Item::Integer(*n),
            Value::Number(n) => Item::Number(*n),
            Value::Vector(v) => Item::Vector(*v),
            Value::String(text) => Item::Text(text.as_bytes().to_vec().into()),
            Value::Function(_) | Value::Table(_) | Value::UserData(_) => return self.object(value, what),
            Value::Buffer(_) => {
                return Err(refused(what, "a buffer can be changed, so two threads cannot both have it"));
            }
            Value::Thread(_) => return Err(refused(what, "a coroutine belongs to the VM it runs in")),
            _ => return Err(refused(what, "it belongs to the VM it is in")),
        };
        Ok(self.add(item))
    }

    fn object(&mut self, value: &Value, what: &str) -> mlua::Result<usize> {
        let at = value.to_pointer();
        if let Some(known) = self.known.get(&at) {
            return match &self.parcel.items[*known] {
                Item::Refused(why) => Err(mlua::Error::runtime(why)),
                _ => Ok(*known),
            };
        }
        let index = self.add(Item::Open);
        self.known.insert(at, index);
        match self.read(value, what) {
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

    fn read(&mut self, value: &Value, what: &str) -> mlua::Result<Item> {
        // an object is shared where it can be: found again through a module, it would be another one
        let shared = if let Value::UserData(object) = value { Some(self.shared(object, what)) } else { None };
        if let Some(Ok(item)) = shared {
            return Ok(item);
        }
        if let Some(item) = self.found(value)? {
            return Ok(item);
        }
        match (value, shared) {
            (Value::Function(function), _) => self.function(function, what),
            (Value::Table(table), _) => self.table(table, what),
            (_, Some(refused)) => refused,
            _ => Err(refused(what, "it belongs to the VM it is in")),
        }
    }

    /// A module, or something the globals or a module have: found again there, not taken along. A function written in
    /// Luau is taken along: it may have captured what a module made, which is to be shared and not made again.
    fn found(&mut self, value: &Value) -> mlua::Result<Option<Item>> {
        if let Some(modules) = self.lua.named_registry_value::<Option<Table>>(MODULES)?
            && let Some(how) = modules.raw_get::<Option<Table>>(value)?
        {
            let (name, from): (String, String) = (how.raw_get(1)?, how.raw_get(2)?);
            return Ok(Some(Item::Module { name: name.into(), from: from.into() }));
        }
        if let Value::Function(function) = value
            && Closure::of(self.lua, function)?.place >= 0
        {
            return Ok(None);
        }
        if self.places.is_none() {
            self.places = Some(self.look()?);
        }
        let place = self.places.as_ref().and_then(|places| places.get(&value.to_pointer())).cloned();
        Ok(place.map(|(module, names)| Item::Within { module, names: names.into() }))
    }

    /// Everything the built-in globals and the modules have, by where it is.
    fn look(&mut self) -> mlua::Result<Places> {
        let mut places = HashMap::new();
        let mut left: VecDeque<(Table, Option<usize>, Vec<Name>)> = VecDeque::new();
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
                let (module, _) = pair?;
                if let Value::Table(table) = &module {
                    let at = self.value(&module, "a module")?;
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
        Ok(places)
    }

    fn function(&mut self, function: &Function, what: &str) -> mlua::Result<Item> {
        let closure = Closure::of(self.lua, function)?;
        if closure.place < 0 {
            return Err(refused(what, "it is a Rust function that no module has by name"));
        }
        let info = function.info();
        let chunk = self.chunk(function, info.source.as_deref().unwrap_or_default(), what)?;
        let mut captured = Vec::new();
        for (name, value, varies) in closure.captured {
            let what = if name.is_empty() { "a captured variable".to_owned() } else { format!("`{name}`") };
            if varies {
                return Err(refused(
                    &what,
                    "it is assigned more than once, and each thread would have its own; assign it once, or share an \
                     object that may be changed by several threads",
                ));
            }
            captured.push(self.value(&value, &what)?);
        }
        Ok(Item::Function { chunk, place: closure.place, captured: captured.into() })
    }

    fn chunk(&mut self, function: &Function, name: &str, what: &str) -> mlua::Result<usize> {
        if let Some(at) = self.parcel.chunks.iter().position(|chunk| chunk.name == name) {
            return Ok(at);
        }
        let source = source_of(self.lua, name);
        let Some(source) = source else {
            return Err(refused(what, "its source is not known, so it cannot be made again"));
        };
        self.parcel.chunks.push(Chunk { name: name.to_owned(), source, globals: Vec::new() });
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
            let value = self.value(&value, &what).map_err(|error| said(&error));
            globals.push((name.as_bytes().to_vec().into(), value));
        }
        self.parcel.chunks[at].globals = globals;
        Ok(at)
    }

    fn is_built_in(&mut self, value: &Value) -> mlua::Result<bool> {
        if !matches!(value, Value::Table(_) | Value::Function(_) | Value::UserData(_)) {
            return Ok(false);
        }
        if self.places.is_none() {
            self.places = Some(self.look()?);
        }
        let at = value.to_pointer();
        Ok(self
            .places
            .as_ref()
            .and_then(|places| places.get(&at))
            .is_some_and(|(module, _)| module.is_none()))
    }

    fn table(&mut self, table: &Table, what: &str) -> mlua::Result<Item> {
        if !table.is_readonly() {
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
            pairs.push((self.value(&key, &what)?, self.value(&value, &what)?));
        }
        let metatable = table
            .metatable()
            .map(|meta| self.value(&Value::Table(meta), &format!("the metatable of {what}")));
        Ok(Item::Table { pairs: pairs.into(), metatable: metatable.transpose()? })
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
        };
        match unpacking.make(0)? {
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
            Item::Function { chunk, place, captured } => return self.function(at, *chunk, *place, captured),
            Item::Table { pairs, metatable } => {
                let table = self.lua.create_table()?;
                self.made[at] = Some(Value::Table(table.clone()));
                for (key, value) in pairs {
                    let (key, value) = (self.make(*key)?, self.make(*value)?);
                    table.raw_set(key, value)?;
                }
                if let Some(Value::Table(meta)) = metatable.map(|meta| self.make(meta)).transpose()? {
                    table.set_metatable(Some(meta))?;
                }
                table.set_readonly(true);
                return Ok(Value::Table(table));
            }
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
        self.made[at] = Some(value.clone());
        Ok(value)
    }

    fn function(&mut self, at: usize, chunk: usize, place: c_int, captured: &[usize]) -> mlua::Result<Value> {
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
        // first, for a function that captured itself
        self.made[at] = Some(Value::Function(made.clone()));
        for (n, item) in (1..).zip(captured) {
            let value = self.make(*item)?;
            // SAFETY: the function, then the value, which `lua_setupvalue` takes off the stack.
            unsafe {
                self.lua.exec_raw::<()>((&made, value), |state| {
                    ffi::lua_setupvalue(state, 1, n);
                    ffi::lua_settop(state, 0);
                })?;
            }
        }
        Ok(Value::Function(made))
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
                let name = self.lua.create_string(name)?;
                match value {
                    Ok(item) => own.raw_set(name, self.make(*item)?)?,
                    Err(why) => missing.raw_set(name, why.as_str())?,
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
            // to assign one would change it in this VM only, which nobody would notice
            own.set_readonly(true);
        }
        Ok(main)
    }
}
