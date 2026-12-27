// The Usage page's numbers, run against shared/fixtures/usage.json.
use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::data::{UsageAccount, UsageDay, UsageLatest, UsagePoint, UsageWindow};
use crate::format::jround;

const HOUR: i64 = 3_600_000;
pub const FIVE_HOURS: i64 = 5 * HOUR;
const WEEK: i64 = 7 * 24 * HOUR;
pub const TOKEN_KINDS: [(&str, &str); 4] = [
    ("cacheRead", "Read again from cache"),
    ("input", "Sent"),
    ("output", "Written"),
    ("cacheWrite", "Saved to cache"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct LimitRow {
    pub label: String,
    pub pct: f64,
    // When it starts again, or when it runs out.
    pub text: String,
    // It is used up, or will be before it starts again.
    pub hot: bool,
}

impl LimitRow {
    pub fn left(&self) -> f64 {
        (100.0 - self.pct).max(0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayBar {
    pub day: String,
    pub total: f64,
}

fn model_label(name: &str) -> &str {
    match name {
        "seven_day_opus" => "Opus",
        "seven_day_sonnet" => "Sonnet",
        "seven_day_oauth_apps" => "OAuth apps",
        n => n,
    }
}

// "at 12:10", or "on Monday 09:00" when that is another day.
fn moment(at: i64, now: i64, tz: &TimeZone) -> String {
    let zoned = |ms: i64| {
        Timestamp::from_millisecond(ms)
            .unwrap_or(Timestamp::UNIX_EPOCH)
            .to_zoned(tz.clone())
    };
    let (at, now) = (zoned(at), zoned(now));
    let how = if at.date() == now.date() {
        "at %H:%M"
    } else {
        "on %A %H:%M"
    };
    at.strftime(how).to_string()
}

// When a window of the length `window` is used up if the use goes on as since it began. None when it lasts until the
// reset, is used up already, or began too short ago to tell.
pub fn full_at(pct: f64, resets_at: Option<i64>, window: i64, now: i64) -> Option<i64> {
    let reset = resets_at?;
    let from = reset - window;
    let passed = now - from;
    if passed < window / 10 || pct <= 0.0 || pct >= 100.0 {
        return None;
    }
    let full = from + (passed as f64 * 100.0 / pct) as i64;
    (full > now && full < reset).then_some(full)
}

fn window_row(label: String, w: &UsageWindow, window: i64, now: i64, tz: &TimeZone) -> LimitRow {
    let full = full_at(w.pct, w.resets_at, window, now);
    let gone = w.pct >= 100.0;
    let text = match (full, w.resets_at) {
        (Some(full), _) => format!("At this pace full {}", moment(full, now, tz)),
        (None, None) => String::new(),
        (None, Some(at)) => {
            let when = moment(at, now, tz);
            if gone {
                format!(
                    "Full until {}",
                    when.trim_start_matches("at ").trim_start_matches("on ")
                )
            } else if window == FIVE_HOURS {
                format!("Full again {when}")
            } else {
                format!("Starts again {when}")
            }
        }
    };
    LimitRow {
        label,
        pct: jround(w.pct),
        text,
        hot: gone || full.is_some(),
    }
}

fn num(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

pub fn limit_rows(latest: Option<&UsageLatest>, now: i64, tz: &TimeZone) -> Vec<LimitRow> {
    let Some(l) = latest else { return vec![] };
    let mut rows = vec![];
    if let Some(w) = &l.five_hour {
        rows.push(window_row("Next 5 hours".into(), w, FIVE_HOURS, now, tz));
    }
    if let Some(w) = &l.week {
        rows.push(window_row("This week".into(), w, WEEK, now, tz));
    }
    for m in &l.models {
        rows.push(window_row(
            format!("{}, this week", model_label(&m.name)),
            m,
            WEEK,
            now,
            tz,
        ));
    }
    if let Some(x) = &l.extra {
        let text = match (x.enabled, x.used, x.limit) {
            (false, _, _) => "off".to_string(),
            (true, Some(u), Some(lim)) => {
                let cur = x.currency.as_deref().map(|c| format!(" {c}")).unwrap_or_default();
                format!("{} of {}{cur}", num(u), num(lim))
            }
            _ => String::new(),
        };
        rows.push(LimitRow {
            label: "Extra usage".into(),
            pct: jround(x.pct.unwrap_or(0.0)),
            text,
            hot: x.pct.is_some_and(|p| p >= 100.0),
        });
    }
    rows
}

pub type Peak = (String, f64);

// The highest 5-hour and weekly percent per day of the last week, in `tz` days.
pub fn day_peaks(series: &[UsagePoint], now: i64, tz: &TimeZone) -> (Vec<Peak>, Vec<Peak>) {
    let line = |pick: fn(&UsagePoint) -> Option<f64>| {
        let mut peak: Vec<Peak> = vec![];
        for p in series {
            let Some(v) = pick(p) else { continue };
            if p.at < now - WEEK {
                continue;
            }
            let day = Timestamp::from_millisecond(p.at)
                .unwrap_or(Timestamp::UNIX_EPOCH)
                .to_zoned(tz.clone())
                .date()
                .to_string();
            match peak.iter_mut().find(|(d, _)| *d == day) {
                Some((_, m)) => *m = m.max(v),
                None => peak.push((day, v)),
            }
        }
        peak.sort_by(|a, b| a.0.cmp(&b.0));
        peak
    };
    (line(|p| p.five_hour), line(|p| p.week))
}

pub fn kind_value(d: &UsageDay, kind: &str) -> f64 {
    match kind {
        "input" => d.input,
        "output" => d.output,
        "cacheWrite" => d.cache_write,
        _ => d.cache_read,
    }
}

fn day_total(d: &UsageDay) -> f64 {
    TOKEN_KINDS.iter().map(|(k, _)| kind_value(d, k)).sum()
}

pub fn day_bars(days: &[UsageDay]) -> Vec<DayBar> {
    let bar = |d: &UsageDay| DayBar {
        day: d.day.clone(),
        total: day_total(d),
    };
    days.iter().map(bar).collect()
}

// The top of the scale of the bars: 1, 2, 2.5 or 5 and zeros, at least `most`.
pub fn scale_top(most: f64) -> f64 {
    if most <= 0.0 {
        return 1.0;
    }
    let ten = 10f64.powf(most.log10().floor());
    let steps = [1.0, 2.0, 2.5, 5.0, 10.0];
    steps
        .into_iter()
        .map(|s| s * ten)
        .find(|top| *top >= most)
        .unwrap_or(most)
}

pub fn token_totals(days: &[UsageDay]) -> Vec<(&'static str, f64)> {
    TOKEN_KINDS
        .iter()
        .map(|(k, _)| (*k, days.iter().map(|d| kind_value(d, k)).sum()))
        .collect()
}

const UNITS: [(f64, &str); 3] = [(1e9, "billion"), (1e6, "million"), (1e3, "thousand")];

// A number in its unit: whole from 10 on, else with one decimal.
fn in_unit(n: f64, unit: f64) -> String {
    let v = n / unit;
    num(if v >= 10.0 { jround(v) } else { jround(v * 10.0) / 10.0 })
}

// "241 million".
pub fn tokens(n: f64) -> String {
    match UNITS.iter().find(|(unit, _)| n >= *unit) {
        Some((unit, name)) => format!("{} {name}", in_unit(n, *unit)),
        None => num(n),
    }
}

// "20m" at the top of the scale, and the half of it in the same unit without its letter.
pub fn scale_texts(top: f64) -> (String, String) {
    match UNITS.iter().find(|(unit, _)| top >= *unit) {
        Some((unit, name)) => (format!("{}{}", num(top / unit), &name[..1]), num(top / unit / 2.0)),
        None => (num(top), num(top / 2.0)),
    }
}

pub fn account_of<'a>(accounts: &'a [UsageAccount], pick: &str) -> Option<&'a UsageAccount> {
    accounts.iter().find(|a| a.account == pick).or(accounts.first())
}
