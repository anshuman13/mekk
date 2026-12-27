// A chat that calls look_at_page never reads a key or an amount you hid.
use std::path::Path;

use gpui_kit::{App, Entity, TestAppContext, VisualTestContext, WindowAppearance};
use serde_json::{Value, json};

use super::quick::QuickEntry;
use super::{Shell, wake};
use crate::net::{Api, StreamEvent};
use crate::protocol::parse_message;
use crate::settings::prefs::{self, Prefs};
use crate::sidebar::Page;
use crate::store::{LookAtPage, Store};
use crate::theme::Theme;

// A port nothing listens on, so the window never reaches a real server.
pub const NOWHERE: &str = "http://127.0.0.1:9";

// All that a window needs of the app.
pub fn store(dir: &Path, cx: &mut App) -> Entity<Store> {
    gpui_kit::init(cx);
    cx.set_global(crate::held::Unsaved::open(dir));
    prefs::apply(Prefs::load(dir), cx);
    Theme::follow(WindowAppearance::Dark, cx);
    wake::stand(true, true, cx);
    Store::connect(Api::new(NOWHERE), "", cx)
}

fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    cx.executor().allow_parking();
    let dir = std::env::temp_dir().join(format!("agentview-open-file-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = cx.update(|cx| store(&dir, cx));
    let (shell, cx) = cx.add_window_view(|window, cx| Shell::new(store, QuickEntry::default(), dir, window, cx));
    say(
        &shell,
        &json!({ "type": "init", "state": {
            "session": { "id": "c1", "cwd": "/tmp/repo" }, "events": [], "earlier": 0,
        } }),
        cx,
    );
    (shell, cx)
}

fn say(shell: &Entity<Shell>, msg: &Value, cx: &mut VisualTestContext) {
    let msg = parse_message(&msg.to_string()).expect("message");
    let store = shell.read_with(cx, |s, _| s.store.clone());
    store.update(cx, |s, cx| s.take(StreamEvent::Message(Box::new(msg)), cx));
    cx.run_until_parked();
}

fn go(shell: &Entity<Shell>, page: Page, cx: &mut VisualTestContext) {
    let sidebar = shell.read_with(cx, |s, _| s.sidebar.clone());
    sidebar.update(cx, |b, cx| b.open_page(page, cx));
    cx.run_until_parked();
}

// The answer the server gets for a look by `chat`; the window shows c1.
fn look(shell: &Entity<Shell>, chat: &str, cx: &mut VisualTestContext) -> Value {
    let ask = LookAtPage {
        id: "p1".into(),
        chat: chat.into(),
        picture: false,
    };
    let said = shell.read_with(cx, |s, cx| s.told_page(&ask, cx));
    serde_json::to_value(said).unwrap()
}

fn has(answer: &Value, parts: &[&str]) {
    let text = answer["text"].as_str().expect("the text");
    for part in parts {
        assert!(text.contains(part), "no {part:?} in:\n{text}");
    }
}

#[gpui_kit::test]
fn a_stock_reads_without_what_you_hold_while_amounts_are_hidden(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    go(&shell, Page::Finance, cx);
    let finance = shell.read_with(cx, |s, _| s.finance.clone());
    let set = |shown: bool, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            finance.update(cx, |f, cx| {
                f.open("ACME".into(), window, cx);
                f.set_mine(shown, cx);
                f.data.data = serde_json::from_value(json!({ "holdings": [
                    { "accountId": "a", "symbol": "ACME", "name": "Acme", "currency": "USD", "quantity": 7319.0,
                      "valueLocal": 80509.0, "valueNok": 80509.0 }
                ] }))
                .unwrap();
                f.stock.data = serde_json::from_value(json!({
                    "entry": { "symbol": "ACME", "name": "Acme", "currency": "USD" },
                    "bars": [{ "day": "2999-01-01", "close": 10.0 }, { "day": "2999-01-02", "close": 11.0 }],
                }))
                .unwrap();
            });
        });
        look(&shell, "c1", cx)
    };
    let hidden = set(false, cx);
    assert_eq!(hidden["page"], "Finance, ACME");
    has(
        &hidden,
        &[
            "Open stock or instrument: ACME\n",
            "from 10 on 2999-01-01 to 11 on 2999-01-02 (+10.0%)",
        ],
    );
    assert!(!hidden["text"].as_str().unwrap().contains("7319"), "{hidden}");
    has(&set(true, cx), &["7319"]);
}

#[gpui_kit::test]
fn settings_leave_out_the_key_that_is_typed(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    go(&shell, Page::Settings, cx);
    let settings = shell.read_with(cx, |s, _| s.settings.clone());
    for group in crate::settings::GROUPS {
        cx.update(|window, cx| {
            settings.update(cx, |s, cx| {
                s.open(group, window, cx);
                s.key.update(cx, |k, cx| k.set_value("typed-secret", window, cx));
            });
        });
        let page = look(&shell, "c1", cx);
        assert_eq!(page["page"], format!("Settings, {group}"));
        assert!(!page.to_string().contains("typed-secret"), "{page}");
        if group == "Accounts" {
            has(&page, &["OpenRouter key: not set\n"]);
        }
    }
}
