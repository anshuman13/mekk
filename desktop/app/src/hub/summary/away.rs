// Replies while you are away: the days, who to ask meanwhile, who never gets one and where, with a try before it starts, and
// what went out. The settings are Mordin's (docs/autopilot.md).
use gpui_kit::component::calendar::Date;
use gpui_kit::component::date_picker::DatePickerState;
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};
use tilework_gpui::{Button, Field, Modal};

use super::Summary;
use crate::hub::home::sentence;
use crate::hub::look;
use crate::hub::tasks::add::names;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, tokens};
use crate::time::{day_text, now_ms, stamp};

const WINDOW_W: Pixels = px(520.);
const NOBODY: &str = "Nobody";
const DIRECT: &str = "Direct messages";

#[derive(Default)]
pub struct Away {
    // The settings as Mordin has them, None until they are read.
    pub set: Option<Value>,
    pub failed: Option<String>,
    pub open: bool,
    busy: bool,
    days: Option<Entity<DatePickerState>>,
    backup: String,
    never: Vec<String>,
    // The channels too.
    channels: bool,
}

impl Away {
    pub fn on(&self) -> bool {
        self.set.as_ref().is_some_and(|s| s["mode"] == "away")
    }

    // It is a try: nobody gets a reply.
    pub fn trying(&self) -> bool {
        self.set.as_ref().is_some_and(|s| s["config"]["dry_run"] != false)
    }

    // Its days are set, and they are not over.
    pub fn is_set(&self) -> bool {
        self.on()
            || self
                .set
                .as_ref()
                .is_some_and(|s| s["config"]["auto_send"] == true && !self.until().is_empty())
    }

    pub fn until(&self) -> String {
        let to = self.set.as_ref().and_then(|s| s["config"]["away"]["to"].as_str());
        to.map_or_else(String::new, |to| {
            if to.is_empty() {
                String::new()
            } else {
                day_text(to, now_ms())
            }
        })
    }

    fn replies(&self) -> &[Value] {
        self.set
            .as_ref()
            .and_then(|s| s["replies"].as_array())
            .map_or(&[], Vec::as_slice)
    }

    pub fn sent(&self) -> usize {
        self.replies().iter().filter(|r| r["status"] == "sent").count()
    }
}

fn words(list: &[String]) -> String {
    if list.is_empty() {
        NOBODY.into()
    } else {
        list.join(", ")
    }
}

