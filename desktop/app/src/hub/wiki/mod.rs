// The Library over the hub copy: the list of pages (`index.rs`), a page with its facts (`page.rs`), and what waits for a
// yes, one fact at a time (`approve.rs`). What is written goes through a window (`forms.rs`). Escape goes back; the last
// edit can be undone.
mod acts;
mod approve;
pub mod claims;
pub mod desk;
mod forms;
pub(crate) mod index;
pub(crate) mod never_store;
mod page;
pub mod rules;
#[cfg(test)]
pub mod tests;

use std::collections::HashSet;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::Hub;
use super::long::LongList;
use super::memo::Memo;
use super::memory::OpenSession;
use super::rows::{deleted, key};
use super::search::Open;
use super::undo::Change;
use crate::held::{Field, Unsaved};
use crate::page_text::{self, PageText};
use crate::shell::history::{Spot, Top};
use crate::theme::Rest;
use crate::theme::{keys, kit};
use crate::time::now_ms;
use approve::{Answered, Question};
use claims::state;
use desk::Desk;
use forms::Form;
use index::{Hits, Library};
use page::PageData;
use rules::{page_of, page_title};

actions!(wiki, [Back, NextClaim, PrevClaim, OpenClaim, Approve, Reject, Skip]);

const CONTEXT: &str = "Wiki";
// A page and Review have a cursor of their own over their claims.
const PAGE: &str = "WikiPage";
const REVIEW: &str = "WikiReview";
const PAGE_ONLY: &str = "WikiPage && !Input";
const REVIEW_ONLY: &str = "WikiReview && !Input";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Back, Some(CONTEXT)),
        KeyBinding::new("down", NextClaim, Some(PAGE_ONLY)),
        KeyBinding::new("up", PrevClaim, Some(PAGE_ONLY)),
        KeyBinding::new("enter", OpenClaim, Some(PAGE_ONLY)),
        KeyBinding::new("down", NextClaim, Some(REVIEW_ONLY)),
        KeyBinding::new("up", PrevClaim, Some(REVIEW_ONLY)),
        KeyBinding::new("enter", OpenClaim, Some(REVIEW_ONLY)),
        KeyBinding::new("a", Approve, Some(REVIEW_ONLY)),
        KeyBinding::new("r", Reject, Some(REVIEW_ONLY)),
        KeyBinding::new("s", Skip, Some(REVIEW_ONLY)),
    ]);
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum View {
    Index,
    // A page by its id.
    Page(String),
    Review,
}

// Asks a new chat the question with the wiki's claims; the shell sends it and shows the chat.
#[derive(Clone)]
pub struct AskChat {
    pub text: String,
    pub profile: String,
    // Kept by the page over a failed send; without one the store keeps it by the text.
    pub id: Option<String>,
}

// Shows a claim without a page on the Memory page, by its row key.
pub struct OpenMemory(pub String);

