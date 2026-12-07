//! Unit tests of `lib.rs`: the arithmetic of a timespec, and each constructor, reading, operator and refusal variant by
//! variant. The features run the module as a script author does; each expected value here is what the pinned Lute v1.0.0
//! prints for the same Luau (checked on macOS and in Lute's Linux image).

use super::{Duration, Instant, Spec, duration_from_timespec, duration_seconds, monotonic, open};
use neoc_vm_core::mlua::{self, Lua, Value};

/// A Lua state with the module as the global `time`.
fn lua() -> Lua {
    let lua = Lua::new();
    lua.globals().set("time", open(&lua).unwrap()).unwrap();
    lua
}

fn run(code: &str) -> mlua::Result<String> {
    lua().load(code).eval::<String>()
}

/// The `Instant`s `first` and `second`, as the globals of that name, at the exact values a test needs (the clock gives
/// no two instants of known values).
fn with_instants(first: Spec, second: Spec, code: &str) -> mlua::Result<String> {
    let lua = lua();
    lua.globals().set("first", lua.create_userdata(Instant(first))?)?;
    lua.globals().set("second", lua.create_userdata(Instant(second))?)?;
    lua.load(code).eval::<String>()
}

// ---- Luau checked against the pinned Lute ----

const CONSTRUCTORS: &str = r#"
local d = time.duration
local parts = {}
local function add(x)
	parts[#parts + 1] = tostring(x)
end
add(d.create(0, 0))
add(d.create(5, 999999999))
add(d.create(5, 1000000000))
add(d.create(0, 2000000000))
add(d.nanoseconds(0))
add(d.nanoseconds(999999999))
add(d.nanoseconds(1000000000))
add(d.microseconds(0))
add(d.microseconds(1000000.5))
add(d.microseconds(999999.9))
add(d.milliseconds(0))
add(d.milliseconds(0.000001))
add(d.milliseconds(0.0000001))
add(d.milliseconds(2000.5))
add(d.seconds(-0.0))
add(d.seconds(0.000000001))
add(d.minutes(0.5))
add(d.hours(1.25))
add(d.days(0.5))
add(d.weeks(1.5))
return table.concat(parts, "|")
"#;

const LIMITS: &str = r#"
local d = time.duration
local limits = {}
for _, name in { "hours", "days", "weeks" } do
	local unit = ({ hours = 3600, days = 86400, weeks = 604800 })[name]
	local limit = 2 ^ 63 / unit
	limits[#limits + 1] = tostring((pcall(d[name], limit)))
	limits[#limits + 1] = tostring((pcall(d[name], limit * 1.0000001)))
end
return table.concat(limits, "|")
"#;

const READINGS: &str = r#"
local d = time.duration
local r = {}
local function check(x)
	r[#r + 1] = tostring(x)
end
check(d.create(86399, 0):toDays())
check(d.create(86400, 0):toDays())
check(d.create(604799, 0):toWeeks())
check(d.create(604800, 0):toWeeks())
check(d.create(0, 5):toNanoseconds())
check(d.create(0, 1999):toMicroseconds())
check(d.create(0, 1999999):toMilliseconds())
check(d.create(1, 999999999):toMilliseconds())
check(d.create(1, 999999999):toMicroseconds())
check(d.create(0, 0):toDays())
check(d.create(1, 500000000):toSeconds())
check(d.create(30, 0):toMinutes())
check(d.create(5400, 0):toHours())
return table.concat(r, "|")
"#;

const OPERATORS: &str = r#"
local d = time.duration
local o = {}
local function op(x)
	o[#o + 1] = tostring(x)
end
op(d.create(0, 500000000) + d.create(0, 500000000))
op(d.create(0, 999999999) + d.create(0, 1))
op(d.create(1, 1) + d.create(2, 2))
op(d.create(2, 100) - d.create(1, 200))
op(d.create(1, 0) - d.create(0, 1))
op(d.create(1, 5) - d.create(1, 5))
op(d.create(3, 5) - d.create(1, 2))
op(d.create(1, 500000000) * 1.5)
op(d.create(10, 0) / 4)
op(d.create(0, 7) * 2)
op(d.create(0, 7) / 2)
op(d.create(0, 0) * 5)
op(d.create(2, 0) / 0.5)
return table.concat(o, "|")
"#;

const COMPARISONS: &str = r#"
local d = time.duration
local c = {}
local function cmp(x)
	c[#c + 1] = tostring(x)
end
local a, b = d.create(1, 5), d.create(1, 6)
cmp(a == a)
cmp(a == d.create(1, 5))
cmp(a == b)
cmp(a == d.create(2, 5))
cmp(a < b)
cmp(b < a)
cmp(a < a)
cmp(a < d.create(2, 0))
cmp(d.create(2, 0) < a)
cmp(a <= a)
cmp(a <= b)
cmp(b <= a)
cmp(a <= d.create(2, 0))
cmp(d.create(2, 0) <= a)
cmp(a > b)
cmp(a >= a)
return table.concat(c, "|")
"#;

// ---- the arithmetic of a timespec ----

#[test]
fn seconds_are_truncated_and_the_fraction_is_nanoseconds() {
    let spec = Spec::from_seconds(2.75);
    assert_eq!((spec.sec, spec.nsec), (2, 750_000_000));
    let spec = Spec::from_seconds(0.000_000_002);
    assert_eq!((spec.sec, spec.nsec), (0, 2));
    let spec = Spec::from_seconds(-1.5);
    assert_eq!((spec.sec, spec.nsec), (-1, -500_000_000));
}

#[test]
fn nanoseconds_are_split_at_a_second() {
    let spec = Spec::from_nanoseconds(1_500_000_001);
    assert_eq!((spec.sec, spec.nsec), (1, 500_000_001));
    let spec = Spec::from_nanoseconds(999_999_999);
    assert_eq!((spec.sec, spec.nsec), (0, 999_999_999));
    let spec = Spec::from_nanoseconds(1_000_000_000);
    assert_eq!((spec.sec, spec.nsec), (1, 0));
}

#[test]
fn a_timespec_reads_as_seconds_and_as_nanoseconds() {
    let spec = Spec { sec: 1, nsec: 5 };
    assert!((spec.seconds() - 1.000_000_005).abs() < 1e-12);
    assert!((spec.nanoseconds() - 1_000_000_005.0).abs() < f64::EPSILON);
}

/// `getNanosecondsFromTimespec` is a `uint64_t`: a span whose nanoseconds overflow wraps, as the C++ does, where a
/// negative total becomes a huge unsigned one.
#[test]
fn nanoseconds_wrap_as_an_unsigned_count() {
    let wrapped = Spec { sec: i64::MAX, nsec: 0 }.nanoseconds();
    assert!((wrapped - 18_446_744_072_709_551_616.0).abs() < 1e5, "{wrapped}");
    assert!((Spec { sec: -1, nsec: 0 }.nanoseconds() - 18_446_744_072_709_551_616.0).abs() < 1e5);
}

#[test]
fn each_part_is_raised_to_zero_on_its_own() {
    let spec = Spec { sec: -2, nsec: 5 }.clamped();
    assert_eq!((spec.sec, spec.nsec), (0, 5));
    let spec = Spec { sec: 2, nsec: -5 }.clamped();
    assert_eq!((spec.sec, spec.nsec), (2, 0));
    let spec = Spec { sec: 2, nsec: 5 }.clamped();
    assert_eq!((spec.sec, spec.nsec), (2, 5));
}

#[test]
fn timespecs_order_by_seconds_then_nanoseconds() {
    let one_five = Spec { sec: 1, nsec: 5 };
    let one_six = Spec { sec: 1, nsec: 6 };
    let two = Spec { sec: 2, nsec: 0 };
    assert!(one_five.lt(one_six) && one_five.lt(two) && one_five.le(one_six) && one_five.le(two));
    assert!(!one_six.lt(one_five) && !two.lt(one_five) && !one_six.le(one_five) && !two.le(one_five));
    let same = Spec { sec: 1, nsec: 5 };
    assert!(!one_five.lt(same) && one_five.le(same));
    assert!(one_five == Spec { sec: 1, nsec: 5 } && one_five != one_six && one_five != two);
}

/// `diffTimespecs` borrows a second when the nanoseconds of the right side are the larger.
#[test]
fn a_difference_borrows_from_the_seconds() {
    let later = Spec { sec: 3, nsec: 100_000_000 };
    let earlier = Spec { sec: 1, nsec: 600_000_000 };
    assert!((later.diff(earlier) - 1.5).abs() < 1e-6);
    assert!((earlier.diff(later) + 1.5).abs() < 1e-6);
    assert!((Spec { sec: 2, nsec: 5 }.diff(Spec { sec: 1, nsec: 3 }) - 1.0).abs() < 1e-6);
}

/// The difference is held in a `float_t`, a single-precision number: a nanosecond past twenty million seconds is lost.
#[test]
fn a_difference_is_single_precision() {
    assert_eq!(Spec { sec: 20_000_000, nsec: 1 }.diff(Spec { sec: 0, nsec: 0 }), 20_000_000.0);
    assert_eq!(Spec { sec: 100_000, nsec: 1 }.diff(Spec { sec: 100_000, nsec: 0 }), f64::from(1e-9_f32));
}

// ---- constructors ----

#[test]
fn constructors_split_carry_and_truncate_as_the_c_plus_plus_does() -> mlua::Result<()> {
    let text = run(CONSTRUCTORS)?;
    assert_eq!(
        text,
        "0.000000000|5.999999999|6.000000000|2.000000000|0.000000000|0.999999999|1.000000000|0.000000000|\
         1.000000500|0.999999900|0.000000000|0.000000001|0.000000000|2.000500000|0.000000000|0.000000001|\
         30.000000000|4500.000000000|43200.000000000|907200.000000000"
    );
    Ok(())
}

/// A count of hours, days or weeks is refused only past `2^63` seconds; seconds and minutes have no limit of their own.
#[test]
fn the_larger_units_are_refused_past_the_largest_count_of_seconds() -> mlua::Result<()> {
    let text = run(LIMITS)?;
    assert_eq!(text, "true|false|true|false|true|false");
    Ok(())
}

#[test]
fn a_count_of_microseconds_is_not_carried_at_exactly_a_second() -> mlua::Result<()> {
    // Lute's bug (`.issues/lute/duration-microseconds-of-a-second-is-not-carried.md`), kept: one second of them stays in the
    // nanoseconds part.
    let text = run("return tostring(time.duration.microseconds(1000000))")?;
    assert_eq!(text, "0.1000000000");
    Ok(())
}

/// Lute reads these two with `luaL_checkinteger`, 32 bits wide (`.issues/lute/duration-create-and-nanoseconds-take-a-32-bit-integer.md`);
/// neoc takes the whole count.
#[test]
fn create_and_nanoseconds_take_a_count_past_32_bits() -> mlua::Result<()> {
    let text = run("local d = time.duration
        return tostring(d.nanoseconds(3e9)) .. '|' .. tostring(d.create(3e9, 0)) .. '|' .. tostring(d.create(1, 3e9))")?;
    assert_eq!(text, "3.000000000|3000000000.000000000|4.000000000");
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
fn every_failure_of_a_constructor_is_a_plain_string_worded_as_lute_words_it() -> mlua::Result<()> {
    let cases = [
        ("time.duration.create(-1, 0)", "duration components cannot be negative"),
        ("time.duration.create(0, -1)", "duration components cannot be negative"),
        ("time.duration.nanoseconds(-1)", "duration cannot be negative"),
        ("time.duration.microseconds(-1)", "duration cannot be negative"),
        ("time.duration.milliseconds(-1)", "duration cannot be negative"),
        ("time.duration.seconds(-1)", "duration cannot be negative"),
        ("time.duration.minutes(-1)", "duration cannot be negative"),
        ("time.duration.hours(-1)", "duration cannot be negative"),
        ("time.duration.days(-1)", "duration cannot be negative"),
        ("time.duration.weeks(-1)", "duration cannot be negative"),
        ("time.duration.hours(1e300)", "duration is too large"),
        ("time.duration.days(1e300)", "duration is too large"),
        ("time.duration.weeks(1e300)", "duration is too large"),
        ("time.duration.create(1)", "missing argument #2 to 'create' (number expected)"),
        ("time.duration.create()", "missing argument #1 to 'create' (number expected)"),
        ("time.duration.create('x', 1)", "invalid argument #1 to 'create' (number expected, got string)"),
        ("time.duration.seconds()", "missing argument #1 to 'seconds' (number expected)"),
        ("time.duration.seconds(nil)", "invalid argument #1 to 'seconds' (number expected, got nil)"),
        ("time.duration.seconds(true)", "invalid argument #1 to 'seconds' (number expected, got boolean)"),
        ("time.duration.seconds({})", "invalid argument #1 to 'seconds' (number expected, got table)"),
        ("time.duration.seconds(print)", "invalid argument #1 to 'seconds' (number expected, got function)"),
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
            "invalid argument #1 to 'seconds' (number expected, got instant)",
        ),
        (
            "time.duration.seconds(time.duration.seconds(1))",
            "invalid argument #1 to 'seconds' (number expected, got duration)",
        ),
        ("time.since(1)", "invalid argument #1 to 'since' (instant expected, got number)"),
        ("time.since()", "missing argument #1 to 'since' (instant expected)"),
        (
            "time.since(time.duration.seconds(1))",
            "invalid argument #1 to 'since' (instant expected, got duration)",
        ),
    ];
    for (call, message) in cases {
        let text = run(&format!(
            "local ok, e = pcall(function() return {call} end) return type(e) .. ':' .. tostring(e)"
        ))?;
        assert!(text.starts_with("string:") && text.ends_with(message), "{call}: {text}");
    }
    // A failure raised directly by the function that `pcall` calls has no calling line to name.
    let text = run("local ok, e = pcall(time.duration.seconds, -1) return type(e) .. ':' .. e")?;
    assert_eq!(text, "string:duration cannot be negative");
    Ok(())
}

// ---- readings, operators and comparisons ----

#[test]
fn every_reading_truncates_or_keeps_a_fraction_as_the_c_plus_plus_does() -> mlua::Result<()> {
    let text = run(r#"local d = time.duration
        local x = d.create(90061, 123456789)
        local parts = {}
        local function add(v) parts[#parts + 1] = tostring(v) end
        add(x:toNanoseconds()) add(x:toMicroseconds()) add(x:toMilliseconds()) add(x:toSeconds())
        add(x:toMinutes()) add(x:toHours()) add(x:toDays()) add(x:toWeeks())
        add(x:subsecnanos()) add(x:subsecmicros()) add(x:subsecmillis())
        return table.concat(parts, "|")"#)?;
    assert_eq!(
        text,
        "90061123456789|90061123456|90061123|90061.123456789|1501.0187242798168|25.016978737996947|1|0|\
         123456789|123456|123"
    );
    let text = run(READINGS)?;
    assert_eq!(text, "0|1|0|1|5|1|1|1999|1999999|0|1.5|0.5|1.5");
    Ok(())
}

#[test]
fn operators_carry_borrow_scale_and_raise_to_zero() -> mlua::Result<()> {
    let text = run(OPERATORS)?;
    assert_eq!(
        text,
        "1.000000000|1.000000000|3.000000003|0.999999900|0.999999999|0.000000000|2.000000003|2.250000000|2.500000000|\
         0.000000014|0.000000003|0.000000000|4.000000000"
    );
    Ok(())
}

#[test]
fn durations_compare_by_seconds_then_nanoseconds() -> mlua::Result<()> {
    let text = run(COMPARISONS)?;
    assert_eq!(
        text,
        "true|true|false|false|true|false|false|true|false|true|true|false|true|false|false|true"
    );
    Ok(())
}

#[test]
fn a_duration_prints_whole_seconds_and_nine_digits() -> mlua::Result<()> {
    let text = run("local d = time.duration
        return tostring(d.create(7, 5)) .. '|' .. tostring(d.create(2000000000, 123456789))")?;
    assert_eq!(text, "7.000000005|2000000000.123456789");
    Ok(())
}

#[test]
fn a_wrong_operand_is_worded_as_lute_words_it() -> mlua::Result<()> {
    let cases = [
        (
            "time.duration.seconds(1) + 1",
            "invalid argument #2 to 'Duration__add' (duration expected, got number)",
        ),
        (
            "1 + time.duration.seconds(1)",
            "invalid argument #1 to 'Duration__add' (duration expected, got number)",
        ),
        (
            "time.duration.seconds(1) + time.now()",
            "invalid argument #2 to 'Duration__add' (duration expected, got instant)",
        ),
        (
            "time.duration.seconds(1) - 1",
            "invalid argument #2 to 'Duration__sub' (duration expected, got number)",
        ),
        (
            "time.duration.seconds(1) * time.duration.seconds(1)",
            "invalid argument #2 to 'Duration__mul' (number expected, got duration)",
        ),
        (
            "2 * time.duration.seconds(1)",
            "invalid argument #1 to 'Duration__mul' (duration expected, got number)",
        ),
        (
            "time.duration.seconds(1) / 'x'",
            "invalid argument #2 to 'Duration__div' (number expected, got string)",
        ),
        ("time.duration.seconds(1) < 1", "attempt to compare duration < number"),
        ("time.duration.seconds(1) <= 1", "attempt to compare duration <= number"),
        ("time.duration.seconds(1) < time.now()", "attempt to compare duration < instant"),
        (
            "time.duration.seconds(1).toSeconds(1)",
            "invalid argument #1 to 'Duration__toSeconds' (duration expected, got number)",
        ),
        (
            "time.duration.seconds(1).toNanoseconds()",
            "missing argument #1 to 'Duration__toNanoseconds' (duration expected)",
        ),
        (
            "time.duration.seconds(1).toDays(time.now())",
            "invalid argument #1 to 'Duration__toDays' (duration expected, got instant)",
        ),
    ];
    for (call, message) in cases {
        let text = run(&format!("local ok, e = pcall(function() return {call} end) return tostring(e)"))?;
        assert!(text.ends_with(message), "{call}: {text}");
    }
    Ok(())
}

#[test]
fn a_duration_cannot_be_written_and_equals_nothing_else() -> mlua::Result<()> {
    let text = run("local x = time.duration.seconds(1)
        local ok, e = pcall(function() x.foo = 1 end)
        return tostring(ok) .. '|' .. e .. '|' .. tostring(x == 1) .. '|' .. tostring(x.nothing)")?;
    assert!(
        text.starts_with("false|") && text.ends_with("attempt to index duration with 'foo'|false|nil"),
        "{text}"
    );
    Ok(())
}

// ---- instants ----

#[test]
fn instants_compare_by_seconds_then_nanoseconds() -> mlua::Result<()> {
    let first = Spec { sec: 1, nsec: 5 };
    let second = Spec { sec: 1, nsec: 6 };
    let text = with_instants(
        first,
        second,
        "local a, b = first, second
        local parts = {}
        local function add(v) parts[#parts + 1] = tostring(v) end
        add(a == a) add(a == b) add(a < b) add(b < a) add(a < a) add(a <= b) add(b <= a) add(a <= a) add(a > b) add(b >= a)
        return table.concat(parts, '|')",
    )?;
    assert_eq!(text, "true|false|true|false|false|true|false|true|false|true");
    // Two distinct userdata of the same time are equal through `__eq`, not through identity.
    let same = Spec { sec: 4, nsec: 2 };
    let text = with_instants(
        same,
        same,
        "return tostring(first == second) .. '|' .. tostring(rawequal(first, second))",
    )?;
    assert_eq!(text, "true|false");
    let text = with_instants(
        Spec { sec: 1, nsec: 9 },
        Spec { sec: 2, nsec: 0 },
        "return tostring(first < second) .. '|' .. tostring(second < first) .. '|' .. tostring(first <= second) .. '|' .. tostring(second <= first)",
    )?;
    assert_eq!(text, "true|false|true|false");
    Ok(())
}

#[test]
fn the_difference_of_two_instants_is_a_duration() -> mlua::Result<()> {
    let later = Spec { sec: 3, nsec: 100_000_000 };
    let earlier = Spec { sec: 1, nsec: 600_000_000 };
    let text = with_instants(
        later,
        earlier,
        "return typeof(first - second) .. '|' .. tostring(first - second) .. '|' .. tostring((first - second):toSeconds())",
    )?;
    assert_eq!(text, "duration|1.500000000|1.5");
    // The earlier minus the later is a negative span, which is no value of the duration's own kind but prints as C does.
    let text = with_instants(later, earlier, "return tostring(second - first)")?;
    assert_eq!(text, "-1.-500000000");
    Ok(())
}

#[test]
fn an_instant_reports_its_age_in_single_precision() -> mlua::Result<()> {
    let text = with_instants(
        Spec { sec: 0, nsec: 0 },
        Spec { sec: i64::MAX / 4, nsec: 0 },
        "return tostring(time.since(first) >= 0) .. '|' .. tostring(first:elapsed() >= 0) .. '|' .. tostring(time.since(second) < 0)
            .. '|' .. tostring(second:elapsed() < 0) .. '|' .. typeof(time.since(first))",
    )?;
    assert_eq!(text, "true|true|true|true|number");
    Ok(())
}

#[test]
fn a_new_instant_is_no_earlier_than_the_last() -> mlua::Result<()> {
    let text = run("local a = time.now() local b = time.now()
        return table.concat({
            typeof(a), typeof(b - a), tostring(a <= b), tostring(b >= a), tostring(a:elapsed() >= 0),
            tostring(time.since(a) >= 0), tostring((b - a):toSeconds() >= 0),
        }, '|')")?;
    assert_eq!(text, "instant|duration|true|true|true|true|true");
    let (first, second) = (monotonic(), monotonic());
    assert!(!second.lt(first));
    Ok(())
}

#[test]
fn an_instant_is_refused_in_lutes_words() -> mlua::Result<()> {
    let cases = [
        (
            "time.now() - time.duration.seconds(1)",
            "invalid argument #2 to 'Instant__sub' (instant expected, got duration)",
        ),
        ("time.now() - 1", "invalid argument #2 to 'Instant__sub' (instant expected, got number)"),
        ("1 - time.now()", "invalid argument #1 to 'Instant__sub' (instant expected, got number)"),
        (
            "time.now() + time.duration.seconds(1)",
            "invalid argument #1 to 'Duration__add' (duration expected, got instant)",
        ),
        ("time.now() < 1", "attempt to compare instant < number"),
        ("time.now() <= time.duration.seconds(1)", "attempt to compare instant <= duration"),
        ("time.now().elapsed(1)", "invalid argument #1 to 'Instant__elapsed' (instant expected, got number)"),
        ("time.now().elapsed()", "missing argument #1 to 'Instant__elapsed' (instant expected)"),
    ];
    for (call, message) in cases {
        let text = run(&format!("local ok, e = pcall(function() return {call} end) return tostring(e)"))?;
        assert!(text.ends_with(message), "{call}: {text}");
    }
    Ok(())
}

#[test]
fn an_instant_cannot_be_written() -> mlua::Result<()> {
    let text = run("local x = time.now()
        local ok, e = pcall(function() x.foo = 1 end)
        return tostring(ok) .. '|' .. e .. '|' .. tostring(x.foo) .. '|' .. tostring(x.elapsed == time.now().elapsed)")?;
    assert!(
        text.starts_with("false|") && text.ends_with("attempt to index instant with 'foo'|nil|true"),
        "{text}"
    );
    Ok(())
}

// ---- the module's table ----

#[test]
fn the_table_is_read_only_but_the_constructors_are_not() -> mlua::Result<()> {
    let text = run("local ok, e = pcall(function() time.extra = 1 end)
        time.duration.extra = 1
        return tostring(ok) .. '|' .. e .. '|' .. tostring(time.duration.extra)")?;
    assert!(text.starts_with("false|") && text.ends_with("attempt to modify a readonly table|1"), "{text}");
    Ok(())
}

// ---- what the other native modules take of a Duration ----

#[test]
fn a_file_time_is_a_duration_of_seconds_and_nanoseconds() -> mlua::Result<()> {
    let lua = lua();
    lua.globals().set("stamp", duration_from_timespec(&lua, 1_700_000_000, 123_000_000)?)?;
    let text = lua
        .load("return typeof(stamp) .. '|' .. tostring(stamp) .. '|' .. tostring(stamp:toMilliseconds())")
        .eval::<String>()?;
    assert_eq!(text, "duration|1700000000.123000000|1700000000123");
    Ok(())
}

#[test]
fn the_seconds_of_a_value_are_those_of_a_duration_alone() -> mlua::Result<()> {
    let lua = lua();
    let duration = lua.create_userdata(Duration(Spec { sec: 2, nsec: 500_000_000 }))?;
    assert_eq!(duration_seconds(&Value::UserData(duration)), Some(2.5));
    let instant = lua.create_userdata(Instant(Spec { sec: 2, nsec: 0 }))?;
    assert_eq!(duration_seconds(&Value::UserData(instant)), None);
    assert_eq!(duration_seconds(&Value::Number(2.0)), None);
    assert_eq!(duration_seconds(&Value::Nil), None);
    Ok(())
}
