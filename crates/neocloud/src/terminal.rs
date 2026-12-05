//! What the command line prints: colours, timestamps and one log line.

#![allow(clippy::print_stdout)]

use serde_json::Value;
use std::io::IsTerminal as _;

/// `text` in the ANSI colour `code`, when stdout is a terminal.
pub fn paint(code: &str, text: &str) -> String {
    if std::io::stdout().is_terminal() { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_owned() }
}

/// The current local time, dimmed.
pub fn stamp() -> String {
    let now = jiff::ZonedDateTime::now();
    paint("2", &now.strftime("%H:%M:%S").to_string())
}

/// One line of an app's log (as the control API returns it), prefixed with the app's name when given.
pub fn print_line(app: Option<&str>, line: &Value) {
    let level = line["level"].as_str().unwrap_or("info");
    let color = match level {
        "error" => "31",
        "warn" => "33",
        "debug" | "trace" => "2",
        _ => "36",
    };
    let at = line["at"]
        .as_f64()
        .and_then(|secs| jiff::Timestamp::from_millisecond(secs_to_ms(secs)).ok())
        .map_or_default(|t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%H:%M:%S").to_string()
        });
    let message = line["message"].as_str().unwrap_or_default();
    let prefix = app.map_or_default(|a| format!("{} ", paint("35", a)));
    println!("{} {prefix}{} {message}", paint("2", &at), paint(color, &format!("{level:<5}")));
}

/// Seconds as milliseconds; the float-to-int cast saturates, and a NaN becomes 0.
#[allow(clippy::cast_possible_truncation)]
fn secs_to_ms(secs: f64) -> i64 {
    (secs * 1000.0) as i64
}
