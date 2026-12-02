//! Five-field UTC cron expressions: `minute hour day-of-month month day-of-week`, each `*`, `*/n`, `a`, `a-b`,
//! `a-b/n` or a comma list of those. Day of week is 0–6 from Sunday (7 is Sunday too).

#[derive(Clone, Debug)]
pub struct Schedule {
    fields: [Vec<bool>; 5],
}

const RANGES: [(u32, u32); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 7)];

impl Schedule {
    pub fn parse(expression: &str) -> Result<Self, String> {
        let parts: Vec<&str> = expression.split_whitespace().collect();
        if parts.len() != 5 {
            return Err("expected five fields: minute hour day month weekday".to_owned());
        }
        let mut fields: [Vec<bool>; 5] = Default::default();
        for (index, part) in parts.iter().enumerate() {
            let (low, high) = RANGES[index];
            let mut allowed = vec![false; high as usize + 1];
            for item in part.split(',') {
                let (range, step) = match item.split_once('/') {
                    Some((range, step)) => {
                        (range, step.parse::<u32>().map_err(|_| format!("bad step in `{item}`"))?)
                    }
                    None => (item, 1),
                };
                if step == 0 {
                    return Err(format!("step 0 in `{item}`"));
                }
                let (from, to) = if range == "*" {
                    (low, high)
                } else if let Some((a, b)) = range.split_once('-') {
                    (number(a, low, high)?, number(b, low, high)?)
                } else {
                    let value = number(range, low, high)?;
                    (value, if item.contains('/') { high } else { value })
                };
                if from > to {
                    return Err(format!("empty range `{item}`"));
                }
                for value in (from..=to).step_by(step as usize) {
                    allowed[value as usize] = true;
                }
            }
            fields[index] = allowed;
        }
        // 7 and 0 are both Sunday
        if fields[4][7] {
            fields[4][0] = true;
        }
        Ok(Self { fields })
    }

    /// Does the schedule fire in the minute containing `at` (UTC)?
    pub fn matches(&self, at: &jiff::ZonedDateTime) -> bool {
        let weekday = u32::try_from(at.weekday().to_sunday_zero_offset()).unwrap_or(0);
        let checks = [
            (0, u32::try_from(at.minute()).unwrap_or(0)),
            (1, u32::try_from(at.hour()).unwrap_or(0)),
            (2, u32::try_from(at.day()).unwrap_or(0)),
            (3, u32::try_from(at.month()).unwrap_or(0)),
            (4, weekday),
        ];
        checks.iter().all(|&(field, value)| self.fields[field].get(value as usize).copied().unwrap_or(false))
    }
}

fn number(text: &str, low: u32, high: u32) -> Result<u32, String> {
    let value: u32 = text.parse().map_err(|_| format!("`{text}` is not a number"))?;
    if value < low || value > high {
        return Err(format!("{value} is outside {low}–{high}"));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> jiff::ZonedDateTime {
        text.parse::<jiff::Timestamp>().unwrap().to_zoned_datetime(jiff::tz::TimeZone::UTC)
    }

    #[test]
    fn every_minute_and_steps_match_as_expected() {
        assert!(Schedule::parse("* * * * *").unwrap().matches(&at("2026-12-02T10:17:00Z")));
        let every_five = Schedule::parse("*/5 * * * *").unwrap();
        assert!(every_five.matches(&at("2026-12-02T10:15:00Z")));
        assert!(!every_five.matches(&at("2026-12-02T10:17:00Z")));
        // 2026-12-06 is a Sunday
        assert!(Schedule::parse("0 9 * * 7").unwrap().matches(&at("2026-12-06T09:00:00Z")));
        assert!(Schedule::parse("bad").is_err());
    }
}
