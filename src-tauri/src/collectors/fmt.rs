//! Locale-neutral formatting of the numbers and times the shell and the widgets show. Rust formats
//! what is displayed (`"199,000 LKR"`, `"-6.1%"`), so the shell, the Android widget and the iOS
//! widget never disagree about a value.

use serde::{Deserialize, Serialize};

use super::schema::{Direction, Display};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Good,
    Bad,
    Neutral,
}

fn trim_zeros(mut text: String) -> String {
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    text
}

fn group_thousands(integer: &str) -> String {
    let digits: Vec<char> = integer.chars().collect();
    let mut out = String::new();
    for (index, digit) in digits.iter().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*digit);
    }
    out
}

/// `199000.5` is `"199,000.5"`; values below 1 keep up to six decimals, others two.
pub fn plain(value: f64) -> String {
    if !value.is_finite() {
        return "–".into();
    }
    let places = if value.abs() < 1.0 && value != 0.0 {
        6
    } else {
        2
    };
    let text = trim_zeros(format!("{:.places$}", value.abs()));
    let (integer, fraction) = text
        .split_once('.')
        .map_or((text.as_str(), None), |(a, b)| (a, Some(b)));
    let mut out = String::new();
    if value < 0.0 && text.chars().any(|digit| digit != '0' && digit != '.') {
        out.push('-');
    }
    out.push_str(&group_thousands(integer));
    if let Some(fraction) = fraction {
        out.push('.');
        out.push_str(fraction);
    }
    out
}

pub fn compact(value: f64) -> String {
    let magnitude = value.abs();
    if magnitude < 1e3 {
        return plain(value);
    }
    // A value that rounds up to 1000 of a unit is one of the next: 999,950 is 1M, not 1000K.
    let (size, suffix) = if magnitude >= 999.95e6 {
        (1e9, "B")
    } else if magnitude >= 999.95e3 {
        (1e6, "M")
    } else {
        (1e3, "K")
    };
    format!("{}{suffix}", trim_zeros(format!("{:.1}", value / size)))
}

pub fn percent(value: f64) -> String {
    format!("{}%", trim_zeros(format!("{value:.1}")))
}

/// A value as the collector's field or metric wants it shown.
pub fn number(value: f64, display: Option<Display>, unit: Option<&str>) -> String {
    match display.unwrap_or(Display::Plain) {
        Display::Percent => percent(value),
        Display::Compact => with_unit(compact(value), unit),
        Display::Money | Display::Plain => with_unit(plain(value), unit),
    }
}

/// Unix milliseconds as an RFC 3339 moment in UTC.
pub fn date(millis: f64) -> String {
    chrono::DateTime::from_timestamp_millis(millis as i64).map_or_else(
        || plain(millis),
        |moment| moment.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    )
}

fn with_unit(text: String, unit: Option<&str>) -> String {
    match unit {
        Some(unit) => format!("{text} {unit}"),
        None => text,
    }
}

/// A signed change: `+3`, `-12`, `-6,000 LKR`.
pub fn signed(delta: f64, display: Option<Display>, unit: Option<&str>) -> String {
    let body = number(delta.abs(), display, unit);
    if delta > 0.0 {
        format!("+{body}")
    } else if delta < 0.0 {
        format!("-{body}")
    } else {
        body
    }
}

pub fn signed_percent(value: f64) -> String {
    let body = percent(value.abs());
    if value > 0.0 {
        format!("+{body}")
    } else if value < 0.0 {
        format!("-{body}")
    } else {
        body
    }
}

/// Whether a move of `delta` is good news given which direction the collector's author calls good.
pub fn tone(delta: f64, good_when: Option<Direction>) -> Tone {
    match (delta.partial_cmp(&0.0), good_when) {
        (Some(std::cmp::Ordering::Greater), Some(Direction::Up))
        | (Some(std::cmp::Ordering::Less), Some(Direction::Down)) => Tone::Good,
        (Some(std::cmp::Ordering::Greater), Some(Direction::Down))
        | (Some(std::cmp::Ordering::Less), Some(Direction::Up)) => Tone::Bad,
        _ => Tone::Neutral,
    }
}

/// `2026-12-06 11:30 UTC`.
pub fn utc(timestamp: i64) -> String {
    let days = timestamp.div_euclid(86_400);
    let seconds = timestamp.rem_euclid(86_400);
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        seconds / 3_600,
        seconds % 3_600 / 60
    )
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_get_thousands_separators_and_trimmed_decimals() {
        assert_eq!(plain(199_000.0), "199,000");
        assert_eq!(plain(1_234_567.891), "1,234,567.89");
        assert_eq!(plain(-6_000.5), "-6,000.5");
        assert_eq!(plain(0.00012), "0.00012");
        assert_eq!(plain(0.0), "0");
        assert_eq!(compact(1_260.0), "1.3K");
        assert_eq!(compact(999_949.0), "999.9K");
        assert_eq!(compact(999_950.0), "1M");
        assert_eq!(compact(-999_960_000.0), "-1B");
        assert_eq!(
            number(199_000.0, Some(Display::Money), Some("LKR")),
            "199,000 LKR"
        );
        assert_eq!(number(12.5, Some(Display::Percent), None), "12.5%");
    }

    #[test]
    fn changes_are_signed_and_toned_by_what_the_author_calls_good() {
        assert_eq!(signed(-12.0, None, None), "-12");
        assert_eq!(signed(3.0, None, None), "+3");
        assert_eq!(signed_percent(-6.12), "-6.1%");
        assert_eq!(tone(-5.0, Some(Direction::Down)), Tone::Good);
        assert_eq!(tone(-5.0, Some(Direction::Up)), Tone::Bad);
        assert_eq!(tone(-5.0, None), Tone::Neutral);
    }

    #[test]
    fn times_are_formatted_in_utc() {
        assert_eq!(utc(0), "1970-01-01 00:00 UTC");
        assert_eq!(utc(1_790_000_000), "2026-09-21 14:13 UTC");
    }
}
