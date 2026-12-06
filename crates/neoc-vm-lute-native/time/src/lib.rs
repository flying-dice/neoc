//! `@lute/time`, as Lute's `lute/time/src/time.cpp` builds it (`luteopen_time`): a read-only table with `now`, `since`
//! and `duration`, whose `Duration` and `Instant` are userdata with arithmetic and comparison metamethods.
//!
//! Each behaves as the C++ does where that differs from the `.luau` definitions:
//! - a `Duration` is whole seconds and sub-second nanoseconds; `-` clamps each part at zero, `*` and `/` go through
//!   nanoseconds and a double, and `toDays` and `toWeeks` are truncated to whole numbers;
//! - `Instant` is a timespec of the monotonic clock; `since` and `elapsed` answer in single precision (`float_t`), and
//!   `Instant - Instant` makes a `Duration` from that single-precision number;
//! - errors are raised as Lute's are, as plain strings ([`neoc_vm_core::lute::function`]): `luaL_error`'s after the
//!   calling line, a wrong argument as `luaL_checkudata`/`luaL_checknumber` word it.
//!
//! Known differences: `getmetatable` answers `false` (the engine's userdata locks its metatable with `false`; Lute
//! answers its own text), and `duration.create`/`nanoseconds` take 64-bit integers where Lute's `luaL_checkinteger` is
//! 32-bit. Lute's metatables are made when the library is opened; here when the first value is created.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use neoc_vm_core::lute::{LuteError, LuteResult, function};
use neoc_vm_core::mlua::{
    self, AnyUserData, Lua, MultiValue, Table, UserData, UserDataFields as _, UserDataRegistry, Value,
};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "time", open }
}

const NANOS_PER_SECOND: i64 = 1_000_000_000;
const SECONDS_PER_MINUTE: f64 = 60.0;
const SECONDS_PER_HOUR: f64 = 3600.0;
const SECONDS_PER_DAY: f64 = 86_400.0;
const SECONDS_PER_WEEK: f64 = 604_800.0;

/// libuv's `uv_timespec64_t`: whole seconds and nanoseconds.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Spec {
    sec: i64,
    nsec: i32,
}

impl Spec {
    /// `getSecondsFromTimespec`.
    #[allow(clippy::cast_precision_loss)]
    fn seconds(self) -> f64 {
        self.sec as f64 + f64::from(self.nsec) / 1e9
    }

    /// `getTimespecFromSeconds`: truncated seconds and the fraction in nanoseconds.
    #[allow(clippy::cast_possible_truncation)]
    fn from_seconds(seconds: f64) -> Self {
        Self { sec: seconds as i64, nsec: ((seconds % 1.0) * 1e9) as i32 }
    }

    /// `getTimespecFromNanoseconds`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn from_nanoseconds(nanoseconds: i64) -> Self {
        Self { sec: nanoseconds / NANOS_PER_SECOND, nsec: ((nanoseconds as f64) % 1e9) as i32 }
    }

    /// `getNanosecondsFromTimespec` (a `uint64_t`).
    #[allow(clippy::cast_sign_loss, clippy::cast_precision_loss)]
    fn nanoseconds(self) -> f64 {
        self.sec.wrapping_mul(NANOS_PER_SECOND).wrapping_add(i64::from(self.nsec)) as u64 as f64
    }

    /// Each part raised to zero, as `-`, `*` and `/` leave a result.
    fn clamped(self) -> Self {
        Self { sec: self.sec.max(0), nsec: self.nsec.max(0) }
    }

    fn lt(self, other: Self) -> bool {
        self.sec < other.sec || (self.sec == other.sec && self.nsec < other.nsec)
    }

    fn le(self, other: Self) -> bool {
        self.sec < other.sec || (self.sec == other.sec && self.nsec <= other.nsec)
    }

    /// `diffTimespecs`: `self - right` in seconds, held in a `float_t`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn diff(self, right: Self) -> f64 {
        let mut sec = self.sec.wrapping_sub(right.sec);
        let mut nsec = self.nsec - right.nsec;
        if nsec < 0 {
            sec = sec.wrapping_sub(1);
            nsec += 1_000_000_000;
        }
        let seconds = sec as f64 + f64::from(nsec) / 1e9;
        f64::from(seconds as f32)
    }
}

