// Later on a request: the times it offers, how it says when it asks again, and the line above the box while it is put off.
// The phone has the same rules in LaterTime.kt (`shared/fixtures/later.json`).
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::composer::pending::reply_key;
use crate::hub::tasks::when::parse_when;
use crate::store::{Drafts, Store};
use crate::theme::{Colors, kit, tokens};
use crate::time::{at_hour, clock, day, day_start, local, now_ms};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const AFTERNOON: i8 = 14;
const MORNING: i8 = 8;

// A deadline that has passed counts no more.
fn too_late(at: i64, now: i64, deadline: Option<i64>) -> bool {
    deadline.is_some_and(|d| d > now && at > d)
}

pub fn times(now: i64, deadline: Option<i64>) -> Vec<(&'static str, i64)> {
    let hour = now - now.rem_euclid(MINUTE) + HOUR;
    let rest = [
        ("This afternoon", at_hour(now, 0, AFTERNOON)),
        ("Tomorrow", at_hour(now, 1, MORNING)),
    ];
    let rest = rest.into_iter().filter(|(_, at)| *at > hour);
    std::iter::once(("In an hour", hour))
        .chain(rest)
        .filter(|(_, at)| !too_late(*at, now, deadline))
        .collect()
}

// The time typed under Pick a time, or why it is none.
pub fn typed(text: &str, now: i64, deadline: Option<i64>) -> Result<i64, &'static str> {
    match parse_when(text, &local(now)).and_then(|w| w.at) {
        None => Err("Write a day or a time, such as Fri 14:00"),
        Some(at) if at <= now => Err("This time has passed"),
        Some(at) if too_late(at, now, deadline) => Err("The build stops before then"),
        Some(at) => Ok(at),
    }
}

// Nothing for today, else "tomorrow", "Fri" or "30 Dec".
fn day_of(until: i64, now: i64) -> Option<String> {
    match (day_start(until) - day_start(now) + DAY / 2).div_euclid(DAY) {
        ..=0 => None,
        1 => Some("tomorrow".into()),
        2..=6 => Some(local(until).strftime("%a").to_string()),
        _ => Some(day(until, now)),
    }
}

// In a list and the properties of the session.
pub fn row(until: i64, now: i64) -> String {
    let day = day_of(until, now).map(|d| format!("{d} ")).unwrap_or_default();
    format!("Later, {day}{}", clock(until))
}

// In the chat.
pub fn asks_again(until: i64, now: i64) -> String {
    let day = day_of(until, now).map(|d| format!("{d} ")).unwrap_or_default();
    format!("It asks again {day}at {}", clock(until))
}

// Above the box in place of the card. Answer now shows the card here, and it stays quiet everywhere else.
pub fn line(store: &Entity<Store>, drafts: &Entity<Drafts>, c: &Colors, cx: &App) -> Option<Div> {
    let chats = &store.read(cx).chats;
    let until = chats.later.filter(|_| chats.pending.is_empty())?;
    let drafts = drafts.read(cx);
    let half = chats.asks.iter().any(|(r, _)| drafts.half(&reply_key(r)).is_some());
    let said = asks_again(until, now_ms());
    let said = if half {
        format!("{said}. Your answers so far are kept.")
    } else {
        said
    };
    let store = store.clone();
    let answer = kit::button("later-answer", "Answer now", c)
        .debug_selector(|| "later-answer".into())
        .on_click(move |_, _, cx| {
            store.update(cx, |s, cx| {
                let chat = s.chat_id().to_owned();
                s.answer_now(Some(&chat), cx);
            });
        });
    let line = div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_12)
        .px(tokens::SPACE_12)
        .py(tokens::SPACE_8)
        .rounded(tokens::R_CARD)
        .bg(c.background_quiet)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg)
        .child(div().flex_1().min_w_0().child(said))
        .child(answer);
    Some(div().flex_none().px(tokens::SPACE_16).pb(tokens::SPACE_8).child(line))
}
