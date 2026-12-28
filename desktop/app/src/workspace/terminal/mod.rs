// The terminals of a session, over `/api/terms`: a pill for each and the shown one under them. They run on while another page
// shows. ⌘J opens the page and starts one when there is none; run-in-terminal types a command into the last one.
mod grid;
mod pane;
pub mod rules;

use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Choices, IconButton};

use crate::hub::board::bar::bar_row;
use crate::net::{Api, NetResult, TermInfo};
use crate::pane::{button, failed};
use crate::theme::menu::Entry;
use crate::theme::{Theme, nothing, tokens};
use pane::{Ask, TermPane};

// What Retry does again.
#[derive(Clone)]
enum Tried {
    Open,
    New,
    Close(String),
}

struct Tab {
    pane: Entity<TermPane>,
    _asks: Subscription,
}

pub struct Terminal {
    api: Api,
    chat: String,
    tabs: Vec<Tab>,
    active: String,
    // Its page shows.
    pub open: bool,
    error: Option<(Tried, String)>,
    // The words behind the last error show.
    details: bool,
    // The list was read, so none means none.
    read: bool,
    // The shown pane takes the keys once it is drawn: a pane that is not in the window yet cannot hold them.
    grab: bool,
    // Holds the shown pane, so its focus says whether the terminal has the keys.
    pub body: FocusHandle,
    _load: Option<Task<()>>,
}

impl Terminal {
    pub fn new(api: Api, cx: &mut Context<Self>) -> Self {
        Self {
            api,
            chat: String::new(),
            tabs: Vec::new(),
            active: String::new(),
            open: false,
            error: None,
            details: false,
            read: false,
            grab: false,
            body: cx.focus_handle(),
            _load: None,
        }
    }

    // Another chat's terminals: the panes of this one close their sockets; the server keeps the shells.
    pub fn set_chat(&mut self, chat: &str, cx: &mut Context<Self>) {
        self.chat = chat.to_owned();
        self.tabs.clear();
        self.active.clear();
        self.read = false;
        self.error = None;
        self.grab = false;
        // While its page is hidden no socket is opened.
        if self.open {
            self.load(false, None, cx);
        }
        cx.notify();
    }

