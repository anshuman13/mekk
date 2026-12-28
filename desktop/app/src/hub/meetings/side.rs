// The column beside a meeting: when it is, its call and room, how often it comes back, its people, what was decided last
// time and its links.
use gpui_kit::component::Sizable;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::find::rhythm;
use super::groups::{calendar_url, call_url};
use super::rules::{display_name, ends, is_all_day, is_call, links_of, list_of, people_of, series_of, starts};
use super::{Meetings, View};
use crate::format::plural;
use crate::hub::look;
use crate::hub::rows::{key, live};
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, kit, tokens};
use crate::time::{clock, day_long, day_start, now_ms, week_day};

const ABOUT: usize = 60;
const LAST: usize = 5;

// "Today 10:00 to 10:30".
pub(super) fn when_line(m: &Row, now: i64) -> String {
    let Some(from) = starts(m) else {
        return String::new();
    };
    let day = if day_start(from) == day_start(now) {
        "Today".to_string()
    } else {
        week_day(from, now)
    };
    if is_all_day(m) {
        return day;
    }
    match ends(m).filter(|t| *t > from) {
        Some(to) => format!("{day} {} to {}", clock(from), clock(to)),
        None => format!("{day} {}", clock(from)),
    }
}

fn cut(words: &[String]) -> String {
    let all = words.join(", ");
    if all.chars().count() <= ABOUT {
        return all;
    }
    let short: String = all.chars().take(ABOUT).collect();
    format!("{}\u{2026}", short.trim_end())
}

impl Meetings {
    // What waits between you and a person, both ways, and the way to them.
    fn person_menu(&self, person: &str, cx: &Context<Self>) -> Vec<Entry> {
        let who = self.person_of(person, cx);
        let (mine, theirs) = (&who.for_you, &who.from_them);
        let open = |label: String, about: String| {
            let to = person.to_string();
            self.entry(
                label,
                "",
                move |p, window, cx| p.go(View::Person(to.clone()), window, cx),
                cx,
            )
            .about(about)
        };
        let mut out = Vec::new();
        if !mine.is_empty() {
            let n = plural(mine.len(), "thing");
            let verb = if mine.len() == 1 { "waits" } else { "wait" };
            out.push(open(format!("{n} {verb} for you"), cut(mine)));
        }
        if !theirs.is_empty() {
            let n = plural(theirs.len(), "thing");
            out.push(open(format!("You wait for {n}"), cut(theirs)));
        }
        let to = person.to_string();
        let raise = self.entry(
            "Bring something up next time",
            "comment",
            move |p, window, cx| {
                p.go(View::Person(to.clone()), window, cx);
                p.point.input.update(cx, |i, cx| i.focus(window, cx));
            },
            cx,
        );
        out.push(if out.is_empty() { raise } else { raise.apart() });
        let to = person.to_string();
        out.push(self.entry(
            "Meetings with this person",
            "calendar",
            move |p, window, cx| p.go(View::Person(to.clone()), window, cx),
            cx,
        ));
        if let Some(url) = self.slack_of(&who.shown, cx) {
            out.push(self.entry("Write in Slack", "comment", move |_, _, cx| cx.open_url(&url), cx));
        }
        out
    }

    pub(super) fn side_el(&self, m: &Row, last: Option<&Row>, narrow: bool, cx: &mut Context<Self>) -> Div {
        let (c, now) = (Theme::of(cx).c, now_ms());
        let icon = |name: &'static str| kit::icon(name, tokens::ICON, c.fg_muted);
        let mut rows: Vec<AnyElement> = Vec::new();
        let time = when_line(m, now);
        if !time.is_empty() {
            let row = look::side_row("side-time", icon("calendar"), time, true, &c);
            rows.push(match calendar_url(m) {
                Some(url) => row.on_click(move |_, _, cx| cx.open_url(&url)).into_any_element(),
                None => row.cursor_default().into_any_element(),
            });
        }
        if let Some(url) = call_url(m, now) {
            let row = look::side_row("side-call", icon("link"), "Video call", true, &c);
            rows.push(row.on_click(move |_, _, cx| cx.open_url(&url)).into_any_element());
        }
        let room = text(m, "room").trim().to_string();
        if !room.is_empty() {
            let row = look::side_row("side-room", icon("home"), room, true, &c).cursor_default();
            rows.push(row.into_any_element());
        }
        if self.is_series(m, cx) {
            let members = series_of(self.meetings(cx), m);
            let mut all = members.clone();
            all.push(m.clone());
            let line = rhythm(&all, Some(m));
            let often = line.split(" at ").next().filter(|_| line.starts_with("Every"));
            let label = often.unwrap_or("All meetings like this").to_string();
            let of = m.clone();
            let row = look::side_row("side-series", icon("sync"), label, true, &c);
            rows.push(
                row.on_click(cx.listener(move |p, _, window, cx| p.open_series(&of, window, cx)))
                    .into_any_element(),
            );
        }
        let people: Vec<AnyElement> = people_of(m)
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let name = display_name(p);
                let (page, who) = (cx.weak_entity(), p.clone());
                let row = look::side_row(("side-person", i), look::face(&name), name, true, &c);
                let button = gpui_kit::component::button::Button::new(("side-person-menu", i))
                    .ghost()
                    .small()
                    .p_0()
                    .w_full()
                    .child(row.mx_0().w_full());
                // What waits is looked up when the menu opens.
                let button = button.dropdown_menu_with_anchor(Anchor::TopRight, move |m, window, cx| {
                    let entries = page.update(cx, |p, cx| p.person_menu(&who, cx)).unwrap_or_default();
                    menu::fill(m, &entries, window, cx)
                });
                div().mx(-tokens::SPACE_8).child(button).into_any_element()
            })
            .collect();
        let decided = last.map(|m| {
            let said = list_of(text(m, "decisions"));
            let rows = said.into_iter().filter(|d| !d.trim().is_empty()).take(LAST).enumerate();
            let rows: Vec<AnyElement> = rows
                .map(|(i, d)| {
                    let (k, words) = (key(m), d.trim().to_string());
                    look::side_row(("side-last", i), icon("check"), words.clone(), true, &c)
                        .on_click(cx.listener(move |p, _, window, cx| {
                            p.open_decision(k.clone(), words.clone(), window, cx);
                        }))
                        .into_any_element()
                })
                .collect();
            let day = starts(m).map(|s| day_long(s, now)).unwrap_or_default();
            (format!("Last time, {day}"), rows)
        });
        let links: Vec<AnyElement> = links_of(m)
            .into_iter()
            .filter(|(_, url)| !is_call(url))
            .enumerate()
            .map(|(i, (title, url))| {
                look::side_row(("side-link", i), icon("file"), title, true, &c)
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .into_any_element()
            })
            .collect();
        let part = |label: String, rows: Vec<AnyElement>| (!rows.is_empty()).then(|| look::side_group(label, rows, &c));
        look::side(narrow)
            .children(part("Properties".into(), rows))
            .children(part("People".into(), people))
            .children(decided.and_then(|(label, rows)| part(label, rows)))
            .children(part("Links".into(), links))
    }

    // The way to a direct message with somebody, from the Slack chats Mordin reads.
    pub(super) fn slack_of(&self, name: &str, cx: &App) -> Option<String> {
        let chats = self.hub.read(cx).rows("chats");
        let dm = live(chats).find(|r| text(r, "kind") == "dm" && super::rules::same_name(text(r, "name"), name))?;
        Some(text(dm, "url").to_string()).filter(|url| url.starts_with("https://"))
    }
}
