// The Pull requests page: the list of all projects with what needs you first (`list.rs`), and the page of the one that is
// open (`page.rs`). What is kept of the open one, and what goes to the server, is in `one.rs`.
mod diff;
mod edit;
mod found;
pub mod github;
mod list;
mod merge;
mod one;
mod overview;
mod page;
mod review;
pub(in crate::ops) mod side;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};

use super::OpenChat;
use super::data::{PullAt, PullGroup, PullList, PullRequest};
use crate::net::Api;
use crate::page_text::PageText;
use crate::protocol::LiveChat;
use crate::shell::history::{PageScroll, Spot};
use crate::shell::wake::{self, Scope};
use crate::sidebar::Page;
use crate::store::{Changed, Found, Store};
use crate::theme::keys;
use crate::workspace::changes::Leads;
use one::{One, View};

actions!(pulls, [Back]);

const CONTEXT: &str = "Pulls";
// How often the list is read while another page shows.
const LOOKS: Duration = Duration::from_secs(3600);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Back, Some(CONTEXT)),
        KeyBinding::new("escape", Back, Some(page::BARE)),
    ]);
    page::init(cx);
}

pub struct Pulls {
    pub(super) api: Api,
    store: Entity<Store>,
    pub focus: FocusHandle,
    pub page_focus: FocusHandle,
    scroll: ScrollHandle,
    pub(super) page_scroll: PageScroll,
    pub all: PullList,
    // Why the list could not be read at all.
    pub error: Option<String>,
    pub loading: bool,
    // What waits shows, in place of what needs you.
    waits: bool,
    folded: HashSet<&'static str>,
    // The folders of the projects that the filter leaves out.
    hidden: HashSet<String>,
    pub open: Option<PullAt>,
    // A link asked for this one of the open chat's project, until that chat is here.
    wanted: Option<u64>,
    // Home asked to merge this one, once it is read.
    merges: Option<PullAt>,
    // The folders where a session was started to repair a pull request, by its address.
    helped: Vec<(PullAt, String)>,
    pub(super) one: One,
    _subs: [Subscription; 2],
    _tick: Entity<wake::Every>,
}

impl EventEmitter<OpenChat> for Pulls {}

// A new chat in a folder with this text in its box, not sent. With `changes` the page Changes shows it.
pub struct StartChat {
    pub cwd: String,
    pub text: String,
    pub changes: bool,
}

impl EventEmitter<StartChat> for Pulls {}

// Opens the chat with this added to what is in its box, not sent.
pub struct AddToChat(pub String);

impl EventEmitter<AddToChat> for Pulls {}

// Has the chat review a pull request while this page stays.
pub struct AskReview(pub u64);

impl EventEmitter<AskReview> for Pulls {}
impl EventEmitter<Leads> for Pulls {}

// Asks for the form of a new pull request.
pub struct NewPull;

impl EventEmitter<NewPull> for Pulls {}

fn chat_pr(c: &LiveChat) -> (Option<u64>, Option<String>) {
    (
        c.rest.get("pr").and_then(Value::as_u64),
        c.rest.get("prRepo").and_then(Value::as_str).map(str::to_owned),
    )
}

impl Pulls {
    pub fn new(api: Api, store: Entity<Store>, cx: &mut Context<Self>) -> Self {
        let subs = [
            // The page names the chat that works on its pull request.
            cx.subscribe(&store, |p: &mut Self, _, changed: &Changed, cx| {
                if changed.live {
                    cx.notify();
                }
                if wake::on_page(Page::GitHub, cx) {
                    p.open_wanted(cx);
                }
            }),
            cx.subscribe(&store, |p: &mut Self, _, found: &Found, cx| {
                p.took_findings(&found.0, cx)
            }),
        ];
        Self {
            api,
            store,
            focus: cx.focus_handle(),
            page_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            page_scroll: PageScroll::default(),
            all: PullList::default(),
            error: None,
            loading: false,
            waits: false,
            folded: HashSet::from(["Done"]),
            hidden: HashSet::new(),
            open: None,
            wanted: None,
            merges: None,
            helped: vec![],
            one: One::default(),
            _subs: subs,
            // The sidebar counts them before the page was opened.
            _tick: wake::every(LOOKS, Scope::Window, cx, |p, cx| p.read_list(false, cx)),
        }
    }

    // The open chat and its folder. None until the server has opened it.
    fn chat_here(&self, cx: &App) -> Option<(String, String)> {
        let store = self.store.read(cx);
        let id = store.chats.settled.then(|| store.chat_id().to_owned())?;
        let row = store.chats.live.iter().find(|c| c.id == id)?;
        Some((id.clone(), row.cwd.clone()))
    }

    fn at(&self, dir: &str, number: u64, cx: &App) -> PullAt {
        let chat = self.chat_here(cx).filter(|(_, cwd)| cwd == dir);
        PullAt {
            dir: dir.to_owned(),
            number,
            chat: chat.map(|(id, _)| id).unwrap_or_default(),
        }
    }

    // How many need you, for the sidebar.
    pub fn need(&self) -> usize {
        self.all.pulls.iter().filter(|p| github::needs_you(p)).count()
    }

    pub(super) fn row_of(&self, at: &PullAt) -> Option<&PullRequest> {
        self.all.pulls.iter().find(|p| p.number == at.number && p.dir == at.dir)
    }