impl Summary {
    pub(super) fn read_away(&mut self, cx: &mut Context<Self>) {
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.hub_autopilot() }).await;
            let _ = this.update(cx, |s, cx| {
                match got {
                    Ok(set) => (s.away.set, s.away.failed) = (Some(set), None),
                    Err(why) => s.away.failed = Some(why),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // The window with what is set now.
    pub(super) fn open_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let config = self.away.set.as_ref().map(|s| s["config"].clone()).unwrap_or_default();
        let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        self.away.backup = word(&config["away"]["backup"]);
        self.away.never = config["escalate"].as_array().into_iter().flatten().map(word).collect();
        self.away.channels = config["channels"].as_array().is_none_or(|c| !c.is_empty());
        let from = word(&config["away"]["from"]).parse().ok();
        let to = word(&config["away"]["to"]).parse().ok();
        self.away.days = Some(cx.new(|cx| {
            let mut state = DatePickerState::range(window, cx).date_format("%-d %b %Y");
            if from.is_some() && to.is_some() {
                state.set_date(Date::Range(from, to), window, cx);
            }
            state
        }));
        self.away.open = true;
        cx.notify();
    }

    fn save_away(&mut self, patch: Value, says: String, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.away.busy, true) {
            return;
        }
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.hub_set_autopilot(&patch) }).await;
            let _ = this.update(cx, |s, cx| {
                s.away.busy = false;
                match got {
                    Ok(set) => {
                        s.away.set = Some(set);
                        s.away.open = false;
                        s.note = Some(says);
                    }
                    // The window stays, and what is running goes on as it was.
                    Err(why) => s.note = Some(sentence(&why)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // Without `real` it is a try: Mordin writes what it would send, and nobody gets it.
    fn start_away(&mut self, real: bool, cx: &mut Context<Self>) {
        let Some((from, to)) = self.days(cx) else { return };
        let note = self
            .away
            .set
            .as_ref()
            .map_or(Value::Null, |s| s["config"]["away"]["note"].clone());
        let watched = self.away.set.as_ref().map_or(json!([]), |s| s["watched"].clone());
        let patch = json!({
            "enabled": true,
            "auto_send": true,
            "dry_run": !real,
            "away": { "from": from, "to": to, "backup": self.away.backup, "note": note.as_str().unwrap_or_default() },
            "escalate": self.away.never,
            "dms": true,
            "channels": if self.away.channels { watched } else { json!([]) },
        });
        let says = if real {
            format!("Mordin replies until {}", day_text(&to, now_ms()))
        } else {
            "It is a try, nobody gets a reply".to_owned()
        };
        self.save_away(patch, says, cx);
    }

    // Mordin goes on reading and drafting.
    pub(super) fn stop_away(&mut self, cx: &mut Context<Self>) {
        self.save_away(json!({ "auto_send": false }), "Mordin has stopped".into(), cx);
    }

    fn days(&self, cx: &App) -> Option<(String, String)> {
        match self.away.days.as_ref()?.read(cx).date() {
            Date::Range(Some(from), Some(to)) => Some((from.to_string(), to.to_string())),
            _ => None,
        }
    }

    pub(super) fn away_window(&self, cx: &mut Context<Self>) -> Option<Modal> {
        let days = self.away.days.as_ref().filter(|_| self.away.open)?;
        let me = cx.weak_entity();
        let set = move |label: String, on: bool, act: Box<dyn Fn(&mut Away)>| {
            let me = me.clone();
            Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |s, cx| {
                    act(&mut s.away);
                    cx.notify();
                });
            })
        };
        let people = names(self.hub.read(cx));
        let mut backup = vec![set(
            NOBODY.into(),
            self.away.backup.is_empty(),
            Box::new(|a| a.backup.clear()),
        )];
        let mut never = vec![set(
            NOBODY.into(),
            self.away.never.is_empty(),
            Box::new(|a| a.never.clear()),
        )];
        for name in people {
            let (one, two) = (name.clone(), name.clone());
            let on = self.away.backup == name;
            backup.push(set(name.clone(), on, Box::new(move |a| a.backup.clone_from(&one))));
            let on = self.away.never.contains(&name);
            never.push(set(
                name,
                on,
                Box::new(move |a| {
                    if a.never.contains(&two) {
                        a.never.retain(|n| *n != two);
                    } else {
                        a.never.push(two.clone());
                    }
                }),
            ));
        }
        let watched = self
            .away
            .set
            .as_ref()
            .and_then(|s| s["watched"].as_array().cloned())
            .unwrap_or_default();
        let watched: Vec<String> = watched
            .iter()
            .filter_map(|w| Some(format!("#{}", w.as_str()?)))
            .collect();
        let mut places = vec![set(
            DIRECT.into(),
            !self.away.channels,
            Box::new(|a| a.channels = false),
        )];
        if !watched.is_empty() {
            let label = format!("{DIRECT} and {}", watched.join(", "));
            places.push(set(label, self.away.channels, Box::new(|a| a.channels = true)));
        }
        let pick =
            |id: &'static str, now: String, entries: Vec<Entry>| menu::select(id, now, std::rc::Rc::new(entries));
        let ready = self.days(cx).is_some() && !self.away.busy;
        let close = cx.listener(|s, _: &ClickEvent, _, cx| {
            s.away.open = false;
            cx.notify();
        });
        let go = |id: &'static str, label: &'static str, real: bool| {
            let act = on(cx, move |s: &mut Self, _, cx| s.start_away(real, cx));
            Button::new(id, label)
                .disabled(!ready)
                .on_click(move |_, window, cx| act(window, cx))
        };
        let place = if self.away.channels && !watched.is_empty() {
            format!("{DIRECT} and {}", watched.join(", "))
        } else {
            DIRECT.into()
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(Field::date("Days", days).placeholder("From and to"))
            .child(Field::new(
                "Who to ask meanwhile",
                pick(
                    "away-backup",
                    if self.away.backup.is_empty() {
                        NOBODY.into()
                    } else {
                        self.away.backup.clone()
                    },
                    backup,
                ),
            ))
            .child(Field::new(
                "Never gets a reply",
                pick("away-never", words(&self.away.never), never),
            ))
            .child(Field::new("Where", pick("away-where", place, places)));
        Some(
            Modal::new("away", "Reply for me while I am away", close)
                .text("Urgent messages wait for you")
                .width(WINDOW_W)
                .child(body)
                .button(go("away-try", "Try it first", false))
                .button(go("away-start", "Start", true).primary()),
        )
    }

    // What went out for you, and what was left for you.
    pub(super) fn sent_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let out = div()
            .child(look::title("Sent for you", c))
            .child(super::under("What Mordin replied while you are away", c));
        let trying = self.away.trying();
        let (sent, left): (Vec<&Value>, Vec<&Value>) = self
            .away
            .replies()
            .iter()
            .partition(|r| r["status"] == "sent" || r["status"] == "dry");
        let now = now_ms();
        let row = |i: usize, r: &Value, words: String, who: String| {
            let word = |k: &str| r[k].as_str().unwrap_or_default().to_owned();
            let url = word("url");
            let at = r["at"].as_i64().map(|at| stamp(at, now)).unwrap_or_default();
            let el = look::tall(SharedString::from(format!("sent-{i}-{}", word("id"))), c)
                .child(look::two(words, who, c))
                .child(look::fact(at, c.fg_muted));
            if url.starts_with("https://") {
                el.cursor_pointer()
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .into_any_element()
            } else {
                el.into_any_element()
            }
        };
        let word = |r: &Value, k: &str| r[k].as_str().unwrap_or_default().to_owned();
        let left: Vec<AnyElement> = left
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let why = sentence(&word(r, "why"));
                let failed = if r["trying"] == true {
                    ", Mordin tries again"
                } else {
                    ""
                };
                row(
                    i,
                    r,
                    if why.is_empty() { "Left for you".into() } else { why },
                    format!("{}{failed}", word(r, "who")),
                )
            })
            .collect();
        let sent: Vec<AnyElement> = sent
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let only = if r["status"] == "dry" { ", not sent, a try" } else { "" };
                row(i + 100, r, word(r, "text"), format!("to {}{only}", word(r, "who")))
            })
            .collect();
        let none = sent.is_empty() && left.is_empty();
        let says = match (&self.away.failed, &self.away.set) {
            (Some(why), _) => sentence(why),
            (None, None) => "Reading…".into(),
            _ if self.away.on() => "Nothing yet".into(),
            _ => "Nothing yet, replies are off".into(),
        };
        let try_line = (self.away.is_set() && trying)
            .then(|| super::under("It is a try: Mordin writes the replies here, and nobody gets them", c));
        let _ = cx;
        out.children(try_line)
            .children((!left.is_empty()).then(|| look::sect("Left for you", "", c)))
            .children(left)
            .children((!sent.is_empty()).then(|| look::sect("Sent", "", c)))
            .children(sent)
            .children(none.then(|| {
                div()
                    .pt(tokens::SPACE_24)
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(c.fg_muted)
                    .child(says)
            }))
    }

    // The way to it in the side column.
    pub(super) fn away_rows(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let icon = |name: &'static str| crate::theme::kit::icon(name, tokens::ICON, c.fg_muted);
        let _ = Theme::of(cx);
        let opens = cx.listener(|s, _: &ClickEvent, window, cx| s.open_away(window, cx));
        if self.away.set.is_none() {
            return Vec::new();
        }
        if !self.away.is_set() {
            let row = look::side_row("away-set", icon("history"), "Set up replies", false, c).on_click(opens);
            return vec![row.into_any_element()];
        }
        let until = self.away.until();
        let says = if self.away.trying() {
            format!("A try until {until}")
        } else {
            format!("Mordin replies until {until}")
        };
        let n = self.away.sent();
        let sent = if n == 1 {
            "1 reply sent".to_owned()
        } else {
            format!("{n} replies sent")
        };
        vec![
            look::side_row("away-set", icon("history"), says, true, c)
                .on_click(opens)
                .into_any_element(),
            look::side_row("away-sent", icon("comment"), sent, true, c)
                .on_click(cx.listener(|s, _, _, cx| s.show(super::Tab::Sent, cx)))
                .into_any_element(),
            look::side_row("away-stop", icon("close"), "Stop replying", true, c)
                .on_click(cx.listener(|s, _, _, cx| s.stop_away(cx)))
                .into_any_element(),
        ]
    }
}
