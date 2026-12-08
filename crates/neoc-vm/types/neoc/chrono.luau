--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/chrono")`.

--- The kinds of `ArithmeticError`.
export type ArithmeticErrorKind = "sub_day_units" | "overflow"

--- Why a duration could not be added, subtracted or measured.
export type ArithmeticError =
	--- The duration has hours or smaller units, and a `Date` counts in days.
	{ kind: "sub_day_units", message: string, op: string }
	--- The result is past what a date or a duration holds.
	| { kind: "overflow", reason: string, message: string, op: string }

--- A calendar date, in no zone. `tostring` gives ISO 8601 (`2026-05-20`).
export type Date = {
	--- `"date"`: what tells this from the other values `parse` gives. Read-only.
	kind: DateKind,
	--- The calendar year. Read-only.
	year: number,
	--- The month of the year (1-12). Read-only.
	month: number,
	--- The day of the month (1-31). Read-only.
	day: number,
	--- The day of the week: Monday is 1, Sunday 7. Read-only.
	weekday: number,
	--- The day of the year (1-366). Read-only.
	ordinal: number,
	--- This date in another year.
	with_year: (self: Date, year: number) -> (Date?, ValueError?),
	--- This date in another month.
	with_month: (self: Date, month: number) -> (Date?, ValueError?),
	--- This date on another day of its month.
	with_day: (self: Date, day: number) -> (Date?, ValueError?),
	--- This date at a time of day.
	at: (self: Date, time: Time) -> DateTime,
	--- The date `duration` later. The duration counts in days or longer units.
	---
	--- ```luau
	--- local d = assert(chrono.Date.parse("2026-05-20"))
	--- assert(tostring(assert(d:plus(chrono.Duration.of({ days = 10 })))) == "2026-05-30")
	--- local _, err = d:plus(chrono.Duration.of({ hours = 25 }))
	--- assert(err ~= nil and err.kind == "sub_day_units")
	--- ```
	plus: (self: Date, duration: Duration) -> (Date?, ArithmeticError?),
	--- The date `duration` earlier. The duration counts in days or longer units.
	minus: (self: Date, duration: Duration) -> (Date?, ArithmeticError?),
	--- The days from this date until `other` (negative when `other` is earlier).
	diff: (self: Date, other: Date) -> (Duration?, ArithmeticError?),
	--- How this orders against `other`.
	compare: (self: Date, other: Date) -> Order,
	--- Whether this and `other` are the same date. (`==` asks whether they are the same object.)
	equals: (self: Date, other: Date) -> boolean,
	--- This date written by a strftime pattern (`%Y/%m/%d`).
	format: (self: Date, pattern: string) -> (string?, FormatError?),
}

--- The statics of `Date`.
export type DateStatics = {
	--- The date of a year, a month (1-12) and a day (1-31).
	---
	--- ```luau
	--- local d = assert(chrono.Date.new(2026, 5, 20))
	--- assert(d.year == 2026 and d.weekday == 3)
	--- local _, err = chrono.Date.new(2026, 2, 30)
	--- assert(err ~= nil and err.kind == "out_of_range")
	--- ```
	new: (year: number, month: number, day: number) -> (Date?, ValueError?),
	--- Read an ISO 8601 date (`2026-05-20`).
	parse: (text: string) -> (Date?, ParseError?),
}

--- What a `Date` is, among the values `parse` gives.
--- - `date`: A calendar date.
export type DateKind = "date"