    // Its page came up or went. One that comes up reads what runs.
    pub fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open = open;
        if open {
            if self.tabs.is_empty() {
                self.load(false, None, cx);
            }
            self.take_keys(window, cx);
        }
    }

    // Starts one when the session has none.
    pub fn start(&mut self, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            self.load(true, None, cx);
        }
    }

    // The page has the keys from the start, so what is typed before a pane is there does not land elsewhere.
    pub fn take_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.body.contains_focused(window, cx) {
            self.body.focus(window, cx);
        }
        self.grab = true;
        cx.notify();
    }

    // Types `cmd` and Enter into the shown terminal.
    pub fn run(&mut self, cmd: &str, window: &mut Window, cx: &mut Context<Self>) {
        let line = format!("{cmd}\r");
        if !self.type_line(&line, cx) {
            self.load(true, Some(line), cx);
        }
        self.take_keys(window, cx);
    }

    fn pane(&self, cx: &App) -> Option<Entity<TermPane>> {
        let tab = self.tabs.iter().find(|t| t.pane.read(cx).info.id == self.active);
        tab.or(self.tabs.last()).map(|t| t.pane.clone())
    }

    // Types into the shown terminal, or into the last one when that has ended; false without one that runs.
    fn type_line(&mut self, line: &str, cx: &mut Context<Self>) -> bool {
        let runs = |p: &Entity<TermPane>| !p.read(cx).ended;
        let last = self.tabs.iter().rev().map(|t| &t.pane).find(|p| runs(p)).cloned();
        let Some(p) = self.pane(cx).filter(runs).or(last) else {
            return false;
        };
        self.active = p.read(cx).info.id.clone();
        p.update(cx, |p, cx| p.input(line, cx));
        true
    }

    // Lists the chat's terminals and keeps the tabs in step; with `start` an empty list starts one. `then` is typed
    // into the shown terminal once it is there.
    fn load(&mut self, start: bool, then: Option<String>, cx: &mut Context<Self>) {
        if self.chat.is_empty() {
            self.error = Some((Tried::Open, "Open a chat to start a terminal".into()));
            return;
        }
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let fetched = cx.background_spawn(async move {
            let list = api.terms(&chat)?;
            if list.is_empty() && start {
                return Ok(vec![api.create_term(&chat)?]);
            }
            NetResult::Ok(list)
        });
        self._load = Some(cx.spawn(async move |t, cx| {
            let list = fetched.await;
            let _ = t.update(cx, |t, cx| {
                match list {
                    Ok(list) => {
                        t.read = true;
                        t.error.take_if(|(tried, _)| matches!(tried, Tried::Open));
                        t.sync(list, cx);
                        if let Some(line) = then {
                            t.type_line(&line, cx);
                        }
                    }
                    Err(e) => t.error = Some((Tried::Open, format!("Could not open the terminal: {e}"))),
                }
                cx.notify();
            });
        }));
    }

    fn sync(&mut self, list: Vec<TermInfo>, cx: &mut Context<Self>) {
        // An ended one stays until it is closed, unless the server has it after all: then it gets a fresh pane.
        self.tabs.retain(|t| {
            let p = t.pane.read(cx);
            p.ended != list.iter().any(|i| i.id == p.info.id)
        });
        for info in list {
            if !self.tabs.iter().any(|t| t.pane.read(cx).info.id == info.id) {
                self.tabs.push(self.tab(info, cx));
            }
        }
        if !self.tabs.iter().any(|t| t.pane.read(cx).info.id == self.active) {
            self.active = self
                .tabs
                .last()
                .map(|t| t.pane.read(cx).info.id.clone())
                .unwrap_or_default();
        }
    }

    fn tab(&self, info: TermInfo, cx: &mut Context<Self>) -> Tab {
        let id = info.id.clone();
        let pane = cx.new(|cx| TermPane::new(&self.api, info, cx));
        let asks = cx.subscribe(&pane, move |t, _, ask: &Ask, cx| match ask {
            Ask::Gone => t.load(false, None, cx),
            Ask::New => t.add(cx),
            Ask::Again => t.again(&id, cx),
            Ask::Close => t.close(&id, cx),
            Ask::Step(by) => t.step(*by, cx),
        });
        Tab { pane, _asks: asks }
    }

    fn show(&mut self, id: String, cx: &mut Context<Self>) {
        self.active = id;
        self.grab = true;
        cx.notify();
    }

    // The next or the previous tab, round the ends.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.tabs.iter().map(|t| t.pane.read(cx).info.id.clone()).collect();
        if let Some(at) = ids.iter().position(|id| *id == self.active) {
            let to = (at as isize + by).rem_euclid(ids.len() as isize) as usize;
            self.show(ids[to].clone(), cx);
        }
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let created = cx.background_spawn(async move { api.create_term(&chat) });
        cx.spawn(async move |t, cx| {
            let info = created.await;
            let _ = t.update(cx, |t, cx| {
                match info {
                    Ok(info) => {
                        let id = info.id.clone();
                        let tab = t.tab(info, cx);
                        t.tabs.push(tab);
                        t.show(id, cx);
                    }
                    Err(e) => t.error = Some((Tried::New, format!("Could not open the terminal: {e}"))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // A new one in the place of one that ended.
    fn again(&mut self, id: &str, cx: &mut Context<Self>) {
        self.tabs.retain(|t| t.pane.read(cx).info.id != id);
        self.add(cx);
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        match self.error.as_ref().map(|(tried, _)| tried.clone()) {
            Some(Tried::New) => self.add(cx),
            Some(Tried::Close(id)) => self.close(&id, cx),
            _ => {
                self.load(true, None, cx);
                self.grab = true;
            }
        }
    }

    fn close_shown(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.pane(cx) {
            let id = p.read(cx).info.id.clone();
            self.close(&id, cx);
        }
    }

    // What the menu of the page has.
    pub fn entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.entity();
        let all = me.clone();
        let runs = self.pane(cx).is_some_and(|p| !p.read(cx).ended);
        let clear = Entry::new("Clear", "close", move |_, cx| {
            me.update(cx, |t, cx| {
                if let Some(p) = t.pane(cx) {
                    p.update(cx, |p, cx| p.clear(cx));
                    t.grab = true;
                }
            });
        });
        let close = Entry::new("Close all", "trash", move |_, cx| {
            all.update(cx, |t, cx| {
                let ids: Vec<String> = t.tabs.iter().map(|t| t.pane.read(cx).info.id.clone()).collect();
                ids.iter().for_each(|id| t.close(id, cx));
            });
        });
        vec![
            clear.keys("secondary-k").disabled(!runs),
            close.disabled(self.tabs.is_empty()).apart(),
        ]
    }

    fn close(&mut self, id: &str, cx: &mut Context<Self>) {
        self.error = None;
        let ids: Vec<String> = self.tabs.iter().map(|t| t.pane.read(cx).info.id.clone()).collect();
        if self.active == id {
            self.active = rules::beside(&ids, id).unwrap_or_default().to_owned();
        }
        // Before the server ends it, so that it does not stay as an ended one.
        self.tabs.retain(|t| t.pane.read(cx).info.id != id);
        self.grab = !self.tabs.is_empty();
        cx.notify();
        let (api, chat, id) = (self.api.clone(), self.chat.clone(), id.to_owned());
        let closed = cx.background_spawn({
            let id = id.clone();
            async move { api.close_term(&chat, &id).map_err(|e| e.to_string()) }
        });
        cx.spawn(async move |t, cx| {
            let closed = closed.await;
            let _ = t.update(cx, |t, cx| {
                if let Err(e) = closed {
                    // It still runs, so its tab comes back with the reason above it.
                    t.error = Some((Tried::Close(id.clone()), format!("Could not close the terminal: {e}")));
                    t.active = id;
                }
                t.load(false, None, cx);
            });
        })
        .detach();
    }

    // The end of what the shown terminal has on its screen.
    pub fn last_lines(&self, most: usize, cx: &App) -> Vec<String> {
        let mut lines = self.pane(cx).map(|p| p.read(cx).screen(cx)).unwrap_or_default();
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines.split_off(lines.len().saturating_sub(most))
    }

    pub fn bridge_state(&self, cx: &App) -> serde_json::Value {
        let pane = self.pane(cx);
        json!({
            "open": self.open && !self.tabs.is_empty(),
            "tabs": self.tabs.iter().map(|t| t.pane.read(cx).info.name.clone()).collect::<Vec<_>>(),
            "active": self.active,
            "size": pane.as_ref().map(|p| p.read(cx).size()),
            "screen": pane.map(|p| p.read(cx).screen(cx)),
            "error": self.error.as_ref().map(|(_, e)| e),
        })
    }
}

impl Render for Terminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.grab
            && let Some(p) = self.pane(cx)
        {
            self.grab = false;
            let keys = p.read(cx).focus.clone();
            window.defer(cx, move |window, cx| keys.focus(window, cx));
        }
        let c = Theme::of(cx).c;
        let reason = self.error.as_ref().map(|(_, e)| crate::theme::reason(cx, e.clone()));
        let retry = |cx: &Context<Self>| button("term-retry", "Retry", cx, |t: &mut Self, _, cx| t.retry(cx));
        let more = |cx: &Context<Self>| {
            button("term-details", "Details", cx, |t: &mut Self, _, cx| {
                t.details = !t.details;
                cx.notify();
            })
        };
        let empty = || div().track_focus(&self.body).size_full();
        if self.tabs.is_empty() {
            let page = match reason {
                Some(why) => {
                    let buttons = div()
                        .flex()
                        .gap(tokens::SPACE_8)
                        .when(!self.chat.is_empty(), |d| d.child(retry(cx).primary()))
                        .child(more(cx));
                    let why = if self.details { why } else { String::new() };
                    nothing("The terminal did not open", why, Some(buttons.into_any_element()), &c)
                }
                None if self.read => {
                    let new = button("term-first", "New terminal", cx, |t: &mut Self, _, cx| t.add(cx));
                    let text = "No terminal is open in this session";
                    nothing("Terminal", text, Some(new.primary().into_any_element()), &c)
                }
                None => div(),
            };
            return empty().child(page);
        }
        let ids: Vec<String> = self.tabs.iter().map(|t| t.pane.read(cx).info.id.clone()).collect();
        let names = self.tabs.iter().map(|t| {
            let pane = t.pane.read(cx);
            if pane.ended {
                format!("{}, ended", pane.info.name)
            } else {
                pane.info.name.clone()
            }
        });
        let at = ids.iter().position(|id| *id == self.active);
        let me = cx.weak_entity();
        let tabs = Choices::pills("term-tabs", "Terminals", names.collect::<Vec<_>>(), at).on_pick(move |i, _, cx| {
            let _ = me.update(cx, |t, cx| t.show(ids[*i].clone(), cx));
        });
        let bar = bar_row()
            .child(div().min_w_0().child(tabs))
            .child(
                IconButton::new("term-new", "New terminal", "add")
                    .round()
                    .tip("New terminal (⌘T)")
                    .on_click(cx.listener(|t, _, _, cx| t.add(cx))),
            )
            .child(div().flex_1())
            .child(
                IconButton::new("term-close", "Close this terminal", "close")
                    .round()
                    .tip("Close this terminal (⌘W)")
                    .on_click(cx.listener(|t, _, _, cx| t.close_shown(cx))),
            );
        let line = reason.map(|why| failed(why, [retry(cx)], &c));
        div().flex().flex_col().size_full().child(bar).children(line).child(
            div()
                .track_focus(&self.body)
                .flex_1()
                .min_h_0()
                .px(tokens::SPACE_12)
                .pb(tokens::SPACE_8)
                .children(self.pane(cx)),
        )
    }
}