    // Reads the list, and what is new of the open pull request.
    pub fn load(&mut self, fresh: bool, cx: &mut Context<Self>) {
        self.read_list(fresh, cx);
        self.read_one(cx);
        self.open_wanted(cx);
    }

    pub fn read_list(&mut self, fresh: bool, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        cx.notify();
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.gh_pulls(fresh) }).await;
            let _ = this.update(cx, |p, cx| {
                p.loading = false;
                match got {
                    Ok(all) => {
                        p.error = all.error.clone();
                        p.all = all;
                    }
                    Err(e) => p.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // Another pull request, or none: what belonged to the last one goes, also a chat that is asked for.
    fn show(&mut self, at: Option<PullAt>, cx: &mut Context<Self>) {
        self.save_text(cx);
        self.open = at;
        self.one = One::new(self.one.era + 1);
    }

    // Another page or a link leads to this one of the open chat's project. While its chat opens it waits.
    pub fn show_pull(&mut self, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.wanted = Some(number);
        self.show(None, cx);
        self.read_list(true, cx);
        self.open_wanted(cx);
        self.page_focus.focus(window, cx);
    }

    fn open_wanted(&mut self, cx: &mut Context<Self>) {
        if let Some(number) = self.wanted
            && let Some((_, dir)) = self.chat_here(cx)
        {
            self.wanted = None;
            let at = self.at(&dir, number, cx);
            self.open_pr(at, cx);
        }
    }

    // One from the list of Home. With `merge` the question before it opens as soon as nothing stands in the way.
    pub fn open_from(&mut self, dir: &str, number: u64, merge: bool, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.at(dir, number, cx);
        self.merges = merge.then(|| at.clone());
        self.open_pr(at, cx);
        self.page_focus.focus(window, cx);
    }

    // Your own that are open, and those that wait for your review.
    pub fn yours(&self) -> Vec<PullRequest> {
        let not = [PullGroup::Others, PullGroup::Done];
        self.all
            .pulls
            .iter()
            .filter(|p| !not.contains(&p.group))
            .cloned()
            .collect()
    }

    // What has the keys.
    pub fn takes_keys(&self) -> FocusHandle {
        if self.open.is_some() {
            self.page_focus.clone()
        } else {
            self.focus.clone()
        }
    }

    pub(super) fn read(&mut self, at: PullAt, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() {
            keys::leave(CONTEXT, window, cx);
        }
        self.wanted = None;
        if self.open.as_ref() != Some(&at) {
            self.open_pr(at, cx);
        }
        self.page_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn open_pr(&mut self, at: PullAt, cx: &mut Context<Self>) {
        self.show(Some(at), cx);
        self.read_one(cx);
        self.watch(cx);
        cx.notify();
    }

    // Closes what is written, then goes to the overview, then to the list on the row it was left at.
    pub(super) fn back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.one.field.is_some() {
            return self.close_field(window, cx);
        }
        if self.one.view != View::Overview {
            return self.go(View::Overview, window, cx);
        }
        self.to_list(window, cx);
    }

    // The list again, as a click on Pull requests in the sidebar asks for.
    pub fn to_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(None, cx);
        self.focus.focus(window, cx);
        keys::again(CONTEXT, window, cx);
        cx.notify();
    }

    // What shows, for Back and Forward.
    pub fn place(&self) -> Option<Spot> {
        let Some(at) = &self.open else {
            return Some(Spot::default());
        };
        let number = at.number.to_string();
        let mut parts = vec![at.dir.as_str(), number.as_str()];
        if self.one.view == View::Diff {
            parts.push("diff");
        }
        Some(Spot::new(&parts, self.page_scroll.at(&self.scroll_name())))
    }

    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let parts = spot.parts();
        let [dir, number, rest @ ..] = parts.as_slice() else {
            self.to_list(window, cx);
            return true;
        };
        let Ok(number) = number.parse::<u64>() else {
            return false;
        };
        let at = self.at(dir, number, cx);
        self.read(at, window, cx);
        let view = if rest.is_empty() { View::Overview } else { View::Diff };
        self.go(view, window, cx);
        self.page_scroll.put(&self.scroll_name(), spot.top);
        true
    }

    // What a chat reads of it: the open pull request, else the list.
    pub fn page_text(&self) -> PageText {
        let line = |p: &PullRequest| {
            let why = p.why.as_ref().map(|w| format!(", {w}")).unwrap_or_default();
            format!(
                "{}#{} {} by {}, branch {}, {}{why}",
                p.project, p.number, p.title, p.author, p.branch, p.url
            )
        };
        let page = PageText::new("GitHub");
        let Some(at) = &self.open else {
            return page.list("Pull requests", self.all.pulls.iter().map(line));
        };
        let listed = self.row_of(at).map(line);
        let page = page
            .on(&format!("#{}", at.number))
            .fact("Open pull request", listed.unwrap_or_default());
        self.one.page_text(page)
    }

    pub fn bridge_state(&self) -> Value {
        let mut state = self.one.bridge_state();
        state["prs"] = json!(self.all.pulls.iter().map(|p| p.number).collect::<Vec<_>>());
        state["open"] = json!(self.open.as_ref().map(|at| at.number));
        state["loading"] = json!(self.loading);
        state["error"] = json!(self.error);
        state
    }
}

impl Render for Pulls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fill_text(window, cx);
        match self.open.clone() {
            Some(at) => self.page_el(&at, window, cx).into_any_element(),
            None => self.list_el(cx).into_any_element(),
        }
    }
}