--- A date and a time of day, in no zone. `tostring` gives ISO 8601 (`2026-05-20T13:45:30`).
export type DateTime = {
	--- `"date_time"`: what tells this from the other values `parse` gives. Read-only.
	kind: DateTimeKind,
	--- The calendar year. Read-only.
	year: number,
	--- The month of the year (1-12). Read-only.
	month: number,
	--- The day of the month (1-31). Read-only.
	day: number,
	--- The hour of the day (0-23). Read-only.
	hour: number,
	--- The minute of the hour (0-59). Read-only.
	minute: number,
	--- The second of the minute (0-59). Read-only.
	second: number,
	--- The nanoseconds past the second. Read-only.
	nanosecond: number,
	--- The date.
	date: (self: DateTime) -> Date,
	--- The time of day.
	time: (self: DateTime) -> Time,
	--- This datetime as the clocks of an IANA zone show it. A time the zone skips (a spring-forward gap) is
	--- moved forward by the gap; a time it has twice is the first of the two.
	---
	--- ```luau
	--- local dt = assert(chrono.DateTime.parse("2026-05-20T12:00:00"))
	--- local z = assert(dt:in_zone("UTC"))
	--- assert(z.timezone == "UTC" and z.offset_seconds == 0)
	--- local _, err = dt:in_zone("Mars/Olympus_Mons")
	--- assert(err ~= nil and err.kind == "unknown_timezone")
	--- ```
	in_zone: (self: DateTime, name: string) -> (ZonedDateTime?, ZoneError?),
	--- The datetime `duration` later.
	plus: (self: DateTime, duration: Duration) -> (DateTime?, ArithmeticError?),
	--- The datetime `duration` earlier.
	minus: (self: DateTime, duration: Duration) -> (DateTime?, ArithmeticError?),
	--- The span from this datetime until `other` (negative when `other` is earlier).
	diff: (self: DateTime, other: DateTime) -> (Duration?, ArithmeticError?),
	--- How this orders against `other`.
	compare: (self: DateTime, other: DateTime) -> Order,
	--- Whether this and `other` are the same datetime. (`==` asks whether they are the same object.)
	equals: (self: DateTime, other: DateTime) -> boolean,
	--- This datetime written by a strftime pattern (`%Y-%m-%d %H:%M`).
	format: (self: DateTime, pattern: string) -> (string?, FormatError?),
}

--- The statics of `DateTime`.
export type DateTimeStatics = {
	--- The datetime of a year, month, day, hour, minute, second and nanoseconds (0 when not given).
	new: (year: number, month: number, day: number, hour: number, minute: number, second: number, nanosecond: number?) -> (DateTime?, ValueError?),
	--- Read an ISO 8601 datetime (`2026-05-20T13:45:30`).
	parse: (text: string) -> (DateTime?, ParseError?),
}

--- What a `DateTime` is, among the values `parse` gives.
--- - `date_time`: A date and a time of day, in no zone.
export type DateTimeKind = "date_time"

--- A span of time that keeps its units: an hour and a half is `hours = 1, minutes = 30`, and a month stays a
--- month until it is added to a date. `tostring` gives ISO 8601 (`PT1H30M`).
export type Duration = {
	--- The years as given: units are not folded into each other (36 hours is `hours == 36`, not a day and a
	--- half). Read-only.
	years: number,
	--- The months as given. Read-only.
	months: number,
	--- The weeks as given. Read-only.
	weeks: number,
	--- The days as given. Read-only.
	days: number,
	--- The hours as given. Read-only.
	hours: number,
	--- The minutes as given. Read-only.
	minutes: number,
	--- The seconds as given. Read-only.
	seconds: number,
	--- The milliseconds as given. Read-only.
	milliseconds: number,
	--- The microseconds as given. Read-only.
	microseconds: number,
	--- The nanoseconds as given. Read-only.
	nanoseconds: number,
	--- The whole duration in seconds. A duration with years or months has none: their length depends on the
	--- date they are counted from.
	total_seconds: (self: Duration) -> (number?, TotalError?),
	--- The same length the other way: every unit's sign is flipped.
	negate: (self: Duration) -> Duration,
	--- The same length, forward.
	abs: (self: Duration) -> Duration,
	--- Whether this and `other` have the same units: an hour is not 60 minutes. (`==` asks whether they are
	--- the same object.)
	equals: (self: Duration, other: Duration) -> boolean,
}

--- The statics of `Duration`.
export type DurationStatics = {
	--- A duration of the units given. A unit past what a duration holds (about 20 000 years) is raised, as a
	--- wrong argument is.
	---
	--- ```luau
	--- local d = chrono.Duration.of({ hours = 1, minutes = 30 })
	--- assert(d.hours == 1 and d.minutes == 30 and d:total_seconds() == 5400)
	--- ```
	---
	--- Raises `ValueError` when it fails; `pcall` catches it.
	of: (units: DurationUnits) -> Duration,
	--- Read an ISO 8601 duration (`PT1H30M`, `P1Y2M`) or a friendly one (`1h 30m`).
	parse: (text: string) -> (Duration?, ParseError?),
}

