// What a chat says about the account it uses: the line above the box, with the way to the other account and back, and the
// question before its text goes to another one. The phone has the same words in chat/account
// (`shared/fixtures/account-line.json`).
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Banner, Button, Modal, Tone};

use super::Transcript;
use crate::hub::setup::ShowSettings;
use crate::protocol::{AccountName, AccountWaits, ChatEvent, ClientMessage, OnAccount};
use crate::theme::tokens;
use crate::time::{clock, day_start, local, now_ms};

const DAY: i64 = 24 * 60 * 60_000;

// None for today, else the weekday within six days and the date after that. As `dayOf` in shared/account.ts.
fn day_of(until: i64, now: i64) -> Option<String> {
    let form = match (day_start(until) - day_start(now) + DAY / 2).div_euclid(DAY) {
        ..=0 => return None,
        1..=6 => "%A",
        _ => "%-d %B",
    };
    Some(local(until).strftime(form).to_string())
}

pub fn until_time(until: i64, now: i64) -> String {
    let day = day_of(until, now).map(|d| format!("{d} ")).unwrap_or_default();
    format!("{day}{}", clock(until))
}

fn at_time(until: i64, now: i64) -> String {
    let day = day_of(until, now).map(|d| format!("on {d} ")).unwrap_or_default();
    format!("{day}at {}", clock(until))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Does {
    // Opens the question.
    Ask(AccountName),
    Back(AccountName),
    Retry(AccountName),
    SignIn(AccountName),
}

impl Does {
    fn label(&self) -> String {
        match self {
            Does::Ask(to) => format!("Go on with {}", to.name),
            Does::Back(own) => format!("Go back to {}", own.name),
            Does::Retry(_) => "Retry".into(),
            Does::SignIn(_) => "Sign in".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub warns: bool,
    pub does: Option<Does>,
}

// begins: the chat has no answer yet, or it is the page of a new one.
pub fn line(on: &OnAccount, begins: bool, now: i64) -> Option<Line> {
    let (used, own) = (&on.used.name, &on.own.name);
    let moved = on.own.id != on.used.id;
    if let Some(w) = &on.waits {
        let out = w.why == "signed_out";
        let text = match (out, begins, w.until) {
            (false, true, Some(at)) if on.both_full => {
                let until = until_time(at, now);
                format!("Both accounts are full until {until}. Mordin reads this then.")
            }
            (true, true, _) => format!("{used} is signed out. This chat starts when you are signed in."),
            (true, false, _) => format!("{used} is signed out. This chat waits."),
            (false, true, Some(at)) => format!("{used} is full. This chat starts {}.", at_time(at, now)),
            (false, true, None) => format!("{used} is full. This chat starts when it has room."),
            (false, false, Some(at)) => {
                format!(
                    "{used} is full until {}. This chat goes on by itself then.",
                    until_time(at, now)
                )
            }
            (false, false, None) => format!("{used} is full. This chat goes on by itself when it has room."),
        };
        let does = if moved {
            Some(Does::Back(on.own.clone()))
        } else if out {
            Some(Does::SignIn(on.used.clone()))
        } else {
            on.other.clone().map(Does::Ask)
        };
        return Some(Line {
            text,
            warns: true,
            does,
        });
    }
    if !moved || on.told && !on.back && on.failed.is_none() {
        return None;
    }
    let (text, does) = if on.failed.is_some() {
        let text = format!("Still on {used}. {own} did not start.");
        (text, Does::Retry(on.own.clone()))
    } else if on.back {
        let text = format!("{own} is back. This chat still uses {used}.");
        (text, Does::Back(on.own.clone()))
    } else {
        (format!("This chat uses {used}."), Does::Back(on.own.clone()))
    };
    Some(Line {
        text,
        warns: on.failed.is_some(),
        does: Some(does),
    })
}

// Under a message that waits.
pub fn goes(on: &OnAccount, now: i64) -> Option<String> {
    let w = on.waits.as_ref()?;
    Some(match w.until {
        _ if w.why == "signed_out" => "Goes when you are signed in".into(),
        Some(at) => format!("Goes {}", at_time(at, now)),
        None => format!("Goes when {} has room", on.used.name),
    })
}

// In a list of chats.
pub fn listed(w: &AccountWaits, now: i64) -> String {
    match w.until {
        _ if w.why == "signed_out" => "Waits for sign in".into(),
        Some(at) => format!("Waits until {}", until_time(at, now)),
        None => "Waits for room".into(),
    }
}

pub fn question(to: &AccountName, own: &str) -> (String, String) {
    let whose = match to.id.as_str() {
        "main" => "your personal account".into(),
        "alt" => "your work account".into(),
        _ => format!("the account {}", to.name),
    };
    (
        format!("Go on with {}?", to.name),
        format!("Everything in this chat goes to {whose} until you go back to {own}."),
    )
}

// Another account was picked in the Account menu.
pub struct MoveTo(pub AccountName);

// The question on show: the chat it is about, by its draft's key, and the account.
pub struct Asking {
    chat: String,
    to: AccountName,
    cancel: FocusHandle,
}

impl Transcript {
    fn on_account(&self, cx: &App) -> Option<OnAccount> {
        self.store.read(cx).on_account()
    }

    // Nothing was answered in the open chat.
    fn begins(&self, cx: &App) -> bool {
        let store = self.store.read(cx);
        let waits = |e: &ChatEvent| matches!(e, ChatEvent::User { queued: true, .. });
        store.fresh().is_some() || store.chats.before() == 0 && store.chats.events.iter().all(waits)
    }

    pub fn account_state(&self, cx: &App) -> serde_json::Value {
        let line = self.on_account(cx).and_then(|on| line(&on, self.begins(cx), now_ms()));
        serde_json::json!({
            "line": line.as_ref().map(|l| &l.text),
            "button": line.and_then(|l| l.does).map(|d| d.label()),
            "asks": self.asking.as_ref().map(|a| &a.to.name),
        })
    }

    pub(super) fn account_line(&self, cx: &Context<Self>) -> Option<Div> {
        let line = line(&self.on_account(cx)?, self.begins(cx), now_ms())?;
        let store = self.store.read(cx);
        // The account changes between turns only.
        let off = store.away || store.box_session().running == Some(true);
        let tone = if line.warns { Tone::Warn } else { Tone::Neutral };
        // What it waits for, or why it did not move, stays. A new chat's page has no chat to keep it for.
        let closes = !line.warns && store.fresh().is_none();
        let banner = Banner::new("account", tone, line.text);
        let banner = match closes {
            true => banner.on_close(cx.listener(|t, _, _, cx| {
                t.store.update(cx, |s, cx| s.send(ClientMessage::HideAccount, cx));
            })),
            false => banner,
        };
        let banner =
            match line.does {
                Some(does) => banner.button(Button::new("account-does", does.label()).disabled(off).on_click(
                    cx.listener(move |t, _, window, cx| match &does {
                        Does::Ask(to) => t.ask_move(to.clone(), cx),
                        Does::Back(own) | Does::Retry(own) => t.move_to(own, cx),
                        Does::SignIn(on) => t.sign_in(&on.id, window, cx),
                    }),
                )),
                None => banner,
            };
        let line = div().debug_selector(|| "account-line".into()).flex_none();
        Some(line.px(tokens::SPACE_16).pb(tokens::SPACE_8).child(banner))
    }

    // Going back to the own account never asks.
    pub(super) fn ask_move(&mut self, to: AccountName, cx: &mut Context<Self>) {
        if self.on_account(cx).is_none_or(|on| on.own.id == to.id) {
            return self.move_to(&to, cx);
        }
        self.asking = Some(Asking {
            chat: self.store.read(cx).draft_key().to_owned(),
            to,
            cancel: cx.focus_handle(),
        });
        cx.notify();
    }

    fn move_to(&mut self, to: &AccountName, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            if s.fresh().is_some() {
                s.choose_account(to, cx);
            } else {
                s.send(ClientMessage::SetAccount { account: to.id.clone() }, cx);
            }
        });
    }

    // The question was answered with yes.
    fn moves_on(&mut self, cx: &mut Context<Self>) {
        if let Some(ask) = self.asking.take() {
            self.move_to(&ask.to, cx);
        }
        cx.notify();
    }

    fn sign_in(&self, account: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = format!("claude:{account}");
        self.setup.update(cx, |s, cx| {
            cx.emit(ShowSettings("Accounts"));
            s.sign_in(&id, window, cx);
        });
    }

    pub(super) fn account_question(&self, cx: &Context<Self>) -> Option<Modal> {
        let store = self.store.read(cx);
        let ask = self.asking.as_ref().filter(|a| a.chat == store.draft_key())?;
        let (title, text) = question(&ask.to, &self.on_account(cx)?.own.name);
        let close = || {
            cx.listener(|t: &mut Self, _: &ClickEvent, _, cx| {
                t.asking = None;
                cx.notify();
            })
        };
        let yes = cx.listener(|t: &mut Self, _: &ClickEvent, _, cx| t.moves_on(cx));
        Some(
            Modal::new("account-ask", title.clone(), close())
                .text(text)
                .focus(&ask.cancel)
                .button(
                    Button::new("account-cancel", "Cancel")
                        .primary()
                        .focus(&ask.cancel)
                        .on_click(close()),
                )
                .button(Button::new("account-go", title.trim_end_matches('?').to_owned()).on_click(yes)),
        )
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use gpui_kit::TestAppContext;
    use serde_json::{Value, json};

    use super::*;
    use crate::chat::composer::ask_tests::Page;
    use crate::time::parse;

    fn cases() -> Value {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/fixtures/account-line.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn it_says_what_the_shared_cases_say() {
        let all = cases();
        let now = parse(all["now"].as_str().unwrap()).unwrap();
        for c in all["cases"].as_array().unwrap() {
            let name = &c["name"];
            let mut on = c["on"].clone();
            if let Some(at) = on["waits"]["until"].as_str().and_then(parse) {
                on["waits"]["until"] = at.into();
            }
            let on: OnAccount = serde_json::from_value(on).unwrap();
            let got = line(&on, c["begins"] == true, now);
            assert_eq!(json!(got.as_ref().map(|l| &l.text)), c["line"], "{name}");
            let warns = c.get("warns").and_then(Value::as_bool);
            assert_eq!(got.as_ref().map(|l| l.warns), warns, "{name}");
            let does = got.and_then(|l| l.does);
            assert_eq!(json!(does.as_ref().map(Does::label)), c["button"], "{name}");
            let (kind, to) = match does {
                None => (None, None),
                Some(Does::Ask(to)) => (Some("ask"), Some(to.id)),
                Some(Does::Back(to)) => (Some("back"), Some(to.id)),
                Some(Does::Retry(to)) => (Some("retry"), Some(to.id)),
                Some(Does::SignIn(to)) => (Some("sign_in"), Some(to.id)),
            };
            assert_eq!(
                (json!(kind), json!(to)),
                (c["does"].clone(), c["account"].clone()),
                "{name}"
            );
            assert_eq!(json!(goes(&on, now)), c["goes"], "{name}");
            assert_eq!(json!(on.waits.map(|w| listed(&w, now))), c["listed"], "{name}");
        }
        for q in all["questions"].as_array().unwrap() {
            let to: AccountName = serde_json::from_value(q["to"].clone()).unwrap();
            let (title, text) = question(&to, q["own"].as_str().unwrap());
            assert_eq!((json!(title), json!(text)), (q["title"].clone(), q["text"].clone()));
        }
    }

    #[gpui_kit::test]
    fn nothing_moves_before_you_say_so(cx: &mut TestAppContext) {
        let mut page = Page::at("http://127.0.0.1:9", cx);
        page.show("c1", &json!([]));
        let work = json!({ "id": "alt", "name": "Work" });
        page.say(&json!({ "type": "session", "session": { "id": "c1", "onAccount": {
            "own": work, "used": work, "other": { "id": "main", "name": "Personal" }, "waits": { "why": "signed_out" },
        } } }));
        assert!(page.cx.debug_bounds("account-line").is_some());
        let moves = |page: &mut Page<'_>| {
            let sent = page.sent().into_iter();
            sent.filter(|m| matches!(m, ClientMessage::SetAccount { .. })).count()
        };
        let personal = AccountName {
            id: "main".into(),
            name: "Personal".into(),
        };
        let ask = |page: &mut Page<'_>| {
            let to = personal.clone();
            page.chat.update(page.cx, |t, cx| t.ask_move(to, cx));
            page.cx.run_until_parked();
        };
        // A button acts when the key is let go.
        let press = |page: &mut Page<'_>, keys: &str| {
            page.cx.simulate_keystrokes(keys);
            let keystroke = Keystroke::parse("enter").unwrap();
            page.cx.simulate_event(KeyUpEvent { keystroke });
            page.cx.run_until_parked();
        };
        ask(&mut page);
        press(&mut page, "enter");
        assert_eq!(moves(&mut page), 0);
        assert!(page.chat.read_with(page.cx, |t, _| t.asking.is_none()));
        ask(&mut page);
        page.chat.update(page.cx, |t, cx| t.moves_on(cx));
        page.cx.run_until_parked();
        assert_eq!(moves(&mut page), 1);
    }
}
