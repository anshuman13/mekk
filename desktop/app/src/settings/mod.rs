// The Settings page: General, saved on this Mac (`prefs.rs`) but for its name on the server, Notifications, Accounts,
// Models, and Macs, which picks the server this window talks to and restarts the app on it. `side.rs` lists them in the
// window's own list, with MCP servers and Usage, which are pages of their own, and a search over the settings' names.
mod accounts;
pub mod data;
mod general;
mod macs;
mod models;
mod notices;
pub mod parts;
pub mod prefs;
mod router;
pub mod rules;
mod side;
mod view;

use std::collections::BTreeMap;
use std::path::PathBuf;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use serde_json::{Value, json};

use crate::held::{Field, Pick};
use crate::hub::Hub;
use crate::hub::home::Go;
use crate::hub::setup::{Setup, SignedIn};
use crate::net::{Api, local};
use crate::page_text::{self, PageText};
use crate::shell::away;
use crate::shell::history::{PageScroll, Spot};
use crate::shell::update::AppUpdate;
use crate::theme::Theme;
use crate::time::now_ms;
pub use accounts::ShowUsage;
use data::{ClaudeAccounts, Connect, PublicSettings, RouterView};
use prefs::{KnownMac, Prefs};

actions!(settings, [Back]);

const CONTEXT: &str = "Settings";

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Back, Some(CONTEXT))]);
}

// The groups that show here.
pub const GROUPS: [&str; 5] = ["General", "Notifications", "Accounts", "Models", "Macs"];

pub struct Settings {
    api: Api,
    // Its sign-in, for Codex and the Claude accounts.
    pub setup: Entity<Setup>,
    dir: PathBuf,
    pub focus: FocusHandle,
    pub group: &'static str,
    // The search over the settings' names.
    pub find: Entity<InputState>,
    // What was opened of the found ones.
    picked: Option<(&'static str, &'static str)>,
    pub public: Option<PublicSettings>,
    pub connect: Option<Connect>,
    // Whether each other Mac answered, by its address. One that is still asked is not in it.
    answers: BTreeMap<String, bool>,
    pub accounts: Option<ClaudeAccounts>,
    pub router: Option<RouterView>,
    // The one that asks before it leaves the list.
    mac_asks: Option<String>,
    beside: Option<(Entity<Hub>, Entity<AppUpdate>)>,
    // The login whose page is open, by its id.
    account: Option<String>,
    // What the login that signs in now held up.
    held: Option<String>,
    // Replace was pressed on the key.
    key_edits: bool,
    // Remove was pressed on it, and asks first.
    key_asks: bool,
    pub busy: bool,
    pub note: Option<String>,
    // The note says what was saved, not what went wrong.
    pub note_ok: bool,
    // Why the server's settings could not be read.
    unread: Option<String>,
    accounts_unread: Option<String>,
    notices: notices::Notices,
    pub mac_label: Field<InputState>,
    pub key: Entity<InputState>,
    // The field over the OpenRouter models, how many of them show, and the one that asks first.
    pub model: Entity<InputState>,
    models_shown: usize,
    model_asks: Option<data::RouterModel>,
    scroll: PageScroll,
    _subs: Vec<Subscription>,
}

impl EventEmitter<Go> for Settings {}

// Back to app was pressed.
pub struct Leave;
impl EventEmitter<Leave> for Settings {}

// Another Mac was picked and saved.
pub struct UseMac;
impl EventEmitter<UseMac> for Settings {}

// Retry of the Mac in use.
pub struct LookAgain;
impl EventEmitter<LookAgain> for Settings {}

fn not_saved(e: String) -> String {
    format!("Not saved: {e}")
}