/// A `Duration`: a span of time.
#[derive(Clone, Copy)]
struct Duration(Spec);

/// An `Instant`: a point of the monotonic clock.
#[derive(Clone, Copy)]
struct Instant(Spec);

/// A comparison metamethod of `kind`, over `at` (the `luaL_checkudata` of the type) and `test`.
fn comparison(
    lua: &Lua,
    name: &'static str,
    at: fn(&MultiValue, usize, &str) -> LuteResult<Spec>,
    test: fn(Spec, Spec) -> bool,
) -> mlua::Result<mlua::Function> {
    function(lua, move |_, args: MultiValue| Ok(test(at(&args, 0, name)?, at(&args, 1, name)?)))
}

impl UserData for Duration {
    fn register(registry: &mut UserDataRegistry<Self>) {
        registry.add_meta_field("__type", "duration");
        registry.add_meta_field_with("__index", duration_index);
        registry.add_meta_field_with("__add", |lua| function(lua, |_, args: MultiValue| duration_add(&args)));
        registry.add_meta_field_with("__sub", |lua| function(lua, |_, args: MultiValue| duration_sub(&args)));
        registry.add_meta_field_with("__mul", |lua| {
            function(lua, |lua, args: MultiValue| duration_mul(lua, &args))
        });
        registry.add_meta_field_with("__div", |lua| {
            function(lua, |lua, args: MultiValue| duration_div(lua, &args))
        });
        registry
            .add_meta_field_with("__eq", |lua| comparison(lua, "Duration__eq", duration_at, |a, b| a == b));
        registry.add_meta_field_with("__lt", |lua| comparison(lua, "Duration__lt", duration_at, Spec::lt));
        registry.add_meta_field_with("__le", |lua| comparison(lua, "Duration__le", duration_at, Spec::le));
        registry.add_meta_field_with("__tostring", |lua| {
            function(lua, |_, args: MultiValue| {
                let spec = duration_at(&args, 0, "Duration__tostring")?;
                Ok(format!("{}.{:09}", spec.sec, spec.nsec))
            })
        });
    }
}

impl UserData for Instant {
    fn register(registry: &mut UserDataRegistry<Self>) {
        registry.add_meta_field("__type", "instant");
        registry.add_meta_field_with("__index", |lua| {
            let index = lua.create_table()?;
            index
                .raw_set("elapsed", function(lua, |_, args: MultiValue| since(&args, "Instant__elapsed"))?)?;
            index.set_readonly(true);
            Ok(index)
        });
        registry.add_meta_field_with("__sub", |lua| {
            function(lua, |lua, args: MultiValue| {
                let left = instant_at(&args, 0, "Instant__sub")?;
                let right = instant_at(&args, 1, "Instant__sub")?;
                Ok(lua.create_userdata(Duration(Spec::from_seconds(left.diff(right))))?)
            })
        });
        registry.add_meta_field_with("__eq", |lua| comparison(lua, "Instant__eq", instant_at, |a, b| a == b));
        registry.add_meta_field_with("__lt", |lua| comparison(lua, "Instant__lt", instant_at, Spec::lt));
        registry.add_meta_field_with("__le", |lua| comparison(lua, "Instant__le", instant_at, Spec::le));
    }
}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let time = lua.create_table()?;
    let duration = lua.create_table()?;
    duration.raw_set("create", function(lua, |lua, args: MultiValue| create(lua, &args))?)?;
    duration.raw_set("nanoseconds", function(lua, |lua, args: MultiValue| nanoseconds(lua, &args))?)?;
    duration.raw_set("microseconds", function(lua, |lua, args: MultiValue| microseconds(lua, &args))?)?;
    duration.raw_set("milliseconds", function(lua, |lua, args: MultiValue| milliseconds(lua, &args))?)?;
    duration.raw_set(
        "seconds",
        function(lua, |lua, args: MultiValue| scaled(lua, &args, "seconds", 1.0, false))?,
    )?;
    duration.raw_set(
        "minutes",
        function(lua, |lua, args: MultiValue| scaled(lua, &args, "minutes", SECONDS_PER_MINUTE, false))?,
    )?;
    duration.raw_set(
        "hours",
        function(lua, |lua, args: MultiValue| scaled(lua, &args, "hours", SECONDS_PER_HOUR, true))?,
    )?;
    duration.raw_set(
        "days",
        function(lua, |lua, args: MultiValue| scaled(lua, &args, "days", SECONDS_PER_DAY, true))?,
    )?;
    duration.raw_set(
        "weeks",
        function(lua, |lua, args: MultiValue| scaled(lua, &args, "weeks", SECONDS_PER_WEEK, true))?,
    )?;
    time.raw_set("duration", duration)?;
    time.raw_set("now", function(lua, |lua, (): ()| Ok(lua.create_userdata(Instant(monotonic()))?))?)?;
    time.raw_set("since", function(lua, |_, args: MultiValue| since(&args, "since"))?)?;
    time.set_readonly(true);
    Ok(time)
}

