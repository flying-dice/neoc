--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/time")`.

--- A length of time, from nanoseconds up to about 584 years. `tostring` gives the text `parse` reads
--- (`1h30m`, `1.5s`, `500ms`).
export type Duration = {
	--- Whole seconds.
	as_secs: (self: Duration) -> number,
	--- Total milliseconds, saturating at 2^53.
	as_millis: (self: Duration) -> number,
	--- Total microseconds, saturating at 2^53.
	as_micros: (self: Duration) -> number,
	--- Total nanoseconds, saturating at 2^53.
	as_nanos: (self: Duration) -> number,
	--- Total seconds, fractions included.
	as_secs_f64: (self: Duration) -> number,
	--- Whether the duration is exactly zero.
	is_zero: (self: Duration) -> boolean,
	--- This and `other` together; the longest a duration can be if they overflow.
	plus: (self: Duration, other: Duration) -> Duration,
	--- This less `other`; zero when `other` is longer.
	---
	--- ```luau
	--- local short, long = time.Duration.from_millis(100), time.Duration.from_millis(500)
	--- assert(short:minus(long):is_zero())
	--- ```
	minus: (self: Duration, other: Duration) -> Duration,
	--- This many times over: `factor` is not negative and not infinite.
	times: (self: Duration, factor: number) -> (Duration?, TimeError?),
	--- This split into `divisor` parts: `divisor` is not zero, negative or infinite.
	---
	--- ```luau
	--- assert(time.Duration.from_secs(2):divided_by(4):as_millis() == 500)
	--- ```
	divided_by: (self: Duration, divisor: number) -> (Duration?, TimeError?),
	--- How this orders against `other`.
	compare: (self: Duration, other: Duration) -> Order,
}

--- The statics of `Duration`.
export type DurationStatics = {
	--- A duration of no time.
	---
	--- ```luau
	--- assert(time.Duration.zero():is_zero())
	--- ```
	zero: () -> Duration,
	--- `secs` whole seconds.
	---
	--- ```luau
	--- assert(time.Duration.from_secs(2):as_millis() == 2000)
	--- ```
	from_secs: (secs: number) -> Duration,
	--- `millis` milliseconds.
	from_millis: (millis: number) -> Duration,
	--- `micros` microseconds.
	from_micros: (micros: number) -> Duration,
	--- `nanos` nanoseconds.
	from_nanos: (nanos: number) -> Duration,
	--- `secs` seconds, fractions included.
	---
	--- ```luau
	--- local d = assert(time.Duration.from_secs_f64(1.5))
	--- assert(d:as_millis() == 1500)
	--- local _, err = time.Duration.from_secs_f64(-1)
	--- assert(err ~= nil and err.kind == "out_of_range")
	--- ```
	from_secs_f64: (secs: number) -> (Duration?, TimeError?),
	--- A duration written as `<number><unit>` segments: `1h30m`, `1.5s`, `500ms`, `250us`. The units are `ns`,
	--- `us` (or `µs`), `ms`, `s`, `m`, `h`; `0` alone is zero.
	---
	--- ```luau
	--- local d = assert(time.Duration.parse("1m30s"))
	--- assert(d:as_secs() == 90 and tostring(d) == "1m30s")
	--- local _, err = time.Duration.parse("5")
	--- assert(err ~= nil and err.kind == "missing_unit")
	--- ```
	parse: (text: string) -> (Duration?, ParseError?),
}

--- A point on the monotonic clock. Its value means nothing alone: take the difference of two.
export type Instant = {
	--- How long ago this instant was taken.
	elapsed: (self: Instant) -> Duration,
	--- This less `other`; zero when `other` is later.
	duration_since: (self: Instant, other: Instant) -> Duration,
	--- The instant `by` later.
	---
	--- ```luau
	--- local t0 = time.now()
	--- local later = assert(t0:plus(time.Duration.from_millis(250)))
	--- assert(later:duration_since(t0):as_millis() == 250)
	--- ```
	plus: (self: Instant, by: Duration) -> (Instant?, TimeError?),
	--- The instant `by` earlier.
	minus: (self: Instant, by: Duration) -> (Instant?, TimeError?),
	--- How this orders against `other`.
	compare: (self: Instant, other: Instant) -> Order,
}

--- The statics of `Instant`.
export type InstantStatics = {
	--- The current point on the clock.
	---
	--- ```luau
	--- local started = time.Instant.now()
	--- assert(started:elapsed():as_secs() < 5)
	--- ```
	now: () -> Instant,
}

--- How two values order.
--- - `less`: The first is before the second.
--- - `equal`: They are the same.
--- - `greater`: The first is after the second.
export type Order = "less" | "equal" | "greater"

--- The kinds of `ParseError`.
export type ParseErrorKind = "empty" | "expected_number" | "invalid_number" | "missing_unit" | "unknown_unit" | "negative" | "overflow"

--- Why text is not a duration.
export type ParseError =
	--- There is nothing to read.
	{ kind: "empty", message: string, op: string }
	--- A number was expected where the text has something else.
	| { kind: "expected_number", at: string, message: string, op: string }
	--- A number is not one (`1.2.3`).
	| { kind: "invalid_number", text: string, message: string, op: string }
	--- A number has no unit after it.
	| { kind: "missing_unit", number: string, message: string, op: string }
	--- A unit is not `ns`, `us`, `µs`, `ms`, `s`, `m` or `h`.
	| { kind: "unknown_unit", unit: string, message: string, op: string }
	--- A duration is not negative.
	| { kind: "negative", message: string, op: string }
	--- The duration is longer than about 584 years.
	| { kind: "overflow", message: string, op: string }

--- The kinds of `TimeError`.
export type TimeErrorKind = "out_of_range" | "invalid_factor" | "division_by_zero" | "instant_overflow"

--- Why a duration or an instant could not be made.
export type TimeError =
	--- The seconds are negative, not a number, or too many for a duration.
	{ kind: "out_of_range", message: string, op: string }
	--- The factor of a product is negative or not finite, or the product is too long for a duration.
	| { kind: "invalid_factor", message: string, op: string }
	--- A duration was divided by zero.
	| { kind: "division_by_zero", message: string, op: string }
	--- The instant would be past the end of the clock, or before its start.
	| { kind: "instant_overflow", message: string, op: string }

local time: {
	Duration: DurationStatics,
	Instant: InstantStatics,
	--- The current point on the clock (the same as `Instant.now()`).
	now: () -> Instant,
	--- Nanoseconds on the monotonic clock since a fixed point early in the process, as a plain number: the cheapest
	--- way to time a loop, since it makes no `Instant`. Only differences mean anything. Whole nanoseconds, exact for
	--- 104 days of process life (2^53 ns), where it saturates.
	---
	--- ```luau
	--- local start = time.monotonic_ns()
	--- local sum = 0
	--- for i = 1, 1000 do sum += i end
	--- local took = time.monotonic_ns() - start
	--- assert(sum == 500500 and took >= 0 and took == math.floor(took))
	--- ```
	monotonic_ns: () -> number,
	--- Wait for `duration` without blocking other scripts; the time that actually passed.
	---
	--- ```luau
	--- local waited = time.sleep(time.Duration.from_millis(1))
	--- assert(waited:as_millis() >= 1)
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	sleep: (duration: Duration) -> Duration,
} = nil :: any

return time