--- The units of a duration; one not given is zero.
export type DurationUnits = {
	--- Calendar years.
	years: number?,
	--- Calendar months.
	months: number?,
	--- Weeks.
	weeks: number?,
	--- Days.
	days: number?,
	--- Hours.
	hours: number?,
	--- Minutes.
	minutes: number?,
	--- Seconds.
	seconds: number?,
	--- Milliseconds.
	milliseconds: number?,
	--- Microseconds.
	microseconds: number?,
	--- Nanoseconds.
	nanoseconds: number?,
}

--- The kinds of `FormatError`.
export type FormatErrorKind = "invalid_pattern"

--- Why a value could not be formatted.
export type FormatError =
	--- The strftime pattern has a directive that does not exist, or one the value has nothing for (`%H` on a
	--- `Date`).
	{ kind: "invalid_pattern", pattern: string, reason: string, message: string, op: string }

--- How two values order.
--- - `less`: The first is before the second.
--- - `equal`: They are the same.
--- - `greater`: The first is after the second.
export type Order = "less" | "equal" | "greater"

--- The kinds of `ParseError`.
export type ParseErrorKind = "invalid" | "unrecognised"

--- Why text is not a date, a time or a duration.
export type ParseError =
	--- The text is not what the type is written as.
	{ kind: "invalid", text: string, reason: string, message: string, op: string }
	--- `parse` found no date, time, datetime or zoned datetime in the text.
	| { kind: "unrecognised", text: string, message: string, op: string }

--- What `parse` read: `kind` says which.
export type Temporal = Date | Time | DateTime | ZonedDateTime

--- A time of day, in no zone. `tostring` gives ISO 8601 (`13:45:30`).
export type Time = {
	--- `"time"`: what tells this from the other values `parse` gives. Read-only.
	kind: TimeKind,
	--- The hour of the day (0-23). Read-only.
	hour: number,
	--- The minute of the hour (0-59). Read-only.
	minute: number,
	--- The second of the minute (0-59). Read-only.
	second: number,
	--- The nanoseconds past the second. Read-only.
	nanosecond: number,
	--- This time on a date.
	on: (self: Time, date: Date) -> DateTime,
	--- How this orders against `other`.
	compare: (self: Time, other: Time) -> Order,
	--- Whether this and `other` are the same time. (`==` asks whether they are the same object.)
	equals: (self: Time, other: Time) -> boolean,
	--- This time written by a strftime pattern (`%H:%M`).
	format: (self: Time, pattern: string) -> (string?, FormatError?),
}

--- The statics of `Time`.
export type TimeStatics = {
	--- The time of an hour (0-23), a minute (0-59), a second (0-59) and nanoseconds (0 when not given).
	new: (hour: number, minute: number, second: number, nanosecond: number?) -> (Time?, ValueError?),
	--- Read an ISO 8601 time (`13:45:30`).
	parse: (text: string) -> (Time?, ParseError?),
}

--- What a `Time` is, among the values `parse` gives.
--- - `time`: A time of day.
export type TimeKind = "time"

--- The kinds of `TotalError`.
export type TotalErrorKind = "calendar_units"

--- Why a duration has no total.
export type TotalError =
	--- The duration has years or months, whose length depends on the date they are counted from.
	{ kind: "calendar_units", reason: string, message: string, op: string }

--- The kinds of `ValueError`.
export type ValueErrorKind = "out_of_range"

--- Why a date or a time cannot be made from its numbers.
export type ValueError =
	--- A number is not one the calendar or the clock has (month 13, 30 February, hour 25).
	{ kind: "out_of_range", reason: string, message: string, op: string }

--- The kinds of `ZoneError`.
export type ZoneErrorKind = "unknown_timezone" | "out_of_range"

--- Why a value could not be put in a zone.
export type ZoneError =
	--- No IANA zone has this name.
	{ kind: "unknown_timezone", name: string, reason: string, message: string, op: string }
	--- The datetime in that zone is past what an instant holds.
	| { kind: "out_of_range", reason: string, message: string, op: string }

