// The MCP servers page of Settings: the open session's live servers over the probed config, other accounts' claude.ai
// connectors and the provider's apps. `list.rs` draws them with a search and a filter, `server.rs` the page of one.
mod list;
mod server;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};

use super::data::{ConnectorGroup, McpRow};
use super::deploy::AskAgent;
use super::mcp_rules::{self as rules, Filter, Labels};
use super::{chat_id, session_field};
use crate::net::Api;
use crate::page_text::PageText;
use crate::protocol::ClientMessage;
use crate::settings::data::ClaudeAccounts;
use crate::shell::history::{Spot, Top};
use crate::store::{Changed, Store};
use crate::theme::{Theme, keys, kit};

actions!(mcp, [Back]);

const CONTEXT: &str = "Mcp";
pub const CONNECTORS_URL: &str = "https://claude.ai/customize/connectors";

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Back, Some(CONTEXT))]);
}

pub struct McpPage {
    api: Api,
    store: Entity<Store>,
    pub focus: FocusHandle,
    probed: Option<Vec<McpRow>>,
    connectors: Vec<ConnectorGroup>,
    groups: Value,
    labels: Labels,
    pub busy: bool,
    pub error: Option<String>,
    pub filter: Filter,
    pub open: Option<String>,
    pub note: Option<String>,
    // What the note hid.
    undo: Option<McpRow>,
    // The groups that show all their rows.
    unfolded: Vec<&'static str>,
    // The tools whose inputs show.
    tools_open: Vec<String>,
    // Who each account is signed in as.
    accounts: Option<ClaudeAccounts>,
    pub query: Entity<InputState>,
    // The list keeps its place while a server is open over it.
    scroll: ScrollHandle,
    detail_scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl EventEmitter<AskAgent> for McpPage {}

impl McpPage {
    pub fn new(api: Api, store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Filter by name..."));
        let subs = vec![
            cx.subscribe(&store, |_, _, changed: &Changed, cx| {
                if changed.chat() {
                    cx.notify();
                }
            }),
            cx.subscribe(&query, |_, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            api,
            store,
            focus: cx.focus_handle(),
            probed: None,
            connectors: vec![],
            groups: Value::Null,
            labels: rules::default_labels(),
            busy: false,
            error: None,
            filter: Filter::default(),
            open: None,
            note: None,
            undo: None,
            unfolded: vec![],
            tools_open: vec![],
            accounts: None,
            query,
            scroll: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            _subs: subs,
        }
    }

    fn can(&self, what: &str, cx: &App) -> bool {
        session_field(&self.store, "capabilities", cx)[what] == true
    }

    // Asks the chat for its servers and probes the config; `refresh` probes again instead of the cached reply.
    pub fn load(&mut self, refresh: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        // The probe below says when the server is gone.
        self.store.read(cx).call(ClientMessage::McpStatus, cx).detach();
        let (api, chat, connectors) = (self.api.clone(), chat_id(&self.store, cx), self.can("connectors", cx));
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move {
                    let probe = api.mcp_probe(&chat, refresh);
                    let groups = if connectors {
                        api.mcp_connectors(&chat, refresh)
                    } else {
                        Ok(vec![])
                    };
                    let more = (
                        api.mcp_groups().ok(),
                        api.account_labels().ok(),
                        api.claude_accounts().ok(),
                    );
                    (probe, groups, more)
                })
                .await;
            let _ = this.update(cx, |p, cx| {
                let (probe, groups, (hidden, labels, accounts)) = got;
                p.accounts = accounts.or(p.accounts.take());
                p.busy = false;
                match probe {
                    Ok(rows) => p.probed = Some(rows),
                    Err(e) => p.error = Some(format!("Could not check the servers: {e}")),
                }
                match groups {
                    Ok(g) => p.connectors = g,
                    Err(e) => p.error = p.error.take().or(Some(format!("Could not load the connectors: {e}"))),
                }
                if let Some(h) = hidden.filter(Value::is_object) {
                    p.groups = h;
                }
                if let Some(l) = labels.and_then(|l| serde_json::from_value::<Labels>(l).ok()) {
                    p.labels.extend(l);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn rows(&self, cx: &App) -> Vec<McpRow> {
        let live: Vec<McpRow> = serde_json::from_value(session_field(&self.store, "mcp", cx)).unwrap_or_default();
        let account = session_field(&self.store, "account", cx);
        let probed = self.probed.as_deref().unwrap_or_default();
        rules::mcp_rows(probed, &live, account.as_str().unwrap_or("main"), &self.connectors)
    }

    fn is_hidden(&self, r: &McpRow) -> bool {
        rules::is_hidden(&r.name, &self.groups)
    }

    fn back(&mut self, _: &Back, _: &mut Window, cx: &mut Context<Self>) {
        self.open = None;
        self.note = None;
        cx.notify();
    }

    // The page takes the focus, so Escape works after a click in the search field or on a row's button.
    fn show(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.open = Some(key);
        self.tools_open.clear();
        self.note = None;
        self.detail_scroll.set_offset(Point::default());
        cx.notify();
    }

    fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.note = Some(text.into());
        self.undo = None;
        cx.notify();
    }

    fn send(&mut self, msg: ClientMessage, cx: &mut Context<Self>) {
        let sent = self.store.read(cx).call(msg, cx);
        cx.spawn(async move |this, cx| {
            if let Err(e) = sent.await {
                let _ = this.update(cx, |p, cx| p.say(e, cx));
            }
        })
        .detach();
    }

    fn login(&mut self, r: &McpRow, how: &str, cx: &mut Context<Self>) {
        if how == "claudeai" {
            cx.open_url(CONNECTORS_URL);
            return;
        }
        let (api, chat, name) = (self.api.clone(), chat_id(&self.store, cx), r.name.clone());
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.mcp_login(&chat, &name) }).await;
            let _ = this.update(cx, |p, cx| match got {
                Ok(true) => p.say("Sign in on the page that opened in Chrome", cx),
                Ok(false) => p.say("Sign-in started; the server connects once it is done", cx),
                Err(e) => p.say(format!("Could not start the sign-in: {e}"), cx),
            });
        })
        .detach();
    }