pub struct Wiki {
    hub: Entity<Hub>,
    pub focus: FocusHandle,
    // How wide the page is.
    pub room: Pixels,
    pub view: View,
    search: Entity<InputState>,
    // The search shows over the list.
    finding: bool,
    form: Option<Form>,
    new_page: Field<InputState>,
    first_fact: Field<TextareaState>,
    // The section a new page gets.
    section: String,
    section_open: bool,
    ask: Field<InputState>,
    // The field whose question is on its way to a chat.
    sending: Option<String>,
    draft: Field<TextareaState>,
    // The title of the open page while it is renamed.
    name: Field<InputState>,
    renaming: bool,
    desk: Desk,
    // The fact of the open page the keys act on, and that of the list of what waits.
    cursor: Option<String>,
    review_at: Option<String>,
    // What was decided just now, which shows until Next.
    answered: Option<Answered>,
    // Asks before several facts are decided at once.
    question: Option<Question>,
    // The one after it came up just now.
    rest: Rest,
    // The groups of the list that are folded.
    folded: HashSet<String>,
    // The display options: all pages by their last change, what may be old, and the pages that were put away.
    by_change: bool,
    show_old: bool,
    show_away: bool,
    before_open: bool,
    // The rows of the view that shows.
    list: LongList,
    // Where the index was scrolled to when a page opened from it.
    index_at: Top,
    // The page was opened from what waits, so Back leads there.
    from_review: bool,
    library: Memo<(u64, i64), Library>,
    hits: Memo<(u64, String), Hits>,
    page_data: Memo<((u64, i64), String), PageData>,
    review: Memo<u64, rules::ReviewList>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<Open> for Wiki {}
impl EventEmitter<AskChat> for Wiki {}
impl EventEmitter<OpenMemory> for Wiki {}
impl EventEmitter<OpenSession> for Wiki {}

impl Wiki {
    pub fn new(hub: Entity<Hub>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search the Library"));
        let new_page = cx.new(|cx| InputState::new(window, cx).placeholder("Name, such as Deliveries"));
        let area = |hint: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 10).placeholder(hint))
        };
        let first_fact = area("First fact, or leave it empty...", window, cx);
        let ask = cx.new(|cx| InputState::new(window, cx).placeholder("What do you want to know?"));
        let draft = area("What is true?", window, cx);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        let desk = Desk::new(hub.clone(), window, cx);
        let mut subs = vec![
            cx.observe_in(&hub, window, |w, _, window, cx| {
                w.desk.follow(window, cx);
                cx.notify();
            }),
            cx.subscribe(&search, |w, _, ev: &InputEvent, cx| {
                if let InputEvent::Change = ev {
                    w.list.top();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&name, window, |w, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    w.save_name(window, cx);
                }
            }),
            cx.subscribe_in(&ask, window, |w, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::PressEnter { .. } => w.send_ask(cx),
                InputEvent::Blur => w.stash(cx),
                // The button is on once there are words.
                InputEvent::Change => cx.notify(),
                InputEvent::Focus => {}
            }),
            cx.subscribe_in(&new_page, window, |w, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => w.create_page(window, cx),
                InputEvent::Blur => w.stash(cx),
                InputEvent::Change => cx.notify(),
                InputEvent::Focus => {}
            }),
        ];
        for field in [&first_fact, &draft, &desk.edit.input] {
            subs.push(
                cx.subscribe_in(field, window, |w, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::PressEnter { secondary: true, .. } => w.send_form(window, cx),
                    InputEvent::Blur => w.stash(cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                }),
            );
        }
        Self {
            hub,
            focus: cx.focus_handle(),
            room: px(1200.),
            view: View::Index,
            search,
            finding: false,
            form: None,
            new_page: Field::new(new_page),
            first_fact: Field::new(first_fact),
            section: rules::PAGES.into(),
            section_open: false,
            ask: Field::new(ask),
            sending: None,
            draft: Field::new(draft),
            name: Field::new(name),
            renaming: false,
            desk,
            cursor: None,
            review_at: None,
            answered: None,
            question: None,
            rest: Rest::default(),
            folded: HashSet::new(),
            by_change: false,
            show_old: false,
            show_away: false,
            before_open: false,
            list: LongList::default(),
            index_at: Top::default(),
            from_review: false,
            library: Memo::default(),
            hits: Memo::default(),
            page_data: Memo::default(),
            review: Memo::default(),
            _subs: subs,
        }
    }

    fn rows<'a>(&self, table: &str, cx: &'a App) -> &'a [Row] {
        self.hub.read(cx).rows(table)
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    // The shown page: a live, proposed or retired one.
    pub fn page(&self, id: &str, cx: &App) -> Option<Row> {
        self.rows("pages", cx)
            .iter()
            .find(|p| text(p, "id") == id && !deleted(p) && state(p) != Some("rejected"))
            .cloned()
    }

    // Keeps what is typed in the open fields, for when they are left and when the app quits.
    pub fn stash(&self, cx: &mut App) {
        self.new_page.stash(cx);
        self.ask.stash(cx);
        for field in [&self.first_fact, &self.draft, &self.desk.edit] {
            field.stash(cx);
        }
    }

    // Mordin does not answer, so nothing can be approved.
    fn away(&self, cx: &App) -> bool {
        self.hub.read(cx).unsynced.is_some()
    }

    // Shows the search over the list and gives it the keys.
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view != View::Index {
            self.go(View::Index, window, cx);
        }
        self.finding = true;
        self.search.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finding = false;
        self.search.update(cx, |i, cx| i.set_value("", window, cx));
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn page_key(&self) -> String {
        match &self.view {
            View::Page(id) => format!("page:{id}"),
            View::Index | View::Review => "wiki".into(),
        }
    }

    pub fn go(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.close_form(cx);
        self.leave_index(window, cx);
        self.view = view;
        self.cursor = None;
        self.before_open = false;
        self.renaming = false;
        self.from_review = false;
        self.answered = None;
        self.question = None;
        self.list.top();
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn leave_index(&mut self, window: &Window, cx: &App) {
        if self.view == View::Index {
            self.index_at = self.list.at();
            keys::leave(CONTEXT, window, cx);
        }
    }

    pub fn open(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.go(View::Page(id.to_string()), window, cx);
    }

    // The claim where it lives: on its page, or on the Memory page.
    fn open_claim(&mut self, f: &Row, window: &mut Window, cx: &mut Context<Self>) {
        match page_of(f) {
            Some(id) => {
                self.open(id, window, cx);
                self.before_open = state(f) == Some("retired");
                self.cursor = Some(key(f));
                self.list.ask();
            }
            None => {
                self.leave_index(window, cx);
                cx.emit(OpenMemory(key(f)));
            }
        }
    }

    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stash(cx);
        if self.form.is_some() {
            self.close_form(cx);
            self.focus.focus(window, cx);
        } else if self.question.take().is_some() {
            cx.notify();
        } else if self.renaming {
            self.renaming = false;
            self.focus.focus(window, cx);
            cx.notify();
        } else if self.view != View::Index {
            let to = if self.from_review { View::Review } else { View::Index };
            self.go(to, window, cx);
            if self.view == View::Index {
                self.list.put(self.index_at);
                keys::again(CONTEXT, window, cx);
            }
        } else if self.finding {
            self.close_search(window, cx);
        }
    }

    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.view == View::Review {
            self.answered = None;
            let order = self.review_order(cx);
            let at = self.review_focus(&order);
            self.review_at = rules::step_claim(&order, at.as_deref(), down);
        } else if let View::Page(id) = &self.view {
            let order = self.page_order(id, cx);
            self.cursor = rules::step_claim(&order, self.cursor.as_deref(), down);
        }
        self.list.ask();
        cx.notify();
    }

    // Enter: over what waits the next one after an answer, else the fact's page; on a page the words of the fact.
    fn open_key(&mut self, _: &OpenClaim, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == View::Review {
            if self.answered.is_some() {
                return self.next(cx);
            }
            let at = self.review_focus(&self.review_order(cx));
            if let Some(f) = at.and_then(|k| self.desk.find(&k, cx)) {
                self.open_from_review(&f, window, cx);
            }
        } else if let Some(k) = self.cursor.clone() {
            let waits = self.desk.find(&k, cx).is_some_and(|f| state(&f) == Some("proposed"));
            let form = if waits { Form::Approve(k) } else { Form::Change(k) };
            self.start(form, window, cx);
        }
    }

    // Escape gives up what is typed in the field it is pressed in, then leads back.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_page.escape(window, cx);
        self.ask.escape(window, cx);
        for field in [&mut self.first_fact, &mut self.draft, &mut self.desk.edit] {
            field.escape(window, cx);
        }
        self.back(window, cx);
    }

    fn back_key(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        self.escape(window, cx);
    }

    pub fn set_query(&mut self, q: String, window: &mut Window, cx: &mut Context<Self>) {
        self.finding = !q.is_empty();
        self.search.update(cx, |i, cx| i.set_value(q, window, cx));
        cx.notify();
    }

    fn say(&mut self, text: impl Into<String>, undo: Vec<Change>, cx: &mut Context<Self>) {
        self.desk.note.say(text, undo);
        cx.notify();
    }

    fn write(&mut self, table: &'static str, row: &Row, patch: Value, cx: &mut Context<Self>) {
        let (row, patch) = (row.clone(), patch.as_object().cloned().unwrap_or_default());
        self.hub.update(cx, |h, cx| h.edit_row(table, row, patch, cx));
    }

    // Does something to a claim and shows what the note says of it.
    fn act(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Desk, &mut App)) {
        f(&mut self.desk, cx);
        cx.notify();
    }

    pub fn rename(&mut self, page: &Row, window: &mut Window, cx: &mut Context<Self>) {
        self.renaming = true;
        let k = format!("page:{}:title", key(page));
        self.name.fill(k, text(page, "title"), window, cx);
        self.name.input.update(cx, |i, cx| {
            i.focus(window, cx);
            i.select_all(window, cx);
        });
        cx.notify();
    }

    fn save_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.renaming) {
            return;
        }
        let View::Page(id) = self.view.clone() else { return };
        let Some(page) = self.page(&id, cx) else { return };
        let (old, new) = (text(&page, "title").to_owned(), self.name.text(cx).trim().to_owned());
        self.name.clear(window, cx);
        self.focus.focus(window, cx);
        if !new.is_empty() && new != old {
            let (to, from) = (json!({ "title": new }), json!({ "title": old }));
            self.act(cx, |d, cx| d.edit_one("pages", &page, to, from, "Renamed", cx));
        }
        cx.notify();
    }

    fn move_to(&mut self, page: &Row, section: &str, cx: &mut Context<Self>) {
        let old = json!({ "section": page.get("section").cloned().unwrap_or(Value::Null) });
        let done = format!("Moved to {section}");
        self.act(cx, |d, cx| {
            d.edit_one("pages", page, json!({ "section": section }), old, done, cx);
        });
    }

    fn cite(&mut self, f: &Row, page: &str, cx: &mut Context<Self>) {
        let body = rules::claim_cite(f, page, |at| crate::time::when(at, now_ms()));
        cx.write_to_clipboard(ClipboardItem::new_string(body));
        self.say("Copied", Vec::new(), cx);
    }

    fn archive(&mut self, page: &Row, window: &mut Window, cx: &mut Context<Self>) {
        let done = format!("{} is put away", page_title(page));
        self.act(cx, |d, cx| {
            d.edit_one(
                "pages",
                page,
                json!({ "state": "retired" }),
                json!({ "state": null }),
                done,
                cx,
            );
        });
        // The index keeps its place when a row in it is archived.
        if self.view != View::Index {
            self.go(View::Index, window, cx);
        }
    }

    fn restore(&mut self, page: &Row, cx: &mut Context<Self>) {
        let done = format!("{} is back", page_title(page));
        let (to, from) = (json!({ "state": null }), json!({ "state": "retired" }));
        self.act(cx, |d, cx| d.edit_one("pages", page, to, from, done, cx));
    }

    fn send_ask(&mut self, cx: &mut Context<Self>) {
        let q = self.ask.text(cx).trim().to_string();
        if q.is_empty() || self.sending.is_some() {
            return;
        }
        self.sending = Some(self.ask.key().to_string());
        let page = match &self.view {
            View::Page(id) => Some(id.clone()),
            _ => None,
        };
        let profile = page
            .as_deref()
            .and_then(|id| self.page(id, cx))
            .map_or("work".to_string(), |p| text(&p, "profile").to_string());
        let body = rules::wiki_ask_text(
            &q,
            self.rows("pages", cx),
            self.rows("facts", cx),
            page.as_deref(),
            now_ms(),
        );
        cx.emit(AskChat {
            text: body,
            profile,
            id: None,
        });
    }

    // The question leaves its box once a chat has it.
    pub fn asked(&mut self, sent: Result<(), String>, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.sending.take().unwrap_or_default();
        if let Err(e) = sent {
            return self.say(e, Vec::new(), cx);
        }
        Unsaved::forget(&from, cx);
        // Another page's question may be in the field by now.
        if self.ask.key() == from {
            self.ask.clear(window, cx);
            self.form = self.form.take().filter(|f| *f != Form::Ask);
        }
        cx.notify();
    }

    // What shows, for Back and Forward.
    pub fn place(&self) -> Spot {
        let top = self.list.at();
        match &self.view {
            View::Index => Spot::new(&[], top),
            View::Page(id) => Spot::new(&["page", id], top),
            View::Review => Spot::new(&["review"], top),
        }
    }

    // Shows that again; false when it is gone.
    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let view = match spot.parts().as_slice() {
            [] => View::Index,
            ["page", id] if self.page(id, cx).is_some() => View::Page((*id).to_owned()),
            ["review"] => View::Review,
            _ => return false,
        };
        if self.view != view {
            self.go(view, window, cx);
        }
        self.list.put(spot.top);
        if self.view == View::Index {
            keys::again(CONTEXT, window, cx);
        }
        cx.notify();
        true
    }

    // What a chat reads of it: the open page or Review, else the pages that show.
    pub fn page_text(&self, cx: &App) -> PageText {
        let (pages, facts) = (self.rows("pages", cx), self.rows("facts", cx));
        let page = PageText::new("Library");
        let claim = |f: &Row| format!("{} ({})", text(f, "text"), page_text::ids(f));
        match &self.view {
            View::Page(id) => {
                let Some(row) = self.page(id, cx) else { return page };
                let mut page = page
                    .on(&page_title(&row))
                    .line(page_text::ids(&row))
                    .fact("Summary", text(&row, "summary"));
                if let Some(on) = facts.iter().find(|f| Some(key(f)) == self.cursor) {
                    page = page.fact("Selected claim", claim(on));
                }
                for g in rules::page_claims(facts, Some(id), rules::ANY_AGE) {
                    page = page.list(&g.heading, g.claims.iter().map(|c| claim(&c.fact)));
                }
                page
            }
            View::Review => {
                let list = rules::review_list(pages, facts);
                let page = page.on("To approve");
                let sections = list.sections.iter();
                sections.fold(page, |page, s| page.list(&s.title, s.claims.iter().map(claim)))
            }
            View::Index => {
                let q = self.query(cx);
                let line = |p: &Row| format!("{} ({})", page_title(p), page_text::ids(p));
                if q.is_empty() {
                    let sections = rules::sections(pages);
                    return sections
                        .iter()
                        .fold(page, |page, (name, ps)| page.list(name, ps.iter().map(&line)));
                }
                let (found, claims) = rules::search_wiki(pages, facts, &q);
                page.fact("Search", &q)
                    .list("Pages", found.iter().map(|p| line(p)))
                    .list("Claims", claims.iter().map(|f| claim(f)))
            }
        }
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let now = now_ms();
        let (pages, facts) = (self.rows("pages", cx), self.rows("facts", cx));
        let view = match &self.view {
            View::Index => {
                let q = self.query(cx);
                if q.is_empty() {
                    json!({
                        "kind": "index",
                        "toReview": rules::page_proposals(facts).len(),
                        "sections": rules::sections(pages).iter().map(|(n, ps)| json!({
                            "name": n, "pages": ps.iter().map(page_title).collect::<Vec<_>>(),
                        })).collect::<Vec<_>>(),
                        "stale": index::stale_on_pages(facts, pages, self.rows("meetings", cx), now).len(),
                        "drift": rules::drift_facts(facts, pages, self.rows("meetings", cx), now, 90).len(),
                    })
                } else {
                    let (ps, fs) = rules::search_wiki(pages, facts, &q);
                    json!({
                        "kind": "search",
                        "pages": ps.iter().map(|p| page_title(p)).collect::<Vec<_>>(),
                        "claims": fs.iter().map(|f| text(f, "text")).collect::<Vec<_>>(),
                    })
                }
            }
            View::Page(id) => {
                let pid = Some(id.as_str());
                json!({
                    "kind": "page",
                    "id": id,
                    "title": self.page(id, cx).map(|p| page_title(&p)),
                    "groups": rules::page_claims(facts, pid, rules::ANY_AGE).iter().map(|g| json!({
                        "heading": g.heading,
                        "claims": g.claims.iter().map(|c| text(&c.fact, "text")).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                    "at": self.cursor,
                    "pending": rules::proposals(facts).iter().filter(|f| page_of(f) == pid).count(),
                    "before": rules::older_claims(facts, pid, rules::ANY_AGE).len(),
                    "editing": self.desk.editing,
                })
            }
            View::Review => {
                let v = rules::review_list(pages, facts);
                json!({
                    "kind": "review",
                    "sections": v.sections.iter().map(|s| json!({
                        "title": s.title, "claims": s.claims.iter().map(|f| text(f, "text")).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                    "at": self.review_focus(&self.review_order(cx)),
                    "answered": self.answered.as_ref().map(|a| a.yes),
                })
            }
        };
        let clash = self
            .desk
            .edited(cx)
            .is_some_and(|(_, row)| self.desk.edit.clash(&row, cx));
        json!({
            "view": view, "form": self.form.as_ref().map(|f| format!("{f:?}")), "query": self.query(cx), "note": self.desk.note.text, "undo": self.desk.note.can_undo(),
            "typed": { "page": self.new_page.text(cx), "ask": self.ask.text(cx),
                "claim": self.draft.text(cx), "edit": self.desk.edit.text(cx) },
            "clash": clash,
        })
    }

    fn close_note(&mut self, undo: bool, cx: &mut Context<Self>) {
        if let Some(done) = self.answered.take().filter(|_| undo) {
            self.review_at = Some(key(&done.fact));
        }
        self.act(cx, |d, cx| d.close_note(undo, cx));
    }

    // What the shown Undo does, for ⌘Z.
    pub fn undo_last(&mut self, cx: &mut Context<Self>) {
        if self.desk.note.can_undo() {
            self.close_note(true, cx);
        }
    }

    // What the last action did, with its Undo.
    fn note_el(&self, cx: &mut Context<Self>) -> Option<Div> {
        let c = crate::theme::Theme::of(cx).c;
        let close = cx.listener(|w, undo: &bool, _, cx| w.close_note(*undo, cx));
        self.desk.note.el("wiki-note", close, &c)
    }
}

impl Render for Wiki {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.view.clone() {
            View::Index => self.index_el(cx),
            View::Page(id) => self.page_el(&id, cx),
            View::Review => self.review_el(cx),
        };
        // An answer about one fact has its Undo in its place.
        let note = self.answered.is_none().then(|| self.note_el(cx)).flatten();
        let root = div().id("wiki");
        let own = |name: &'static str| {
            let mut keys = KeyContext::default();
            keys.add(CONTEXT);
            keys.add(name);
            keys
        };
        let root = match self.view {
            View::Index => keys::over(root, CONTEXT, None),
            View::Page(_) => root.key_context(own(PAGE)),
            View::Review => root
                .key_context(own(REVIEW))
                .on_action(cx.listener(Self::approve_key))
                .on_action(cx.listener(Self::reject_key))
                .on_action(cx.listener(Self::skip_key)),
        };
        root.on_action(cx.listener(|w, _: &NextClaim, _, cx| w.step(true, cx)))
            .on_action(cx.listener(|w, _: &PrevClaim, _, cx| w.step(false, cx)))
            .on_action(cx.listener(Self::open_key))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::back_key))
            .on_action(cx.listener(|w, _: &gpui_kit::component::input::Escape, window, cx| w.escape(window, cx)))
            .size_full()
            .child(kit::noted(body, note))
            .children(self.question_el(cx))
            .children(self.form_el(cx))
    }
}
