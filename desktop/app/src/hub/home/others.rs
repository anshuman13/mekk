// The cards of the brief about chats: those that wait on another Mac, and what failed or was built on any of them. The
// server of the Mac in use knows them all (server/src/integrations/waiting/card.ts).
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use serde::Deserialize;

use super::Home;
use super::first::{Kind, sentence};
use super::inbox::{Card, Parts, chat_like, foot, small};
use super::rules::Line;
use crate::shell::away;
use crate::store::Go;
use crate::theme::press::{Look, filled, pill, press};
use crate::theme::{Colors, kit, tokens};
use crate::time::{clock, now_ms};

const DETAIL_H: Pixels = px(200.);
const DAY: i64 = 24 * 3_600_000;
// An answered card stays away until the answer has reached its Mac. The server says for a minute that one did not.
const ANSWERED: i64 = 70_000;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CardButton {
    id: String,
    label: String,
    #[serde(default)]
    open: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OtherChat {
    chat: String,
    title: String,
    from: String,
    row: String,
    request: String,
    head: String,
    text: String,
    detail: Option<String>,
    #[serde(default)]
    code: bool,
    buttons: Vec<CardButton>,
}

// One on the Mac in use has no address.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Ended {
    chat: String,
    title: String,
    line: String,
    at: i64,
    from: Option<String>,
    #[serde(default)]
    run: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Elsewhere {
    rows: Vec<OtherChat>,
    failed: Vec<Ended>,
    built: Vec<Ended>,
}

impl Elsewhere {
    fn failed(&self, key: &str) -> Option<&Ended> {
        let id = key.strip_prefix("failed:")?;
        self.failed.iter().find(|e| e.chat == id)
    }

    fn built(&self, key: &str) -> Option<&Ended> {
        let id = key.strip_prefix("built:")?;
        self.built.iter().find(|e| e.run == id)
    }
}

// Asks for a chat on the Mac at this address. run: the build whose page shows, empty for the chat alone.
pub struct OpenElsewhere {
    pub mac: String,
    pub chat: String,
    pub run: String,
}

#[derive(Default)]
pub struct Others {
    got: Option<Elsewhere>,
    reading: bool,
    // They changed since they were read.
    pub late: bool,
    // When a request of theirs was answered here.
    answered: HashMap<String, i64>,
}

impl Others {
    pub fn unread(&self) -> bool {
        self.got.is_none() || self.late
    }

    pub fn forget(&mut self) {
        let now = now_ms();
        self.answered.retain(|_, at| now - *at < ANSWERED);
    }
}

// Whether a line is about a chat, so what the server knows of the other Macs is needed.
pub fn asks_for(l: &Line) -> bool {
    ["chat:", "failed:", "built:"].iter().any(|k| l.key.starts_with(k))
}

impl Home {
    pub(super) fn read_others(&mut self, cx: &mut Context<Self>) {
        let t = self.now(cx);
        if self.others.reading || !Self::brief_lines(&t).iter().any(asks_for) {
            return;
        }
        self.others.reading = true;
        self.others.late = false;
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.waits_elsewhere() }).await;
            let _ = this.update(cx, |h, cx| {
                h.others.reading = false;
                // Without an answer what was read before stays.
                let next = got.ok().or_else(|| h.others.got.clone()).unwrap_or_default();
                h.others.forget();
                if h.others.got.as_ref() != Some(&next) {
                    h.others.got = Some(next);
                }
                if h.others.late {
                    h.read_others(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    // A chat that waits on another Mac and was not answered here.
    fn other_chat(&self, key: &str, cx: &App) -> Option<&OtherChat> {
        let id = key.strip_prefix("chat:")?;
        let store = self.store.read(cx);
        let answered = |r: &OtherChat| {
            store.not_sent(&r.request).is_none()
                && (store.held(&r.request).is_some()
                    || self
                        .others
                        .answered
                        .get(&r.request)
                        .is_some_and(|at| now_ms() - at < ANSWERED))
        };
        let rows = self.others.got.iter().flat_map(|o| &o.rows);
        rows.into_iter().find(|r| r.chat == id && !answered(r))
    }

    // The card a line of the brief leads to. One of the Mac in use is named by its saved chat.
    pub(super) fn card_key(&self, l: &Line, cx: &App) -> String {
        let id = l.key.strip_prefix("chat:");
        let calls = self.needs.read(cx).calls().unwrap_or_default();
        id.and_then(|id| calls.iter().find(|c| c.chat == id))
            .map_or_else(|| l.key.clone(), |c| format!("chat:{}", c.row))
    }

    pub(super) fn waiting_titles(&self, cx: &App) -> Vec<(String, String)> {
        let calls = self.needs.read(cx).calls().unwrap_or_default().iter();
        let rows = self.others.got.iter().flat_map(|o| &o.rows);
        calls
            .map(|c| (c.chat.clone(), c.title.clone()))
            .chain(rows.map(|r| (r.chat.clone(), r.title.clone())))
            .collect()
    }

    // What a line of the brief is about when only the brief makes it a card.
    pub(super) fn other_kind(&self, key: &str, cx: &App) -> Option<Kind> {
        let got = self.others.got.as_ref()?;
        if self.other_chat(key, cx).is_some() {
            return Some(Kind::Chat);
        }
        let failed = got.failed(key).map(|_| Kind::Failed);
        failed.or_else(|| got.built(key).map(|_| Kind::Built))
    }

    pub(super) fn other_card(&self, k: &str, cx: &App) -> Option<Card> {
        if let Some(r) = self.other_chat(k, cx) {
            let line = format!("{} waits on another Mac", r.title);
            return Some(chat_like(r.head.clone(), &r.title, line, r.text.clone(), 0));
        }
        let got = self.others.got.as_ref()?;
        let (e, does) = match (got.failed(k), got.built(k)) {
            (Some(e), _) => (e, "failed"),
            (None, Some(e)) => (e, "is built"),
            _ => return None,
        };
        let said = match does {
            "failed" if e.line.is_empty() => format!("It stopped at {}.", clock(e.at)),
            "failed" => format!("It stopped at {}. {}", clock(e.at), sentence(&e.line)),
            _ if e.line.is_empty() => format!("It ended at {}.", clock(e.at)),
            _ => e.line.clone(),
        };
        let card = chat_like(format!("{} {does}", e.title), &e.title, said.clone(), said, e.at);
        Some(Card {
            mark: None,
            bad: does == "failed",
            ..card
        })
    }

    pub(super) fn other_parts(&self, k: &str, rests: bool, c: &Colors, cx: &mut Context<Self>) -> Option<Parts> {
        if let Some(r) = self.other_chat(k, cx).cloned() {
            return Some(self.chat_there(k, &r, rests, c, cx));
        }
        let got = self.others.got.as_ref()?;
        let (e, label) = match (got.failed(k), got.built(k)) {
            (Some(e), _) => (e.clone(), "Open the session"),
            (None, Some(e)) => (e.clone(), "Look at the first"),
            _ => return None,
        };
        let key = k.to_owned();
        let open = press("home-chat", label, filled, rests, cx, move |h, _, cx| {
            // You have seen it, so it does not come back.
            let now = now_ms();
            h.kept.over.insert(key.clone(), now + DAY);
            h.kept.save(now);
            h.open_on(e.from.as_deref(), &e.chat, &e.run, cx);
        });
        Some(Parts {
            later: Some((Vec::new(), None)),
            body: Some(foot([open])),
            ends: vec![],
        })
    }

    fn open_on(&self, mac: Option<&str>, chat: &str, run: &str, cx: &mut Context<Self>) {
        let mac = mac.map_or_else(|| self.store.read(cx).api().base().to_owned(), str::to_owned);
        cx.emit(OpenElsewhere {
            mac,
            chat: chat.to_owned(),
            run: run.to_owned(),
        });
    }

    fn chat_there(&self, k: &str, r: &OtherChat, rests: bool, c: &Colors, cx: &mut Context<Self>) -> Parts {
        let wait = away::answer_wait(cx);
        let last = r.buttons.len().saturating_sub(1);
        let mut buttons: Vec<AnyElement> = Vec::new();
        for (i, b) in r.buttons.iter().enumerate() {
            let look: Look = if i == last { filled } else { pill };
            let (row, button, k) = (r.clone(), b.clone(), k.to_owned());
            let id = match (b.open, b.id.as_str()) {
                (true, _) => "home-chat",
                (_, "deny") => "home-deny",
                (_, "allow") => "home-allow",
                _ if i == last => "home-pick",
                _ if i == 0 => "home-other",
                _ => "home-third",
            };
            let off = rests || (!b.open && wait.is_some());
            buttons.push(press(id, b.label.clone(), look, off, cx, move |h, _, cx| {
                if button.open {
                    h.open_on(Some(&row.from), &row.chat, "", cx);
                } else {
                    h.answer_on(&k, &row, &button, cx);
                }
            }));
        }
        let answers = r.buttons.iter().any(|b| !b.open);
        let body = div()
            .children(r.detail.clone().map(|text| detail(text, r.code, c)))
            .children(self.why_not(&r.request, c, cx))
            .child(foot(buttons))
            .children(
                wait.filter(|_| answers)
                    .map(|w| small(w, c.fg_muted).pt(tokens::SPACE_12)),
            );
        Parts {
            later: Some((Vec::new(), None)),
            body: Some(body),
            ends: vec![],
        }
    }

    // It goes out once its Undo is over, and the next thing comes up at once.
    fn answer_on(&mut self, k: &str, r: &OtherChat, b: &CardButton, cx: &mut Context<Self>) {
        let line = match b.id.as_str() {
            "allow" => format!("Allowed for {}", r.title),
            "deny" => format!("Denied for {}", r.title),
            _ => format!("{} goes on: {}", r.title, b.label),
        };
        let go = Go::Elsewhere {
            row: r.row.clone(),
            request: r.request.clone(),
            button: b.id.clone(),
        };
        let id = r.request.clone();
        let (home, store, undone) = (cx.weak_entity(), self.store.downgrade(), id.clone());
        let back = move |cx: &mut App| {
            let _ = store.update(cx, |s, cx| s.take_back(&undone, cx));
            let _ = home.update(cx, |h, cx| {
                h.others.answered.remove(&undone);
                cx.notify();
            });
        };
        self.say_done(k, line.clone(), Some(Rc::new(back)), cx);
        self.others.answered.insert(id.clone(), now_ms());
        self.store.update(cx, |s, cx| s.hold(&id, r.chat.clone(), line, go, cx));
        cx.notify();
    }
}

// What the request is about: the command Allow would run with a button that copies it, or more words.
fn detail(text: String, code: bool, c: &Colors) -> AnyElement {
    let shown = div().id("home-detail").max_h(DETAIL_H).overflow_y_scroll();
    if !code {
        let shown = shown.text_size(tokens::TEXT_SMALL).text_color(c.fg_muted);
        return shown.pt(tokens::SPACE_8).child(text).into_any_element();
    }
    let copied = text.clone();
    let copy = kit::icon_button("home-copy", "Copy", "copy", c)
        .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copied.clone())));
    kit::card(c)
        .flex()
        .flex_row()
        .items_start()
        .mt(tokens::SPACE_12)
        .px(tokens::SPACE_16)
        .py(tokens::SPACE_12)
        .gap(tokens::SPACE_8)
        .font_family(tokens::FONT_CODE)
        .text_size(tokens::TEXT_SMALL)
        .child(shown.flex_1().min_w_0().child(text))
        .child(copy)
        .into_any_element()
}