    fn retry(&mut self, name: &str, cx: &mut Context<Self>) {
        self.send(ClientMessage::McpReconnect { name: name.to_owned() }, cx);
        self.say("Connecting again", cx);
    }

    fn hide(&mut self, r: &McpRow, cx: &mut Context<Self>) {
        let hides = !self.is_hidden(r);
        let group = if hides { "hidden" } else { "shown" };
        self.save_group(rules::hide_key(&r.name), group, cx);
        if hides {
            let name = rules::short_name(&r.name);
            self.say(format!("{name} is hidden. Sessions still have it."), cx);
            self.undo = Some(r.clone());
        }
    }

    // A chat asks what to add, adds it and checks that it works.
    fn add(&mut self, cx: &mut Context<Self>) {
        let codex = session_field(&self.store, "provider", cx) == "codex";
        let command = if codex { "codex mcp add" } else { "claude mcp add" };
        cx.emit(AskAgent(rules::setup_prompt(command)));
    }

    // The open session looks for why one does not start.
    fn fix(&mut self, r: &McpRow, cx: &mut Context<Self>) {
        let why = r.error.as_deref().unwrap_or("It did not connect");
        cx.emit(AskAgent(rules::fix_prompt(rules::short_name(&r.name), why)));
    }

    // Turns an app of the provider on or off for every session.
    fn toggle_app(&mut self, id: String, on: bool, cx: &mut Context<Self>) {
        let (api, chat) = (self.api.clone(), chat_id(&self.store, cx));
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.mcp_connector_set(&chat, &id, on) })
                .await;
            let _ = this.update(cx, |p, cx| match got {
                Ok(_) => p.load(true, cx),
                Err(e) => p.say(format!("Not changed: {e}"), cx),
            });
        })
        .detach();
    }

    // The session that shows, by its title.
    fn session_title(&self, cx: &App) -> String {
        let (store, id) = (self.store.read(cx), chat_id(&self.store, cx));
        let title = store.chats.live.iter().find(|c| c.id == id).map(|c| c.title.clone());
        title.unwrap_or_default()
    }

    fn save_group(&mut self, key: String, group: &'static str, cx: &mut Context<Self>) {
        let (api, chat) = (self.api.clone(), chat_id(&self.store, cx));
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.mcp_group_save(&chat, &key, group) })
                .await;
            let _ = this.update(cx, |p, cx| match got {
                Ok(g) => {
                    p.groups = g;
                    cx.notify();
                }
                Err(e) => p.say(format!("Could not save the group: {e}"), cx),
            });
        })
        .detach();
    }

    // What shows, for Back and Forward.
    pub fn place(&self) -> Spot {
        match &self.open {
            Some(k) => Spot::new(&["server", k], Top::of(&self.detail_scroll)),
            None => Spot::new(&[], Top::of(&self.scroll)),
        }
    }

    // Shows that again; false when it is gone.
    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match spot.parts().as_slice() {
            [] => {
                self.open = None;
                spot.top.put(&self.scroll);
            }
            ["server", k] if self.rows(cx).iter().any(|r| rules::row_key(r) == *k) => {
                if self.open.as_deref() != Some(*k) {
                    self.show((*k).to_owned(), window, cx);
                }
                spot.top.put(&self.detail_scroll);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    // What a chat reads of it. A server's command can have a key in it, so it stays out.
    pub fn page_text(&self, cx: &App) -> PageText {
        let page = PageText::new("MCP servers");
        let rows = self.rows(cx);
        let line = |r: &McpRow| format!("{}: {}", r.name, r.status);
        let open = self.open.as_deref();
        match rows.iter().find(|r| open == Some(r.name.as_str())) {
            Some(r) => {
                let tools = r.tools.iter().flatten().map(|t| t.name.clone());
                page.on(&r.name).line(line(r)).list("Tools", tools)
            }
            None => page.list("Servers", rows.iter().map(line)),
        }
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let rows = self.rows(cx);
        let hidden = |r: &McpRow| self.is_hidden(r);
        let query = self.query.read(cx).value().to_string();
        let searched: Vec<McpRow> = rows
            .into_iter()
            .filter(|r| rules::mcp_matches(r, &query, &self.labels))
            .collect();
        let f = rules::valid_filter(&self.filter, &rules::filter_counts(&searched, &self.filter, &hidden));
        json!({
            "rows": rules::mcp_list(&searched, &f, &hidden).iter().map(|r| &r.name).collect::<Vec<_>>(),
            "filter": f,
            "query": query,
            "open": self.open,
            "busy": self.busy,
            "error": self.error,
            "note": self.note,
        })
    }
}

impl Render for McpPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let rows = self.rows(cx);
        let open = self
            .open
            .as_ref()
            .and_then(|k| rows.iter().find(|r| rules::row_key(r) == *k))
            .cloned();
        let page = match &open {
            Some(r) => self.server_el(r, &c, cx),
            None => self.list_el(&rows, &c, cx),
        };
        let note = self.note.clone().map(|n| {
            let close =
                kit::icon_button("mcp-note-close", "Close", "close", &c).on_click(cx.listener(|p, _, _, cx| {
                    p.note = None;
                    cx.notify();
                }));
            let undo = self.undo.clone().map(|r| {
                kit::button("mcp-undo", "Undo", &c).on_click(cx.listener(move |p, _, _, cx| {
                    p.note = None;
                    p.hide(&r, cx);
                }))
            });
            kit::note(n, c.fg_strong, undo.into_iter().chain([close]).collect(), &c)
        });
        let scroll = if open.is_some() {
            &self.detail_scroll
        } else {
            &self.scroll
        };
        keys::over(div().id("mcp-page"), CONTEXT, Some(scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::back))
            .size_full()
            .child(kit::noted(kit::page("mcp-scroll", page).track_scroll(scroll), note))
    }
}
