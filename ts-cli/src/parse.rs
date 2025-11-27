//! Datetime parsing utilities.

use chrono::{Local, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use crate::error::{Error, Result};

/// Parse a datetime string into a Unix timestamp (seconds) and nanoseconds.
///
/// Supported formats:
/// - `YYYY-MM-DD HH:MM:SS` - Full datetime
/// - `YYYY-MM-DD` - Date only (defaults to 00:00:00)
/// - `HH:MM:SS` - Time only (uses current date)
/// - `+1d` / `-2h` / `+30m` / `+45s` - Relative offsets
/// - `tomorrow` / `yesterday` - Natural language
pub fn parse_datetime(input: &str) -> Result<(i64, u32)> {
    let input = input.trim();

    if let Some(offset) = parse_relative(input) {
        let now = Local::now();
        let target = now + offset;
        return Ok((target.timestamp(), target.timestamp_subsec_nanos()));
    }

    if let Some((sec, nsec)) = parse_natural(input) {
        return Ok((sec, nsec));
    }

    if let Ok(dt) = NaiveDateTime::parse_from_str(input, "%Y-%m-%d %H:%M:%S") {
        let local = dt.and_local_timezone(Local).single()
            .ok_or_else(|| Error::DateTimeParse("Ambiguous local time".to_string()))?;
        return Ok((local.timestamp(), 0));
    }

    if let Ok(date) = NaiveDate::parse_from_str(input, "%Y-%m-%d") {
        let dt = date.and_hms_opt(0, 0, 0).unwrap();
        let local = dt.and_local_timezone(Local).single()
            .ok_or_else(|| Error::DateTimeParse("Ambiguous local time".to_string()))?;
        return Ok((local.timestamp(), 0));
    }

    if let Ok(time) = NaiveTime::parse_from_str(input, "%H:%M:%S") {
        let today = Local::now().date_naive();
        let dt = today.and_time(time);
        let local = dt.and_local_timezone(Local).single()
            .ok_or_else(|| Error::DateTimeParse("Ambiguous local time".to_string()))?;
        return Ok((local.timestamp(), 0));
    }

    Err(Error::DateTimeParse(format!("Unrecognized format: '{}'", input)))
}

/// Parse relative offset like "+1d", "-2h", "+30m", "+45s"
fn parse_relative(input: &str) -> Option<TimeDelta> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }

    let (sign, rest) = match input.chars().next()? {
        '+' => (1i64, &input[1..]),
        '-' => (-1i64, &input[1..]),
        _ => return None,
    };

    let (num_str, unit) = rest.split_at(rest.len().saturating_sub(1));
    let num: i64 = num_str.parse().ok()?;
    let num = num * sign;

    match unit {
        "d" => TimeDelta::try_days(num),
        "h" => TimeDelta::try_hours(num),
        "m" => TimeDelta::try_minutes(num),
        "s" => TimeDelta::try_seconds(num),
        _ => None,
    }
}

/// Parse natural language like "tomorrow", "yesterday"
fn parse_natural(input: &str) -> Option<(i64, u32)> {
    let now = Local::now();
    let today = now.date_naive();

    let date = match input.to_lowercase().as_str() {
        "tomorrow" => today + TimeDelta::try_days(1)?,
        "yesterday" => today - TimeDelta::try_days(1)?,
        "today" => today,
        _ => return None,
    };

    let dt = date.and_hms_opt(0, 0, 0)?;
    let local = dt.and_local_timezone(Local).single()?;
    Some((local.timestamp(), 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_relative() {
        assert!(parse_relative("+1d").is_some());
        assert!(parse_relative("-2h").is_some());
        assert!(parse_relative("+30m").is_some());
        assert!(parse_relative("+45s").is_some());
        assert!(parse_relative("invalid").is_none());
    }

    #[test]
    fn test_parse_natural() {
        assert!(parse_natural("tomorrow").is_some());
        assert!(parse_natural("yesterday").is_some());
        assert!(parse_natural("today").is_some());
        assert!(parse_natural("invalid").is_none());
    }
}