--- An instant as the clocks of an IANA zone show it. `tostring` gives RFC 9557
--- (`2026-01-20T16:30:00-05:00[America/New_York]`).
export type ZonedDateTime = {
	--- `"zoned_date_time"`: what tells this from the other values `parse` gives. Read-only.
	kind: ZonedDateTimeKind,
	--- The calendar year. Read-only.
	year: number,
	--- The month of the year (1-12). Read-only.
	month: number,
	--- The day of the month (1-31). Read-only.
	day: number,
	--- The hour of the day (0-23). Read-only.
	hour: number,
	--- The minute of the hour (0-59). Read-only.
	minute: number,
	--- The second of the minute (0-59). Read-only.
	second: number,
	--- The nanoseconds past the second. Read-only.
	nanosecond: number,
	--- The zone's IANA name; `nil` for a zone that is only an offset. Read-only.
	timezone: string?,
	--- The zone's offset from UTC at this instant, in seconds. Read-only.
	offset_seconds: number,
	--- Seconds since the Unix epoch. Read-only.
	epoch_seconds: number,
	--- The date the zone's clocks show.
	date: (self: ZonedDateTime) -> Date,
	--- The time of day the zone's clocks show.
	time: (self: ZonedDateTime) -> Time,
	--- The date and time the zone's clocks show.
	datetime: (self: ZonedDateTime) -> DateTime,
	--- The same instant as the clocks of another IANA zone show it.
	in_zone: (self: ZonedDateTime, name: string) -> (ZonedDateTime?, ZoneError?),
	--- The instant `duration` later. Hours and smaller units are elapsed time (two hours later is 7200 seconds
	--- later, whatever the clocks did); days and longer units follow the calendar.
	plus: (self: ZonedDateTime, duration: Duration) -> (ZonedDateTime?, ArithmeticError?),
	--- The instant `duration` earlier.
	minus: (self: ZonedDateTime, duration: Duration) -> (ZonedDateTime?, ArithmeticError?),
	--- The span from this instant until `other` (negative when `other` is earlier).
	diff: (self: ZonedDateTime, other: ZonedDateTime) -> (Duration?, ArithmeticError?),
	--- How this instant orders against `other`, whatever their zones.
	compare: (self: ZonedDateTime, other: ZonedDateTime) -> Order,
	--- Whether this and `other` are the same instant, whatever their zones. (`==` asks whether they are the
	--- same object.)
	equals: (self: ZonedDateTime, other: ZonedDateTime) -> boolean,
	--- This value written by a strftime pattern (`%Y-%m-%dT%H:%M:%S%:z` is strict RFC 3339).
	format: (self: ZonedDateTime, pattern: string) -> (string?, FormatError?),
	--- The instant in UTC, as RFC 3339 (`2026-01-20T21:30:00Z`).
	to_rfc3339: (self: ZonedDateTime) -> string,
}

--- The statics of `ZonedDateTime`.
export type ZonedDateTimeStatics = {
	--- Read an RFC 9557 timestamp: RFC 3339 and the zone in brackets
	--- (`2026-01-20T16:30:00-05:00[America/New_York]`). The offset must be the zone's at that time.
	parse: (text: string) -> (ZonedDateTime?, ParseError?),
}

--- What a `ZonedDateTime` is, among the values `parse` gives.
--- - `zoned_date_time`: An instant in a zone.
export type ZonedDateTimeKind = "zoned_date_time"

local chrono: {
	Date: DateStatics,
	Time: TimeStatics,
	DateTime: DateTimeStatics,
	ZonedDateTime: ZonedDateTimeStatics,
	Duration: DurationStatics,
	--- The current instant in the system's timezone.
	now: () -> ZonedDateTime,
	--- The current instant in UTC.
	utc_now: () -> ZonedDateTime,
	--- Read ISO 8601 / RFC 9557 text as what it is the shape of: a `Date`, a `Time`, a `DateTime`, or a
	--- `ZonedDateTime` (a timestamp with an offset and no zone name is put in UTC).
	---
	--- ```luau
	--- local value = assert(chrono.parse("2026-05-20T16:30:00Z"))
	--- if value.kind == "zoned_date_time" then
	---     assert(value.timezone == "UTC" and value.hour == 16)
	--- end
	--- ```
	parse: (text: string) -> (Temporal?, ParseError?),
} = nil :: any

return chrono
