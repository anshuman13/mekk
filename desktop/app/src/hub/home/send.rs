// The reply to an ask: written in its card, then sent a few seconds after Send, so Undo can still stop it. The phone has
// the same in SendWait.kt.
use std::time::Duration;

use gpui_kit::{Context, Task, Window};
use hubstore::sync::{Row, text};
use serde_json::Value;

use super::ask_first::{AskFirst, to_ask};
use super::{Home, Said};
use crate::hub::rows::{key, person, who};
use crate::store::UNDO;

const NEEDS_YOU: &str = "needs-you";
const SETTLED: Duration = Duration::from_secs(60);

#[derive(PartialEq, Eq)]
pub enum Stage {
    Waits,
    Goes,
    // One of several that got the same reply, or a question whose reply does not say so yet. A single reply leaves Home.
    Sent,
    Failed(String),
}

pub struct Sending {
    pub row: Row,
    pub text: String,
    edited: bool,
    // The question that goes out in place of the reply, which stays.
    pub asks: Option<AskFirst>,
    pub stage: Stage,
    // The one that comes after it in Needs you.
    pub next: Option<String>,
    _wait: Task<()>,
}

// Slack takes a reply to any ask, mail only to one the hub knows the thread of.
pub fn can_reply(r: &Row) -> bool {
    matches!(text(r, "status"), "open" | "suggested")
        && (text(r, "source") == "slack" || (text(r, "source") == "gmail" && text(r, "id").starts_with("gmail:")))
}

// The reply that can be sent as it is: the draft, else the first of the hub's suggestions.
pub fn draft_of(r: &Row) -> Option<String> {
    if !can_reply(r) {
        return None;
    }
    let draft = text(r, "draft");
    if !draft.is_empty() {
        return Some(draft.to_owned());
    }
    let list: Vec<Value> = serde_json::from_str(text(r, "solutions")).ok()?;
    let whole = |v: &Value| v["label"].is_string().then(|| v["draft"].as_str().map(str::to_owned))?;
    list.iter().find_map(whole).filter(|t| !t.is_empty())
}

// The draft assumes an answer only you can give.
pub fn you_decide(r: &Row) -> bool {
    text(r, "tags").split(' ').any(|t| t == NEEDS_YOU)
}

impl Home {
    pub(super) fn sending(&self, row: &str) -> Option<&Sending> {
        self.sending.iter().find(|s| key(&s.row) == row)
    }

    // It is on its way out, so it does not wait for you any more.
    pub(super) fn is_going(&self, k: &str) -> bool {
        let row = k.strip_prefix("task:").and_then(|row| self.sending(row));
        row.is_some_and(|s| !matches!(s.stage, Stage::Failed(_)))
            || self.batch_of(k).is_some_and(|b| b.leaving().next().is_some())
    }

    // Opens the reply in its field: what was not sent, else what was typed before, else the draft.
    pub(super) fn open_reply(&mut self, r: &Row, window: &mut Window, cx: &mut Context<Self>) {
        let draft = draft_of(r).unwrap_or_default();
        self.reply.fill(format!("home-reply:{}", key(r)), &draft, window, cx);
        if let Some(failed) = self.sending(&key(r)).map(|s| s.text.clone()) {
            self.reply.put(&failed, &draft, window, cx);
        }
        self.writing = Some(r.clone());
        self.writing_all = None;
        cx.notify();
    }

    // Another one shows: what was typed is kept for when it is opened again.
    pub(super) fn stash_reply(&mut self, cx: &mut Context<Self>) {
        let (one, all) = (self.writing.take(), self.writing_all.take());
        if one.is_some() || all.is_some() {
            self.reply.stash(cx);
        }
    }

    // What is in the field goes out.
    pub(super) fn send_written(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.reply.text(cx).trim().to_owned();
        let Some(row) = self.writing.clone().filter(|_| !typed.is_empty()) else {
            return;
        };
        self.reply.clear(window, cx);
        self.writing = None;
        self.go_out(row, typed, None, cx);
    }

    // Like Send it waits for Undo first.
    pub(super) fn ask_first(&mut self, row: Row, body: String, cx: &mut Context<Self>) {
        if let Some(asks) = to_ask(&row, &body) {
            self.go_out(row, body, Some(asks), cx);
        }
    }

