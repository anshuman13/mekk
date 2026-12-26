// The window while its Mac does not answer.
use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use serde_json::json;

use super::away::{self, Away};
use super::open_file_tests::{go, say, state, window};
use super::{FocusComposer, Shell};
use crate::net::StreamEvent;
use crate::sidebar::Page;
use crate::store::AWAY_AFTER;

fn link(up: bool, shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let store = shell.read_with(cx, |s, _| s.store.clone());
    store.update(cx, |s, cx| {
        s.unplug();
        s.take(StreamEvent::Link(up), cx);
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn every_page_has_one_line_about_the_mac(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    link(true, &shell, cx);
    link(false, &shell, cx);
    assert!(cx.debug_bounds("away").is_none(), "a short drop flashes it");
    cx.executor().advance_clock(AWAY_AFTER);
    cx.run_until_parked();
    let pages = [
        Page::Chat,
        Page::Home,
        Page::Tasks,
        Page::Meetings,
        Page::Memory,
        Page::Travel,
        Page::GitHub,
        Page::Usage,
        Page::AllChats,
        Page::Files,
        Page::Settings,
    ];
    for page in pages {
        go(&shell, page, cx);
        assert!(cx.debug_bounds("away").is_some(), "{}", page.name());
    }
    // The page behind the line says it itself, and closes when the Mac is back.
    go(&shell, Page::Away, cx);
    assert!(cx.debug_bounds("away").is_none() && cx.debug_bounds("away-page").is_some());
    link(true, &shell, cx);
    assert_eq!(state(&shell, cx)["page"], "settings");
    assert!(cx.debug_bounds("away").is_none());
}

#[gpui_kit::test]
fn what_you_wrote_stays_in_the_box_while_the_mac_is_away(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    let ask = json!({ "type": "pending", "request": {
        "kind": "permission", "id": "p1", "toolName": "Bash", "title": "Run a command",
        "input": { "command": "ls" }, "canAlwaysAllow": true,
    } });
    link(true, &shell, cx);
    say(&shell, &ask, cx);
    link(false, &shell, cx);
    cx.executor().advance_clock(AWAY_AFTER);
    cx.run_until_parked();
    shell.update_in(cx, |s, window, cx| s.focus_composer(&FocusComposer, window, cx));
    cx.simulate_input("Close at 13");
    cx.simulate_keystrokes("enter");
    assert_eq!(state(&shell, cx)["composer"], "Close at 13");
    let chat = shell.read_with(cx, |s, _| s.transcript.clone());
    chat.update(cx, |t, cx| t.allow(false, cx));
    cx.run_until_parked();
    let store = shell.read_with(cx, |s, _| s.store.clone());
    assert!(
        store.read_with(cx, |s, _| s.held("p1").is_none()),
        "the answer left its card"
    );
    assert!(cx.debug_bounds("ask-wait").is_some());
}

#[gpui_kit::test]
fn mordins_mac_is_named_on_his_pages_alone(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    link(true, &shell, cx);
    let hub = shell.read_with(cx, |s, _| s.hub.clone());
    hub.update(cx, |h, cx| {
        h.unsynced = Some("Mordin's Mac does not answer".into());
        cx.notify();
    });
    cx.run_until_parked();
    cx.executor().advance_clock(AWAY_AFTER);
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| away::now(cx)), Away::Mordin("Mordin's Mac".into()));
    go(&shell, Page::Tasks, cx);
    assert!(cx.debug_bounds("away").is_some());
    go(&shell, Page::Travel, cx);
    assert!(cx.debug_bounds("away").is_none());
}