// ---- the clock ----

/// `uv_clock_gettime(UV_CLOCK_MONOTONIC)`.
#[cfg(unix)]
fn monotonic() -> Spec {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    #[allow(clippy::cast_possible_truncation)]
    Spec { sec: now.tv_sec, nsec: now.tv_nsec as i32 }
}

/// The nearest the standard library gives where `rustix` is absent: the time since this process first asked.
#[cfg(not(unix))]
fn monotonic() -> Spec {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let elapsed = START.get_or_init(std::time::Instant::now).elapsed();
    #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
    Spec { sec: elapsed.as_secs() as i64, nsec: elapsed.subsec_nanos() as i32 }
}

// ---- arguments, as `luaL_check*` reads them ----

/// `luaL_typeerrorL`: after the calling line, naming the function as its debug name does.
fn type_error<T>(args: &MultiValue, index: usize, function: &str, expected: &str) -> LuteResult<T> {
    let got = match args.get(index) {
        None => "no value",
        Some(Value::Nil) => "nil",
        Some(Value::Boolean(_)) => "boolean",
        Some(Value::Integer(_) | Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Table(_)) => "table",
        Some(Value::Function(_)) => "function",
        Some(Value::Thread(_)) => "thread",
        Some(Value::Vector(_)) => "vector",
        Some(Value::LightUserData(_)) => "light userdata",
        Some(_) => "userdata",
    };
    Err(LuteError::Located(format!(
        "invalid argument #{} to '{function}' ({expected} expected, got {got})",
        index + 1
    )))
}

/// `luaL_checkudata` for a `Duration` at `index`.
fn duration_at(args: &MultiValue, index: usize, function: &str) -> LuteResult<Spec> {
    match args.get(index) {
        Some(Value::UserData(data)) if data.is::<Duration>() => Ok(data.borrow::<Duration>()?.0),
        _ => type_error(args, index, function, "duration"),
    }
}

/// `luaL_checkudata` for an `Instant` at `index`.
fn instant_at(args: &MultiValue, index: usize, function: &str) -> LuteResult<Spec> {
    match args.get(index) {
        Some(Value::UserData(data)) if data.is::<Instant>() => Ok(data.borrow::<Instant>()?.0),
        _ => type_error(args, index, function, "instant"),
    }
}

/// `luaL_checknumber`: a number, or a string Luau reads as one (its own number grammar, so `"0x10"` is 16).
fn number_at(lua: &Lua, args: &MultiValue, index: usize, function: &str) -> LuteResult<f64> {
    match args.get(index) {
        Some(value @ (Value::Number(_) | Value::Integer(_) | Value::String(_))) => {
            match lua.coerce_number(value.clone())? {
                Some(number) => Ok(number),
                None => type_error(args, index, function, "number"),
            }
        }
        _ => type_error(args, index, function, "number"),
    }
}

