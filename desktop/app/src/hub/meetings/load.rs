// The other side of the Week tab: how much of the week goes to meetings, a bar for each week, and which meetings the time
// went to with what came out of them.
use std::cmp::Reverse;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::Meetings;
use super::rules::{DAY, ends, is_event, list_of, series_title, starts};
use super::tabs::{Group, Line, Mark};
use crate::format::plural;
use crate::hub::look;
use crate::hub::memo::Memo;
use crate::hub::rows::{live, meeting_title};
use crate::theme::{Theme, kit, tokens};
use crate::time::{at_hour, day, hour_minute, local, now_ms};

const HOUR: i64 = 3_600_000;
// A longer meeting counts as this much.
const MAX_MS: i64 = 8 * HOUR;
// The bars.
const WEEKS: i64 = 8;
// How far back the list goes.
const LIST_WEEKS: i64 = 4;
const CHART_H: f32 = 96.;
const BAR_W: Pixels = px(48.);

const SERIES: &str = "Where the time went, last 4 weeks";

pub fn hours_text(h: f64) -> String {
    if h < 0.05 {
        return "0 h".into();
    }
    if h < 9.95 {
        format!("{h:.1} h")
    } else {
        format!("{h:.0} h")
    }
}

fn hours(ms: i64) -> f64 {
    ms as f64 / HOUR as f64
}

pub fn monday(now: i64, weeks_back: i64) -> i64 {
    let day = i64::from(local(now).weekday().to_monday_zero_offset());
    at_hour(now, -day - 7 * weeks_back, 0)
}

// When a meeting starts and how long it takes. None is an all-day event or a meeting without an end.
fn timed(m: &Row) -> Option<(i64, i64)> {
    let (s, e) = (starts(m)?, ends(m)?);
    let all_day = hour_minute(s) == (0, 0) && hour_minute(e) == (0, 0);
    (e > s && !all_day).then_some((s, (e - s).min(MAX_MS)))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadWeek {
    pub start: i64,
    pub hours: f64,
}

pub struct SeriesTime {
    pub latest: Row,
    pub times: usize,
    pub ms: i64,
    pub decisions: usize,
}

pub struct Load {
    // Oldest first. The running week has its coming meetings too, so it is a whole week as the others are.
    pub weeks: Vec<LoadWeek>,
    // Most time first.
    pub series: Vec<SeriesTime>,
}

pub fn load(meetings: &[Row], now: i64) -> Load {
    let mut weeks: Vec<LoadWeek> = (0..WEEKS)
        .rev()
        .map(|back| LoadWeek {
            start: monday(now, back),
            hours: 0.,
        })
        .collect();
    let end = monday(now, -1);
    let span = LIST_WEEKS * 7 * DAY;
    // With how often each met in twice the time, so that a monthly meeting is a series too.
    let mut series: HashMap<String, (usize, SeriesTime)> = HashMap::new();
    for m in live(meetings) {
        let Some((s, ms)) = timed(m).filter(|_| !is_event(m)) else {
            continue;
        };
        if s < end
            && let Some(week) = weeks.iter_mut().rev().find(|w| w.start <= s)
        {
            week.hours += hours(ms);
        }
        if s > now || s < now - 2 * span {
            continue;
        }
        let recent = s >= now - span;
        let title = series_title(text(m, "title"));
        if title.is_empty() {
            continue;
        }
        let (met, row) = series
            .entry(format!("{}:{title}", text(m, "profile")))
            .or_insert_with(|| {
                let row = SeriesTime {
                    latest: m.clone(),
                    times: 0,
                    ms: 0,
                    decisions: 0,
                };
                (0, row)
            });
        *met += 1;
        if starts(&row.latest).unwrap_or(0) < s {
            row.latest = m.clone();
        }
        if recent {
            row.times += 1;
            row.ms += ms;
            row.decisions += list_of(text(m, "decisions")).len();
        }
    }
    let mut series: Vec<SeriesTime> = series
        .into_values()
        .filter(|(met, row)| *met > 1 && row.times > 0)
        .map(|(_, row)| row)
        .collect();
    series.sort_by_key(|s| (Reverse(s.ms), meeting_title(&s.latest)));
    Load { weeks, series }
}

// How often a series met and what came out.
fn came_out(s: &SeriesTime) -> String {
    let often = if s.times == 1 {
        "Once".to_string()
    } else {
        format!("{} times", s.times)
    };
    let made = if s.decisions == 0 {
        "nothing decided".to_string()
    } else {
        plural(s.decisions, "decision")
    };
    format!("{often}, {made}")
}

pub fn says(s: &SeriesTime) -> String {
    format!(
        "{} | {} | {}",
        meeting_title(&s.latest),
        came_out(s),
        hours_text(hours(s.ms))
    )
}

#[derive(Default)]
pub struct LoadView {
    memo: Memo<(u64, i64), Load>,
}

impl Meetings {
    pub(super) fn load_of(&self, cx: &App) -> Rc<Load> {
        let hub = self.hub.read(cx);
        self.load.memo.get(hub.stamp(), || load(hub.rows("meetings"), now_ms()))
    }

    pub(super) fn load_groups(&self, cx: &App) -> Vec<Group> {
        let n = self.load_of(cx).series.len();
        let lines: Vec<Line> = (0..n).map(Line::Series).collect();
        let group = (n > 0).then(|| Group::new(SERIES, Mark::Time, lines));
        group.into_iter().collect()
    }

    // A bar for each week with its hours over it.
    pub(super) fn hours_top(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let load = self.load_of(cx);
        let most = load.weeks.iter().map(|w| w.hours).fold(1., f64::max);
        let last = load.weeks.len().saturating_sub(1);
        let bars = load.weeks.iter().enumerate().map(|(i, w)| {
            let tone = if i == last { c.fg_strong } else { c.fg_muted };
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(tokens::SPACE_4)
                .text_color(tone)
                .whitespace_nowrap()
                .child(hours_text(w.hours))
                .child(
                    div()
                        .w_full()
                        .max_w(BAR_W)
                        .h(px((w.hours / most) as f32 * CHART_H))
                        .rounded_t(tokens::R_ROW)
                        .bg(c.chart1),
                )
                .child(day(w.start, now_ms()))
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .px(tokens::SPACE_32)
            .py(tokens::SPACE_24)
            .child(
                div()
                    .text_size(tokens::TEXT_READING)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg_strong)
                    .child("Hours in meetings"),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(tokens::SPACE_8)
                    .h(px(CHART_H + 48.))
                    .text_size(tokens::TEXT_META)
                    .children(bars),
            )
            .into_any_element()
    }

    pub(super) fn series_el(&self, i: usize, s: &SeriesTime, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        self.row_of(&format!("series:{i}"), cx)
            .child(kit::icon("calendar", tokens::ICON_ROW, c.fg))
            .child(look::name(meeting_title(&s.latest), &c))
            .child(look::fact(came_out(s), c.fg_muted))
            .child(look::fact(hours_text(hours(s.ms)), c.fg_muted))
            .into_any_element()
    }
}
