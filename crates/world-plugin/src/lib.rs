//! Basic world facts for Rheo: the current UTC time, date, day, and year.
//!
//! The calculation is civil-from-days, no dependency, no network. The zone is
//! stated as UTC because a local zone would require the host's tz database;
//! saying "UTC" is more honest than guessing.

use plugin_api::{Json, Plugin, PluginAnswer, PreContext, PrePlugin};
use std::time::{SystemTime, UNIX_EPOCH};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAYS: [&str; 7] = [
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
];

/// A UTC wall-clock instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub weekday: &'static str,
}

impl WorldTime {
    /// The instant at `seconds` since the Unix epoch.
    pub fn from_unix(seconds: i64) -> Self {
        let days = seconds.div_euclid(86_400);
        let of_day = seconds.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        let weekday = WEEKDAYS[days.rem_euclid(7) as usize];
        Self {
            year,
            month,
            day,
            hour: (of_day / 3_600) as u32,
            minute: ((of_day % 3_600) / 60) as u32,
            second: (of_day % 60) as u32,
            weekday,
        }
    }

    pub fn now() -> Self {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);
        Self::from_unix(seconds)
    }

    /// `Friday, 27 November 2026`
    pub fn date(&self) -> String {
        format!(
            "{}, {} {} {}",
            self.weekday,
            self.day,
            MONTHS[(self.month - 1) as usize],
            self.year
        )
    }

    /// `02:45:12 UTC`
    pub fn clock(&self) -> String {
        format!("{:02}:{:02}:{:02} UTC", self.hour, self.minute, self.second)
    }

    /// `Friday, 27 November 2026, 02:45:12 UTC`
    pub fn full(&self) -> String {
        format!("{}, {}", self.date(), self.clock())
    }
}

/// The profile questions this plugin answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Time,
    Date,
    Day,
    Year,
    Full,
}

impl Intent {
    pub fn label(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Date => "date",
            Self::Day => "day",
            Self::Year => "year",
            Self::Full => "full",
        }
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn name(&self) -> &'static str {
        "world"
    }
}

impl PrePlugin for WorldPlugin {
    type Answer = PluginAnswer;

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PluginAnswer> {
        respond(ctx.question)
    }
}

/// Answer a time/date prompt, or `None` when the prompt asks for something
/// else.
pub fn respond(question: &str) -> Option<PluginAnswer> {
    let now = WorldTime::now();
    respond_at(question, now)
}

/// The deterministic core of [`respond`], for tests.
pub fn respond_at(question: &str, now: WorldTime) -> Option<PluginAnswer> {
    let intent = intent_of(question)?;
    let text = match intent {
        Intent::Time => format!("It is {}.", now.clock()),
        Intent::Date => format!("The date is {} (UTC).", now.date()),
        Intent::Day => format!("Today is {} (UTC).", now.date()),
        Intent::Year => format!("The year is {} (UTC).", now.year),
        Intent::Full => format!("It is {}.", now.full()),
    };
    let json = Json::object(vec![
        ("status", Json::string("answer")),
        ("kind", Json::string("world")),
        ("intent", Json::string(intent.label())),
        ("text", Json::string(&text)),
        ("year", Json::number(now.year)),
        ("month", Json::number(now.month)),
        ("day", Json::number(now.day)),
        ("hour", Json::number(now.hour)),
        ("minute", Json::number(now.minute)),
        ("second", Json::number(now.second)),
        ("weekday", Json::string(now.weekday)),
        ("zone", Json::string("UTC")),
    ]);
    Some(PluginAnswer {
        text,
        json: render(&json),
        exit: 0,
    })
}

/// Classify a clock prompt. Unrelated prompts return `None`.
pub fn intent_of(question: &str) -> Option<Intent> {
    let q = normalize(question);
    if q.contains("date and time") || q.contains("time and date") {
        return Some(Intent::Full);
    }
    let time = q.contains("what time")
        || q.contains("current time")
        || q.contains("time is it")
        || q.contains("time now");
    let day = q.contains("what day")
        || q.contains("which day")
        || q.contains("what is today")
        || q.contains("what's today")
        || q.contains("today's date");
    let date = q.contains("what date")
        || q.contains("what is the date")
        || q.contains("current date")
        || q.contains("date is it")
        || q.contains("today's date");
    let year = q.contains("what year") || q.contains("current year") || q.contains("year is it");
    let asked = [time, day, date, year]
        .iter()
        .filter(|asked| **asked)
        .count();
    if asked >= 2 {
        return Some(Intent::Full);
    }
    if time {
        return Some(Intent::Time);
    }
    if day {
        return Some(Intent::Day);
    }
    if date {
        return Some(Intent::Date);
    }
    if year {
        return Some(Intent::Year);
    }
    None
}

fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '\'' {
            out.push(ch.to_ascii_lowercase());
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

/// Howard Hinnant's civil-from-days, exact for the proleptic Gregorian
/// calendar.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (year as i32, month as u32, day as u32)
}

fn render(json: &Json) -> String {
    match json {
        Json::Null => "null".to_string(),
        Json::Bool(value) => value.to_string(),
        Json::Number(value) => value.clone(),
        Json::String(value) => format!("\"{}\"", escape(value)),
        Json::Array(values) => format!(
            "[{}]",
            values.iter().map(render).collect::<Vec<_>>().join(",")
        ),
        Json::Object(pairs) => format!(
            "{{{}}}",
            pairs
                .iter()
                .map(|(key, value)| format!("\"{}\":{}", escape(key), render(value)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOV_27_2026: i64 = 1_795_737_600;

    #[test]
    fn the_epoch_and_a_known_date_are_exact() {
        let epoch = WorldTime::from_unix(0);
        assert_eq!(
            (epoch.year, epoch.month, epoch.day, epoch.weekday),
            (1970, 1, 1, "Thursday")
        );
        let date = WorldTime::from_unix(NOV_27_2026);
        assert_eq!(
            (date.year, date.month, date.day, date.weekday),
            (2026, 11, 27, "Friday")
        );
        assert_eq!(date.date(), "Friday, 27 November 2026");
        assert_eq!(date.clock(), "00:00:00 UTC");
    }

    #[test]
    fn the_clock_is_exact() {
        let at = WorldTime::from_unix(NOV_27_2026 + 12 * 3_600 + 34 * 60 + 56);
        assert_eq!(at.clock(), "12:34:56 UTC");
        assert_eq!(at.full(), "Friday, 27 November 2026, 12:34:56 UTC");
    }

    #[test]
    fn the_world_prompts_are_answered() {
        let now = WorldTime::from_unix(NOV_27_2026);
        let time = respond_at("What time is it?", now).expect("time");
        assert_eq!(time.text, "It is 00:00:00 UTC.");
        let day = respond_at("What day is it today?", now).expect("day");
        assert!(day.text.contains("Friday, 27 November 2026"));
        let year = respond_at("What year is it?", now).expect("year");
        assert!(year.text.contains("2026"));
        let full = respond_at("What is the current date and time?", now).expect("full");
        assert!(full.text.contains("Friday, 27 November 2026"));
        assert!(full.json.contains("\"kind\":\"world\""));
        assert!(respond_at("What is the weather?", now).is_none());
        assert!(respond_at("", now).is_none());
    }
}