/// `luaL_checkinteger`: a number truncated to an integer.
#[allow(clippy::cast_possible_truncation)]
fn integer_at(lua: &Lua, args: &MultiValue, index: usize, function: &str) -> LuteResult<i64> {
    number_at(lua, args, index, function).map(|number| number as i64)
}

fn fail<T>(message: &str) -> LuteResult<T> {
    Err(LuteError::Located(message.to_owned()))
}

// ---- what other native modules need of a Duration ----

/// A `Duration` of `sec` seconds and `nsec` nanoseconds, as Lute's `createDurationFromTimespec` makes one (what
/// `@lute/fs`'s `stat` gives for a file's times).
///
/// # Errors
/// Fails when the engine cannot allocate the userdata.
pub fn duration_from_timespec(lua: &Lua, sec: i64, nsec: i32) -> mlua::Result<AnyUserData> {
    lua.create_userdata(Duration(Spec { sec, nsec }))
}

/// A `Duration` of `seconds`, as Lute's `createDurationFromSeconds` makes one.
///
/// # Errors
/// Fails when the engine cannot allocate the userdata.
pub fn duration_from_seconds(lua: &Lua, seconds: f64) -> mlua::Result<AnyUserData> {
    lua.create_userdata(Duration(Spec::from_seconds(seconds)))
}

/// The seconds of `value` when it is a `Duration` (`getSecondsFromTimespec(getTimespecFromDuration(...))`, what
/// `@lute/task`'s `wait` and `delay` read), `None` for anything else.
#[must_use]
pub fn duration_seconds(value: &Value) -> Option<f64> {
    match value {
        Value::UserData(data) => data.borrow::<Duration>().ok().map(|duration| duration.0.seconds()),
        _ => None,
    }
}

// ---- Duration constructors ----

fn new_duration(lua: &Lua, spec: Spec) -> LuteResult<AnyUserData> {
    Ok(lua.create_userdata(Duration(spec))?)
}

/// `duration.create(seconds, subsecnanos)`.
fn create(lua: &Lua, args: &MultiValue) -> LuteResult<AnyUserData> {
    let mut seconds = integer_at(lua, args, 0, "create")?;
    let mut nanoseconds = integer_at(lua, args, 1, "create")?;
    if seconds < 0 || nanoseconds < 0 {
        return fail("duration components cannot be negative");
    }
    if nanoseconds >= NANOS_PER_SECOND {
        seconds = seconds.wrapping_add(nanoseconds / NANOS_PER_SECOND);
        nanoseconds %= NANOS_PER_SECOND;
    }
    #[allow(clippy::cast_possible_truncation)]
    new_duration(lua, Spec { sec: seconds, nsec: nanoseconds as i32 })
}

/// `duration.nanoseconds(n)`.
fn nanoseconds(lua: &Lua, args: &MultiValue) -> LuteResult<AnyUserData> {
    let nanoseconds = integer_at(lua, args, 0, "nanoseconds")?;
    if nanoseconds < 0 {
        return fail("duration cannot be negative");
    }
    new_duration(lua, Spec::from_nanoseconds(nanoseconds))
}

/// `duration.microseconds(n)`: only a count past a second is split, as the C++ does.
fn microseconds(lua: &Lua, args: &MultiValue) -> LuteResult<AnyUserData> {
    let mut micros = number_at(lua, args, 0, "microseconds")?;
    if micros < 0.0 {
        return fail("duration cannot be negative");
    }
    let mut sec = 0_i64;
    if micros > 1e6 {
        #[allow(clippy::cast_possible_truncation)]
        {
            sec = (micros / 1e6) as i64;
        }
        micros %= 1e6;
    }
    #[allow(clippy::cast_possible_truncation)]
    new_duration(lua, Spec { sec, nsec: (micros * 1000.0) as i32 })
}

/// `duration.milliseconds(n)`.
fn milliseconds(lua: &Lua, args: &MultiValue) -> LuteResult<AnyUserData> {
    let millis = number_at(lua, args, 0, "milliseconds")?;
    if millis < 0.0 {
        return fail("duration cannot be negative");
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap)]
    let nanos = (millis * 1e6) as u64 as i64;
    new_duration(lua, Spec::from_nanoseconds(nanos))
}