impl Settings {
    pub fn new(api: Api, setup: Entity<Setup>, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mac_label = cx.new(|cx| InputState::new(window, cx).placeholder("Hostname"));
        let key = cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("OpenRouter key"));
        let model = cx.new(|cx| InputState::new(window, cx).placeholder("Filter by name or ID..."));
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Search..."));
        let subs = vec![
            cx.subscribe_in(&find, window, |s, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    s.picked = None;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let first = rules::found(&s.query(cx)).first().copied();
                    if let Some(found) = first.filter(|_| !s.query(cx).is_empty()) {
                        s.show_found(found, window, cx);
                    }
                }
                _ => {}
            }),
            cx.observe(&setup, |_, _, cx| cx.notify()),
            cx.subscribe_in(&setup, window, |s, _, _: &SignedIn, window, cx| s.load(window, cx)),
            cx.subscribe_in(&mac_label, window, |s, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    s.save_label(window, cx);
                }
            }),
            cx.subscribe_in(&key, window, |s, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => s.save_key(false, window, cx),
                _ => {}
            }),
            cx.subscribe(&model, |_, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            api,
            setup,
            dir,
            focus: cx.focus_handle(),
            group: GROUPS[0],
            find,
            picked: None,
            public: None,
            connect: None,
            answers: BTreeMap::new(),
            accounts: None,
            router: None,
            mac_asks: None,
            beside: None,
            account: None,
            held: None,
            key_edits: false,
            key_asks: false,
            busy: false,
            note: None,
            unread: None,
            accounts_unread: None,
            notices: notices::Notices::default(),
            note_ok: false,
            mac_label: Field::new(mac_label),
            key,
            model,
            models_shown: 0,
            model_asks: None,
            scroll: PageScroll::default(),
            _subs: subs,
        }
    }

    // Runs `call` off the main thread and hands its result to `done`; a failure becomes the note. Either ends busy.
    fn fetch<T: Send + 'static>(
        &mut self,
        call: impl FnOnce(Api) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let api = self.api.clone();
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { call(api) }).await;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |s, cx| {
                    s.busy = false;
                    match got {
                        Ok(v) => done(s, v, window, cx),
                        Err(e) => s.failed(e),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn failed(&mut self, e: String) {
        self.note = Some(e);
        self.note_ok = false;
    }

    pub fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fetch(
            |api| Ok(api.settings()),
            |s, got, window, cx| match got {
                Ok(v) => {
                    s.unread = None;
                    s.got_public(v, window, cx);
                }
                Err(e) => s.unread = Some(e),
            },
            window,
            cx,
        );
        self.load_macs(window, cx);
        if self.group == "Accounts" {
            self.load_logins(window, cx);
        }
        if self.group == "Models" {
            self.load_router(window, cx);
        }
        if self.group == "Notifications" {
            self.load_notices(window, cx);
        }
    }

    fn load_logins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_accounts(window, cx);
        self.load_router(window, cx);
    }

    fn load_router(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.router.is_none() {
            self.router_load(None, false, window, cx);
        }
    }

    pub fn load_macs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fetch(
            |api| Ok(api.connect()),
            |s, got, _, cx| {
                // The list has the Macs it had. The line over the page says that this one does not answer.
                let Ok(v) = got else { return };
                let base = s.api.base().to_owned();
                let before = s.mac_rows(cx);
                s.keep_macs(cx, |p| {
                    p.found(&v.macs, now_ms());
                    p.saw(&base, &v.hostname, now_ms());
                });
                s.connect = Some(v);
                for row in s.mac_rows(cx).into_iter().skip(1) {
                    if !before.iter().any(|b| b.url == row.url) {
                        s.look_for(row.url, cx);
                    }
                }
            },
            window,
            cx,
        );
        self.look_for_macs(false, cx);
    }

    // What could not be read of what the open group shows.
    pub fn unread(&self) -> Option<&String> {
        match self.group {
            "Models" | "General" => self.unread.as_ref(),
            "Notifications" => self.notices.unread(),
            _ => None,
        }
    }

    fn got_public(&mut self, v: PublicSettings, window: &mut Window, cx: &mut Context<Self>) {
        let label = v.mac_label.clone().unwrap_or_default();
        if self.public.is_some() {
            self.mac_label.follow(&label, window, cx);
        } else {
            // Each Mac has its own name, and this window can be moved to another one.
            let key = format!("mac-name:{}", self.api.base());
            self.mac_label.fill(key, &label, window, cx);
        }
        self.public = Some(v);
    }

    pub fn query(&self, cx: &App) -> String {
        self.find.read(cx).value().trim().to_string()
    }

    fn clear_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picked = None;
        self.find.update(cx, |i, cx| i.set_value("", window, cx));
        cx.notify();
    }

    // Escape gives the search up.
    fn back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.query(cx).is_empty() {
            cx.propagate();
            return;
        }
        self.clear_find(window, cx);
        self.focus.focus(window, cx);
    }

    pub fn open(&mut self, group: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.group = group;
        self.account = None;
        self.key_edits = false;
        self.setup.update(cx, |s, cx| s.close_done(cx));
        self.note = None;
        if group == "Macs" {
            self.load_macs(window, cx);
        }
        if group == "Accounts" {
            self.load_logins(window, cx);
        }
        if group == "Models" {
            self.load_router(window, cx);
        }
        if group == "Notifications" {
            self.load_notices(window, cx);
        }
        cx.notify();
    }

    pub fn set_prefs(&mut self, edit: impl FnOnce(&mut Prefs), window: &mut Window, cx: &mut Context<Self>) {
        let mut p = Prefs::of(cx).clone();
        edit(&mut p);
        p.save(&self.dir);
        prefs::apply(p, cx);
        if Theme::follow(window.appearance(), cx) {
            Theme::sync_components(window, cx);
        }
        window.refresh();
        cx.notify();
    }

    // The name the server has, once it was read.
    pub fn saved_label(&self) -> Option<String> {
        self.public.as_ref().map(|p| p.mac_label.clone().unwrap_or_default())
    }

    pub fn settle_label(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(saved) = self.saved_label() {
            self.mac_label.settle(&saved, pick, window, cx);
            self.save_label(window, cx);
            cx.notify();
        }
    }

    // Keeps a typed name that the server does not have in the file.
    pub fn hold_label(&mut self, cx: &mut Context<Self>) {
        if let Some(saved) = self.saved_label() {
            self.mac_label.hold(&saved, cx);
        }
    }

    fn save_label(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = self.saved_label() else {
            return;
        };
        let label = self.mac_label.take(&saved, |t| t.trim().to_string(), cx);
        self.hold_label(cx);
        let Some(label) = label else {
            return;
        };
        let base = self.mac_label.base().to_string();
        self.fetch(
            move |api| {
                // The name shown can be old: one changed since is not written over.
                let now = api.settings().map_err(not_saved)?;
                let held = now.mac_label.clone().unwrap_or_default();
                if held != base && held != label {
                    return Ok((now, false));
                }
                let v = api.save_setting(json!({ "macLabel": label })).map_err(not_saved)?;
                Ok((v, true))
            },
            |s, (v, done), window, cx| {
                s.got_public(v, window, cx);
                s.hold_label(cx);
                if done {
                    s.note = Some("Mac name saved".into());
                    s.note_ok = true;
                }
            },
            window,
            cx,
        );
    }

    pub fn pick_provider(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.note = None;
        self.fetch(
            move |api| api.save_setting(json!({ "defaultProvider": id })).map_err(not_saved),
            Self::got_public,
            window,
            cx,
        );
    }

    // Saves `patch` when given, then reads the OpenRouter settings again (`refresh` asks OpenRouter for the catalog).
    pub fn router_load(&mut self, patch: Option<Value>, refresh: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.note = None;
        let rekeyed = patch.as_ref().is_some_and(|p| p.get("key").is_some());
        let key = patch.as_ref().and_then(|p| p["key"].as_str().map(str::to_owned));
        self.fetch(
            move |api| {
                if let Some(p) = patch {
                    api.save_router(p).map_err(not_saved)?;
                }
                api.router(refresh)
                    .map_err(|e| format!("Could not load the OpenRouter settings: {e}"))
            },
            move |s, v, window, cx| {
                // The typed key leaves its field once the server has it.
                if key.is_some_and(|k| s.key.read(cx).value().trim() == k) {
                    s.key.update(cx, |i, cx| i.set_value("", window, cx));
                }
                s.router = Some(v);
                if rekeyed {
                    s.key_edits = false;
                    s.load(window, cx);
                }
            },
            window,
            cx,
        );
    }

    pub fn model_query(&self, cx: &App) -> String {
        self.model.read(cx).value().trim().to_string()
    }

    fn ask_key(&mut self, on: bool, cx: &mut Context<Self>) {
        self.key_asks = on;
        cx.notify();
    }

    pub fn save_key(&mut self, remove: bool, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.read(cx).value().trim().to_string();
        // While another save runs this one would be dropped, and the typed key with it.
        if self.busy || (!remove && key.is_empty()) {
            return;
        }
        self.key_asks = false;
        let patch = if remove {
            json!({ "key": null })
        } else {
            json!({ "key": key })
        };
        self.router_load(Some(patch), false, window, cx);
    }

    // Every Mac this one has used or found, and the way back to this computer.
    pub fn mac_rows(&self, cx: &App) -> Vec<rules::MacRow> {
        let mut known = Prefs::of(cx).macs.clone();
        let base = self.api.base();
        if !rules::is_local(base) && !known.iter().any(|m| rules::is_local(&m.url)) {
            known.push(KnownMac {
                name: rules::host_name(local()),
                url: local().to_owned(),
                ..KnownMac::default()
            });
        }
        let name = self.mac_name(cx);
        rules::mac_rows(&known, (&name, base), away::is(cx), &self.answers, now_ms())
    }

    // Of the Mac in use, as it said when it last answered.
    pub fn mac_name(&self, cx: &App) -> String {
        let said = self.connect.as_ref().map(|c| c.hostname.clone());
        let known = || Prefs::of(cx).known(self.api.base()).map(|m| m.name.clone());
        said.or_else(known).unwrap_or_else(|| rules::host_name(self.api.base()))
    }

    // Asks each other Mac itself, as the one in use may be away. `again` forgets what they said before.
    pub fn look_for_macs(&mut self, again: bool, cx: &mut Context<Self>) {
        if again {
            self.answers.clear();
        }
        let others: Vec<String> = self.mac_rows(cx).into_iter().skip(1).map(|r| r.url).collect();
        for url in others {
            self.look_for(url, cx);
        }
        cx.notify();
    }

    fn look_for(&mut self, url: String, cx: &mut Context<Self>) {
        let api = Api::new(&url);
        cx.spawn(async move |this, cx| {
            let answers = cx.background_spawn(async move { api.answers() }).await;
            let _ = this.update(cx, |s, cx| {
                if answers {
                    s.keep_macs(cx, |p| {
                        if let Some(name) = p.known(&url).map(|m| m.name.clone()) {
                            p.saw(&url, &name, now_ms());
                        }
                    });
                }
                s.answers.insert(url, answers);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn retry_mac(&mut self, url: String, cx: &mut Context<Self>) {
        if url == self.api.base() {
            cx.emit(LookAgain);
            return;
        }
        self.answers.remove(&url);
        self.look_for(url, cx);
        cx.notify();
    }

    // The other Mac to go on with: of those that answer the one used last. `Err(true)` while some are still asked.
    pub fn other_mac(&self, cx: &App) -> Result<KnownMac, bool> {
        let rows = self.mac_rows(cx);
        let others = || rows.iter().skip(1);
        let used = |url: &str| Prefs::of(cx).known(url).map_or(0, |m| m.used);
        let answering = others().filter(|r| r.button == Some(rules::MacButton::Use));
        // The first of the list wins between two that were never used.
        let last = answering.rev().max_by_key(|r| used(&r.url));
        let known = last.map(|r| KnownMac {
            name: r.name.clone(),
            url: r.url.clone(),
            ..KnownMac::default()
        });
        known.ok_or_else(|| others().any(|r| r.button.is_none()))
    }

    pub fn remove_mac(&mut self, url: &str, cx: &mut Context<Self>) {
        self.keep_macs(cx, |p| p.macs.retain(|m| m.url != url));
        self.answers.remove(url);
        cx.notify();
    }

    fn keep_macs(&self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Prefs)) {
        let mut p = Prefs::of(cx).clone();
        edit(&mut p);
        p.save(&self.dir);
        prefs::apply(p, cx);
    }

    // Saves the Mac; `shell::root` then puts it in the window.
    pub fn use_mac(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let to = rules::saved_mac(url);
        if to == Prefs::of(cx).mac {
            return;
        }
        let (base, now) = (self.api.base().to_owned(), now_ms());
        let edit = |p: &mut Prefs| {
            p.mac = to;
            for m in p.macs.iter_mut().filter(|m| m.url == base || m.url == url) {
                m.used = now;
            }
        };
        self.set_prefs(edit, window, cx);
        cx.emit(UseMac);
    }

    // The name of what shows, for its scroll place.
    fn shows(&self) -> String {
        format!("{} {}", self.group, self.account.as_deref().unwrap_or(""))
    }

    // What shows, for Back and Forward.
    pub fn place(&self) -> Spot {
        let parts: Vec<&str> = std::iter::once(self.group).chain(self.account.as_deref()).collect();
        Spot::new(&parts, self.scroll.at(&self.shows()))
    }

    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let parts = spot.parts();
        let Some(group) = GROUPS.into_iter().find(|g| parts.first() == Some(g)) else {
            return false;
        };
        if self.group != group {
            self.open(group, window, cx);
        }
        self.account = parts.get(1).map(|id| (*id).to_owned());
        self.scroll.put(&self.shows(), spot.top);
        cx.notify();
        true
    }

    // What a chat reads of it. The key field, the emails and what is typed stay out.
    pub fn page_text(&self, cx: &App) -> PageText {
        let page = PageText::new("Settings").on(self.group);
        let here = |s: &str| if s.is_empty() { "not set" } else { "set" }.to_owned();
        match self.group {
            "General" => page.fact("Your choices", page_text::fields(Prefs::of(cx))),
            "Notifications" => page.fact("Your choices", page_text::fields(&self.notices.facts())),
            "Accounts" => {
                let router = self.router.as_ref().is_some_and(|r| r.has_key);
                let line = |a: &data::ClaudeAccount| {
                    format!(
                        "{}: {}",
                        a.slot,
                        if a.state == "in" { "signed in" } else { "not signed in" }
                    )
                };
                let all = self.accounts.iter().flat_map(|v| v.accounts.iter().chain(&v.codex));
                page.list("Logins", all.map(line))
                    .fact("OpenRouter key", here(if router { "saved" } else { "" }))
            }
            "Models" => {
                let s = self.public.clone().unwrap_or_default();
                let on = |p: &data::ProviderOption| format!("{}: {}", p.label, if p.enabled { "on" } else { "off" });
                let router = self.router.as_ref();
                page.list("Providers", s.providers.iter().map(on))
                    .fact("Starts with", s.default_provider.unwrap_or_default())
                    .fact(
                        "OpenRouter model",
                        router
                            .and_then(|r| r.selection.as_ref())
                            .map_or(String::new(), |s| s.id.clone()),
                    )
            }
            "Macs" => {
                let row = |r: rules::MacRow| format!("{}: {}", r.name, r.under);
                page.list("Macs", self.mac_rows(cx).into_iter().map(row))
            }
            _ => page,
        }
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let p = Prefs::of(cx);
        json!({
            "group": self.group,
            "query": self.query(cx),
            "prefs": serde_json::to_value(p).unwrap_or_default(),
            "server": self.api.base(),
            "providers": self.public.as_ref().map(|s| s.providers.iter().map(|p| &p.id).collect::<Vec<_>>()),
            "defaultProvider": self.public.as_ref().and_then(|s| s.default_provider.clone()),
            "macLabel": self.public.as_ref().and_then(|s| s.mac_label.clone()),
            "macs": self.mac_rows(cx).into_iter().map(|r| json!([r.name, r.under])).collect::<Vec<_>>(),
            "router": self.router.as_ref().map(|r| json!({ "hasKey": r.has_key, "selection": r.selection.as_ref().map(|s| &s.id) })),
            // Without the emails: this state is printed.
            "accounts": self.accounts.as_ref().map(|v| json!({
                "mac": v.mac,
                "slots": v.accounts.iter().map(|a| json!([a.slot, a.state, a.same])).collect::<Vec<_>>(),
            })),
            "notices": self.notices.facts(),
            "note": self.note,
            "unread": self.unread(),
            "typed": { "macName": self.mac_label.text(cx), "key": !self.key.read(cx).value().is_empty() },
        })
    }
}