    pub(super) fn go_out(&mut self, row: Row, body: String, asks: Option<AskFirst>, cx: &mut Context<Self>) {
        let k = key(&row);
        // One reply of an ask is on its way at a time.
        if self.is_going(&format!("task:{k}")) {
            return;
        }
        self.forget_failed(&k);
        self.sending.retain(|s| key(&s.row) != k);
        let next = self.after_key(&format!("task:{k}"), cx);
        let wait = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO).await;
            let _ = this.update(cx, |h, cx| h.deliver(&k, cx));
        });
        self.sending.push(Sending {
            edited: draft_of(&row).as_deref() != Some(body.as_str()),
            row,
            text: body,
            asks,
            stage: Stage::Waits,
            next,
            _wait: wait,
        });
        cx.notify();
    }

    // Undo while it waits: its words are in the field again.
    pub(super) fn take_back(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        let waits = |s: &Sending| key(&s.row) == k && s.stage == Stage::Waits;
        let Some(at) = self.sending.iter().position(waits) else {
            return;
        };
        let s = self.sending.remove(at);
        self.open_reply(&s.row, window, cx);
        if s.asks.is_none() {
            let draft = draft_of(&s.row).unwrap_or_default();
            self.reply.put(&s.text, &draft, window, cx);
        }
        cx.notify();
    }

    // Undo on Home, where the reply has no field.
    pub(super) fn hold_back(&mut self, k: &str, cx: &mut Context<Self>) {
        self.sending.retain(|s| key(&s.row) != k || s.stage != Stage::Waits);
        cx.notify();
    }

    fn deliver(&mut self, k: &str, cx: &mut Context<Self>) {
        let mut waits = self.sending.iter_mut().filter(|s| key(&s.row) == k);
        let Some(s) = waits.find(|s| s.stage == Stage::Waits) else {
            return;
        };
        s.stage = Stage::Goes;
        let (row, body, edited, asks) = (s.row.clone(), s.text.clone(), s.edited, s.asks.is_some());
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let ask = row.clone();
            let got = cx.background_executor().spawn(async move {
                if asks {
                    api.hub_ask_first(&ask, &body)
                } else {
                    api.hub_reply(&ask, &body, edited)
                }
            });
            let got = got.await;
            let _ = this.update(cx, |h, cx| h.delivered(&row, got, cx));
        })
        .detach();
        cx.notify();
    }

    // By then the hub has closed the ask; a new question in the same thread opens it again.
    pub(super) fn forget_sent(&self, k: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLED).await;
            let _ = this.update(cx, |h, cx| {
                h.sent.retain(|s| *s != k);
                cx.notify();
            });
        })
        .detach();
    }

    fn delivered(&mut self, row: &Row, got: Result<(), String>, cx: &mut Context<Self>) {
        let k = key(row);
        let Some(at) = self.sending.iter().position(|s| key(&s.row) == k) else {
            return;
        };
        match got {
            Ok(()) if self.sending[at].asks.is_some() => self.sending[at].stage = Stage::Sent,
            Ok(()) => {
                let to = if text(row, "source") == "slack" {
                    "in Slack"
                } else {
                    "by mail"
                };
                self.say_done(&format!("task:{k}"), format!("Sent to {} {to}", person(row)), None, cx);
                self.sending.remove(at);
                self.sent.push(k.clone());
                self.forget_sent(k, cx);
            }
            Err(why) => {
                // The page that shows it says so itself.
                let shows = self.on_needs && self.inbox.sel.as_deref() == Some(&format!("task:{k}"));
                if !shows {
                    cx.emit(Said {
                        text: format!("{} did not get the reply", who(row)),
                        back: None,
                    });
                }
                self.sending[at].stage = Stage::Failed(why);
            }
        }
        self.hub.update(cx, |h, cx| h.sync(cx));
        cx.notify();
    }

    // The question is out. Its reply can go once the draft here says so, or when the hub does not answer.
    pub(super) fn see_asked(&mut self, cx: &mut Context<Self>) {
        let hub = self.hub.read(cx);
        let says_so = |s: &Sending| {
            let row = hub.rows("items").iter().find(|r| key(r) == key(&s.row));
            row.and_then(AskFirst::of).is_none_or(|a| a.is_asked())
        };
        let over = |s: &Sending| s.asks.is_some() && s.stage == Stage::Sent && (hub.unsynced.is_some() || says_so(s));
        self.sending.retain(|s| !over(s));
    }
}