/// `duration.seconds`, `minutes`, `hours`, `days` and `weeks`: `count` units of `unit` seconds. The larger units
/// refuse a count that would overflow 64-bit seconds (`guard`).
fn scaled(lua: &Lua, args: &MultiValue, name: &str, unit: f64, guard: bool) -> LuteResult<AnyUserData> {
    let count = number_at(lua, args, 0, name)?;
    if count < 0.0 {
        return fail("duration cannot be negative");
    }
    if guard && count > 2f64.powi(63) / unit {
        return fail("duration is too large");
    }
    new_duration(lua, Spec::from_seconds(count * unit))
}

// ---- Duration methods and metamethods ----

fn duration_add(args: &MultiValue) -> LuteResult<Duration> {
    let left = duration_at(args, 0, "Duration__add")?;
    let right = duration_at(args, 1, "Duration__add")?;
    let mut result = Spec { sec: left.sec.wrapping_add(right.sec), nsec: left.nsec + right.nsec };
    if i64::from(result.nsec) >= NANOS_PER_SECOND {
        result.sec = result.sec.wrapping_add(1);
        result.nsec -= 1_000_000_000;
    }
    Ok(Duration(result))
}

fn duration_sub(args: &MultiValue) -> LuteResult<Duration> {
    let left = duration_at(args, 0, "Duration__sub")?;
    let right = duration_at(args, 1, "Duration__sub")?;
    let mut result = Spec { sec: left.sec.wrapping_sub(right.sec), nsec: left.nsec - right.nsec };
    if result.nsec < 0 {
        result.sec = result.sec.wrapping_sub(1);
        result.nsec += 1_000_000_000;
    }
    Ok(Duration(result.clamped()))
}

#[allow(clippy::cast_possible_truncation)]
fn duration_mul(lua: &Lua, args: &MultiValue) -> LuteResult<Duration> {
    let left = duration_at(args, 0, "Duration__mul")?;
    let factor = number_at(lua, args, 1, "Duration__mul")?;
    Ok(Duration(Spec::from_nanoseconds((left.nanoseconds() * factor) as i64).clamped()))
}

#[allow(clippy::cast_possible_truncation)]
fn duration_div(lua: &Lua, args: &MultiValue) -> LuteResult<Duration> {
    let left = duration_at(args, 0, "Duration__div")?;
    let factor = number_at(lua, args, 1, "Duration__div")?;
    Ok(Duration(Spec::from_nanoseconds((left.nanoseconds() / factor) as i64).clamped()))
}

/// A `Duration` method: its name, its debug name and what it reads from the duration.
type Method = (&'static str, &'static str, fn(Spec) -> f64);

/// The table `__index` points at: the read-only methods.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn duration_index(lua: &Lua) -> mlua::Result<Table> {
    let methods: [Method; 11] = [
        ("toNanoseconds", "Duration__toNanoseconds", |s| {
            s.sec.wrapping_mul(NANOS_PER_SECOND) as f64 + f64::from(s.nsec)
        }),
        ("toMicroseconds", "Duration__toMicroseconds", |s| s.sec as f64 * 1e6 + f64::from(s.nsec / 1000)),
        ("toMilliseconds", "Duration__toMilliseconds", |s| {
            s.sec as f64 * 1e3 + f64::from(s.nsec / 1_000_000)
        }),
        ("toSeconds", "Duration__toSeconds", Spec::seconds),
        ("toMinutes", "Duration__toMinutes", |s| s.seconds() / SECONDS_PER_MINUTE),
        ("toHours", "Duration__toHours", |s| s.seconds() / SECONDS_PER_HOUR),
        // `lua_pushinteger` takes an `int`: the quotient is truncated.
        ("toDays", "Duration__toDays", |s| f64::from((s.seconds() / SECONDS_PER_DAY) as i32)),
        ("toWeeks", "Duration__toWeeks", |s| f64::from((s.seconds() / SECONDS_PER_WEEK) as i32)),
        ("subsecnanos", "Duration__subsecnanos", |s| f64::from(s.nsec)),
        ("subsecmicros", "Duration__subsecmicros", |s| f64::from(s.nsec / 1000)),
        ("subsecmillis", "Duration__subsecmillis", |s| f64::from(s.nsec / 1_000_000)),
    ];
    let index = lua.create_table()?;
    for (name, debug_name, read) in methods {
        index.raw_set(
            name,
            function(lua, move |_, args: MultiValue| Ok(read(duration_at(&args, 0, debug_name)?)))?,
        )?;
    }
    index.set_readonly(true);
    Ok(index)
}

/// `time.since(instant)` and `instant:elapsed()`: the seconds since `instant`, in single precision.
fn since(args: &MultiValue, name: &str) -> LuteResult<f64> {
    let instant = instant_at(args, 0, name)?;
    Ok(monotonic().diff(instant))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(code: &str) -> mlua::Result<String> {
        let lua = Lua::new();
        lua.globals().set("time", open(&lua)?)?;
        lua.load(code).eval::<String>()
    }

    #[test]
    fn arithmetic_and_format() -> mlua::Result<()> {
        let text = run(r#"local d = time.duration
            local s = tostring(d.milliseconds(123) + d.nanoseconds(456))
            local c = d.seconds(1) - d.seconds(2)
            return s .. "|" .. tostring(c) .. "|" .. typeof(c) .. "|" .. tostring(d.milliseconds(250) * 2 == d.milliseconds(500))"#)?;
        assert_eq!(text, "0.123000456|0.000000000|duration|true");
        Ok(())
    }

    #[test]
    fn a_negative_count_is_refused_with_a_string() -> mlua::Result<()> {
        let text = run("local ok, e = pcall(time.duration.seconds, -1) return type(e) .. ':' .. e")?;
        assert_eq!(text, "string:duration cannot be negative");
        Ok(())
    }

    #[test]
    fn a_wrong_argument_is_worded_as_lute_words_it() -> mlua::Result<()> {
        let text = run("local ok, e = pcall(function() return time.duration.seconds(1) + 1 end) return e")?;
        assert!(
            text.ends_with("invalid argument #2 to 'Duration__add' (duration expected, got number)"),
            "{text}"
        );
        Ok(())
    }

    /// `luaL_checknumber` reads a string with Luau's own number grammar: hexadecimal, blanks around it.
    #[test]
    fn a_number_in_a_string_is_read_as_luau_reads_it() -> mlua::Result<()> {
        let text = run(r#"local d = time.duration
            return tostring(d.seconds("0x10"):toSeconds()) .. "|" .. tostring(d.create(" 2 ", "0x1"):toNanoseconds())
                .. "|" .. tostring((d.seconds(1) * "0x2"):toSeconds())
                .. "|" .. tostring(select(2, pcall(d.seconds, "ten")))"#)?;
        assert_eq!(text, "16|2000000001|2|invalid argument #1 to 'seconds' (number expected, got string)");
        Ok(())
    }

    #[test]
    fn every_constructor_and_reading_works() -> mlua::Result<()> {
        let text = run(r#"local d = time.duration
            local parts = {}
            local function add(x) parts[#parts + 1] = tostring(x) end
            add(d.create(1, 1500000000))
            add(d.nanoseconds(1500000000))
            add(d.microseconds(2500000))
            add(d.microseconds(5))
            add(d.milliseconds(1500))
            add(d.seconds("2"))
            add(d.minutes(2))
            add(d.hours(1))
            add(d.days(1))
            add(d.weeks(1))
            local x = d.create(90061, 123456789)
            add(x:toNanoseconds())
            add(x:toMicroseconds())
            add(x:toMilliseconds())
            add(x:toSeconds())
            add(x:toMinutes())
            add(x:toHours())
            add(x:toDays())
            add(x:toWeeks())
            add(x:subsecnanos())
            add(x:subsecmicros())
            add(x:subsecmillis())
            add(x / 2)
            add(x * 0)
            add(d.seconds(1) < d.seconds(2))
            add(d.seconds(2) <= d.seconds(2))
            add(d.seconds(2) <= d.seconds(1))
            add(d.seconds(1) == d.seconds(2))
            add(d.milliseconds(1500) + d.milliseconds(700))
            add(d.milliseconds(1500) - d.milliseconds(700))
            return table.concat(parts, "|")"#)?;
        assert_eq!(
            text,
            "2.500000000|1.500000000|2.500000000|0.000005000|1.500000000|2.000000000|120.000000000|3600.000000000|\
             86400.000000000|604800.000000000|90061123456789|90061123456|90061123|90061.123456789|1501.0187242798168|\
             25.016978737996947|1|0|123456789|123456|123|45030.561728394|0.000000000|true|true|false|false|2.200000000|0.800000000"
                .replace('\n', "")
        );
        Ok(())
    }

    #[test]
    fn a_bad_argument_names_what_was_given() -> mlua::Result<()> {
        let cases = [
            ("time.duration.create(-1, 0)", "duration components cannot be negative"),
            ("time.duration.nanoseconds(-1)", "duration cannot be negative"),
            ("time.duration.microseconds(-1)", "duration cannot be negative"),
            ("time.duration.milliseconds(-1)", "duration cannot be negative"),
            ("time.duration.hours(1e300)", "duration is too large"),
            ("time.duration.seconds('x')", "invalid argument #1 to 'seconds' (number expected, got string)"),
            ("time.duration.seconds()", "invalid argument #1 to 'seconds' (number expected, got no value)"),
            ("time.duration.seconds(nil)", "invalid argument #1 to 'seconds' (number expected, got nil)"),
            (
                "time.duration.seconds(true)",
                "invalid argument #1 to 'seconds' (number expected, got boolean)",
            ),
            ("time.duration.seconds({})", "invalid argument #1 to 'seconds' (number expected, got table)"),
            (
                "time.duration.seconds(print)",
                "invalid argument #1 to 'seconds' (number expected, got function)",
            ),
            (
                "time.duration.seconds(coroutine.create(print))",
                "invalid argument #1 to 'seconds' (number expected, got thread)",
            ),
            (
                "time.duration.seconds(vector.create(1, 2, 3))",
                "invalid argument #1 to 'seconds' (number expected, got vector)",
            ),
            (
                "time.duration.seconds(time.now())",
                "invalid argument #1 to 'seconds' (number expected, got userdata)",
            ),
            ("time.since(1)", "invalid argument #1 to 'since' (instant expected, got number)"),
            (
                "time.now() - time.duration.seconds(1)",
                "invalid argument #2 to 'Instant__sub' (instant expected, got userdata)",
            ),
        ];
        for (call, message) in cases {
            let text = run(&format!(
                "local ok, e = pcall(function() return {call} end) return type(e) .. ':' .. tostring(e)"
            ))?;
            assert!(text.starts_with("string:") && text.ends_with(message), "{call}: {text}");
        }
        Ok(())
    }

    #[test]
    fn instants_subtract_compare_and_report_their_age() -> mlua::Result<()> {
        let text = run("local a = time.now() local b = time.now()
            local gap = b - a
            return table.concat({
                tostring(typeof(gap)), tostring(a <= b), tostring(a < b or a == b), tostring(a:elapsed() >= 0),
            }, '|')")?;
        assert_eq!(text, "duration|true|true|true");
        Ok(())
    }

    /// `diffTimespecs` borrows a second when the nanoseconds of the right side are the larger.
    #[test]
    fn a_difference_borrows_from_the_seconds() {
        let later = Spec { sec: 3, nsec: 100_000_000 };
        let earlier = Spec { sec: 1, nsec: 600_000_000 };
        assert!((later.diff(earlier) - 1.5).abs() < 1e-6);
        assert!((earlier.diff(later) + 1.5).abs() < 1e-6);
    }

    #[test]
    fn instants_order() -> mlua::Result<()> {
        let text = run(
            "local a = time.now() local b = time.now() return tostring(a <= b and typeof(a) == 'instant' and time.since(a) >= 0)",
        )?;
        assert_eq!(text, "true");
        Ok(())
    }
}
