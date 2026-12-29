// Commits: those of the branch or of all branches by day, with what is not pushed first, a search over them, and the
// question which two versions to compare. A row opens its commit (commit.rs) and the path leads back to the same row.
// The page has the keys: ↑ and ↓ move over the commits or the files of the open one, Enter opens a commit, Page Up and Page
// Down read on, / and ⌘F search, and Escape takes one step back, at last to Changes.
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use crate::page_text::PageText;
use crate::theme::kit::Tip as _;
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Avatar, Button, Field, IconButton, Modal};

use super::commit::{Shown, WORKTREE, What};
use super::rules::step_to;
use super::{Leads, OpenFile, frame};
use crate::diff::{Shape, counts};
use crate::net::{Api, GraphCommit};
use crate::shell::FindInChat;
use crate::theme::Colors;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Theme, group_line, kit, nothing, tokens};
use crate::time::{clock, day, day_start, now_ms, stamp};
use crate::workspace::files::fetch;

actions!(history, [NextRow, PrevRow, NextPage, PrevPage, OpenRow, StepBack]);

const CONTEXT: &str = "History";
// Typing in a field is left to it.
const PAGE_ONLY: &str = "History && !Input";

const PAGE: usize = 200;
// How long the typing rests before a search goes out.
const REST: Duration = Duration::from_millis(200);
// A commit and the line over a day are of one height, as the list wants it.
const ROW_H: Pixels = px(36.);
const DAY: i64 = 24 * 60 * 60 * 1000;
const NOT_PUSHED: &str = "Not pushed";
const COMPARE_W: Pixels = px(560.);
// The rows Page Up and Page Down go over.
const ROWS: isize = 20;

pub fn init(cx: &mut App) {
    cx.bind_keys([
        // From a field too, where it leads to the rows.
        KeyBinding::new("down", NextRow, Some(CONTEXT)),
        KeyBinding::new("up", PrevRow, Some(PAGE_ONLY)),
        KeyBinding::new("pagedown", NextPage, Some(PAGE_ONLY)),
        KeyBinding::new("pageup", PrevPage, Some(PAGE_ONLY)),
        KeyBinding::new("enter", OpenRow, Some("History && !Input && !Control")),
        KeyBinding::new("/", FindInChat, Some(PAGE_ONLY)),
        KeyBinding::new("escape", StepBack, Some(PAGE_ONLY)),
    ]);
}

// Asks to show the changes list again.
pub struct CloseHistory;

// The commits a search found.
#[derive(Default)]
struct Found {
    commits: Rc<Vec<GraphCommit>>,
    more: bool,
    at: usize,
    // The words the commits are for; none before the first answer.
    text: Option<String>,
    // The commit the search did not load from, and why.
    failed: Option<(usize, String)>,
    scroll: UniformListScrollHandle,
}

pub struct History {
    pub focus: FocusHandle,
    pub(super) api: Api,
    pub(super) chat: String,
    // The name of the chat's folder.
    pub folder: String,
    rows: Rc<Vec<GraphCommit>>,
    // The branch the folder is on, and its commits that no remote branch has.
    branch: String,
    local: HashSet<String>,
    // Those of every branch show.
    all: bool,
    // The days that are folded.
    folded: HashSet<String>,
    // The field of the search shows.
    searching: bool,
    more: bool,
    loaded: bool,
    // The row the keys act on.
    at: usize,
    // The commit the graph did not load from, and why.
    unpaged: Option<(usize, String)>,
    // An answer about the graph to an earlier request is dropped.
    asked: u64,
    scroll: UniformListScrollHandle,
    query: Entity<InputState>,
    found: Option<Found>,
    searches: u64,
    search_soon: Option<Task<()>>,
    // Enter was pressed before the commits were here.
    opens_first: bool,
    a: Entity<InputState>,
    b: Entity<InputState>,
    three: bool,
    // The fields of Compare show.
    pub(super) comparing: bool,
    note: Option<&'static str>,
    pub(super) shown: Option<Shown>,
    pub(super) reads: u64,
    pub(super) shape: Shape,
    _subs: Vec<Subscription>,
}

impl EventEmitter<CloseHistory> for History {}
impl EventEmitter<Leads> for History {}
impl EventEmitter<OpenFile> for History {}

// What the list shows: the line over a day with how many it has, a commit by its place, or the way to more.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Day(String, usize),
    Commit(usize),
    More,
}

fn is_stash(c: &GraphCommit) -> bool {
    c.refs.iter().any(|r| r.kind == "stash")
}

fn day_name(at: i64, now: i64) -> String {
    match (day_start(now) - day_start(at)) / DAY {
        i64::MIN..=0 => "Today".into(),
        // A day with the change to summer time is an hour shorter.
        1 => "Yesterday".into(),
        _ => day(at, now),
    }
}

// The clock today, else the day.
pub fn made(at: i64, now: i64) -> String {
    if day_start(at) == day_start(now) {
        clock(at)
    } else {
        day_name(at, now)
    }
}

impl History {
    pub fn new(api: Api, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |hint: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let query = input("Words, author:, file: or sha:");
        let a = input("A branch or a commit");
        let b = input("The newest commit");
        let mut subs: Vec<Subscription> = [&a, &b]
            .into_iter()
            .map(|i| {
                cx.subscribe(i, |h, _, ev: &InputEvent, cx| {
                    if let InputEvent::PressEnter { .. } = ev {
                        h.compare(cx);
                    }
                })
            })
            .collect();
        subs.push(
            cx.subscribe_in(&query, window, |h, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => h.typed(cx),
                InputEvent::PressEnter { .. } => h.enter_query(window, cx),
                _ => {}
            }),
        );
        Self {
            focus: cx.focus_handle(),
            api,
            chat: String::new(),
            folder: String::new(),
            rows: Rc::default(),
            branch: String::new(),
            local: HashSet::new(),
            all: false,
            folded: HashSet::new(),
            searching: false,
            more: false,
            loaded: false,
            at: 0,
            unpaged: None,
            asked: 0,
            scroll: UniformListScrollHandle::new(),
            query,
            found: None,
            searches: 0,
            search_soon: None,
            opens_first: false,
            a,
            b,
            three: false,
            comparing: false,
            note: None,
            shown: None,
            reads: 0,
            shape: Shape::default(),
            _subs: subs,
        }
    }

    pub fn set_chat(&mut self, chat: &str, cx: &mut Context<Self>) {
        self.chat = chat.to_owned();
        self.shown = None;
        self.found = None;
        self.search_soon = None;
        self.unpaged = None;
        self.rows = Rc::default();
        self.local.clear();
        self.branch.clear();
        self.folded.clear();
        self.searching = false;
        self.more = false;
        self.loaded = false;
        self.at = 0;
        self.reload(cx);
    }

    // Shows the graph from its newest commit, with the keys on it.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = None;
        self.comparing = false;
        self.searching = false;
        self.at = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.clear_search(window, cx);
        self.focus.focus(window, cx);
        self.reload(cx);
    }

    // The rows stay until the new ones are here.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.load_page(0, cx);
    }

    fn load_page(&mut self, skip: usize, cx: &mut Context<Self>) {
        if self.chat.is_empty() {
            return;
        }
        self.asked += 1;
        let (api, chat, asked, all) = (self.api.clone(), self.chat.clone(), self.asked, self.all);
        fetch(
            cx,
            move || api.graph(&chat, skip, PAGE, all),
            move |h, r, cx| {
                if h.asked != asked {
                    return;
                }
                match r {
                    Ok(page) => {
                        h.unpaged = None;
                        h.loaded = true;
                        h.more = page.more;
                        let on = h.rows.get(h.at).map(|r| r.hash.clone());
                        if skip == 0 {
                            h.rows = Rc::default();
                            h.branch = page.head;
                            h.local = page.local.into_iter().collect();
                        }
                        h.append(page.commits);
                        if skip == 0 {
                            h.at = on.and_then(|hash| h.row_of(&hash)).unwrap_or(0);
                        }
                    }
                    Err(e) => h.unpaged = Some((skip, e.to_string())),
                }
                cx.notify();
            },
        );
    }

    // What git set aside is in Kept copies. Those that are not pushed come first.
    fn append(&mut self, page: Vec<GraphCommit>) {
        let mut all = (*self.rows).clone();
        all.extend(page.into_iter().filter(|c| !is_stash(c)));
        all.sort_by_key(|c| !self.local.contains(&c.hash));
        self.rows = Rc::new(all);
    }

    // The next page of the commits or of what was found.
    fn load_more(&mut self, cx: &mut Context<Self>) {
        match &self.found {
            Some(f) => self.search(f.commits.len(), cx),
            None => self.load_page(self.rows.len(), cx),
        }
    }

    fn row_of(&self, hash: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.hash == hash)
    }

    // The words in the search field changed.
    fn typed(&mut self, cx: &mut Context<Self>) {
        self.searches += 1;
        if self.query.read(cx).value().trim().is_empty() {
            self.found = None;
            self.search_soon = None;
            return cx.notify();
        }
        self.found.get_or_insert_default();
        self.search_soon = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            let _ = this.update(cx, |h, cx| h.search(0, cx));
        }));
        cx.notify();
    }

    fn search(&mut self, skip: usize, cx: &mut Context<Self>) {
        let text = self.query.read(cx).value().trim().to_owned();
        if text.is_empty() || self.chat.is_empty() {
            return;
        }
        self.searches += 1;
        let (api, chat, asked) = (self.api.clone(), self.chat.clone(), self.searches);
        let q = text.clone();
        fetch(
            cx,
            move || api.search_commits(&chat, &q, skip, PAGE),
            move |h, r, cx| {
                let Some(f) = h.found.as_mut().filter(|_| h.searches == asked) else {
                    return;
                };
                match r {
                    Ok(page) => {
                        let mut all = if skip == 0 { vec![] } else { (*f.commits).clone() };
                        if skip == 0 {
                            f.at = 0;
                            f.scroll.scroll_to_item(0, ScrollStrategy::Top);
                        }
                        all.extend(page.commits);
                        f.commits = Rc::new(all);
                        f.more = page.more;
                        f.text = Some(text);
                        f.failed = None;
                    }
                    Err(e) => f.failed = Some((skip, e.to_string())),
                }
                if std::mem::take(&mut h.opens_first) {
                    h.open_row(cx);
                }
                cx.notify();
            },
        );
    }

    // Enter opens the first commit found, also when it is pressed before the answer is here.
    fn enter_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.query.read(cx).value().trim().to_owned();
        if typed.is_empty() {
            return;
        }
        self.focus.focus(window, cx);
        // The last letters may not have been told yet.
        let found = self.found.as_ref().and_then(|f| f.text.as_ref());
        if found == Some(&typed) {
            self.open_row(cx);
        } else {
            self.opens_first = true;
        }
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.found = None;
        self.search_soon = None;
        self.searches += 1;
        self.opens_first = false;
        self.query.update(cx, |q, cx| q.set_value("", window, cx));
    }

    fn focus_search(&mut self, _: &FindInChat, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_shown();
        self.opens_first = false;
        self.searching = true;
        self.query.update(cx, |q, cx| {
            q.focus(window, cx);
            q.select_all(window, cx);
        });
        cx.notify();
    }

    fn compare(&mut self, cx: &mut Context<Self>) {
        let a = self.a.read(cx).value().trim().to_owned();
        let b = match self.b.read(cx).value().trim() {
            "" => "HEAD".to_owned(),
            b => b.to_owned(),
        };
        if a.is_empty() {
            self.note = Some("Type a branch, tag or hash to compare from");
            return cx.notify();
        }
        self.note = None;
        let three = self.three;
        self.show(What::Range { a, b, three }, None, cx);
    }

    // Asks which two versions to compare, from the default branch when nothing was typed yet.
    pub fn ask_compare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.comparing = true;
        self.note = None;
        if self.a.read(cx).value().is_empty() {
            self.a.update(cx, |a, cx| a.set_value("main", window, cx));
        }
        cx.notify();
    }

    // What the commit changed against its first parent, with `file` open.
    pub fn show_commit(&mut self, c: &GraphCommit, file: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.comparing = false;
        self.focus.focus(window, cx);
        self.show(What::Commit(c.clone()), file, cx);
    }

    pub fn show_range(&mut self, from: &str, to: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.a.update(cx, |s, cx| s.set_value(from.to_owned(), window, cx));
        self.b.update(cx, |s, cx| s.set_value(to.to_owned(), window, cx));
        self.three = false;
        self.focus.focus(window, cx);
        self.compare(cx);
    }

    // How many commits the list has, with "Load more", and the one the keys act on.
    fn list(&self) -> (usize, usize) {
        match &self.found {
            Some(f) => (f.commits.len() + usize::from(f.more), f.at),
            None => (self.rows.len() + usize::from(self.more), self.at),
        }
    }

    fn commits(&self) -> &Rc<Vec<GraphCommit>> {
        self.found.as_ref().map_or(&self.rows, |f| &f.commits)
    }

    // The commits by day, with those that are not pushed first.
    fn lines(&self) -> Vec<Line> {
        let (now, commits) = (now_ms(), self.commits());
        let name = |c: &GraphCommit| {
            if self.found.is_none() && self.local.contains(&c.hash) {
                NOT_PUSHED.to_owned()
            } else {
                day_name(c.at as i64, now)
            }
        };
        let mut out: Vec<Line> = vec![];
        let mut head = None;
        for (i, commit) in commits.iter().enumerate() {
            let name = name(commit);
            match head.and_then(|at: usize| out.get_mut(at)) {
                Some(Line::Day(day, n)) if *day == name => *n += 1,
                _ => {
                    head = Some(out.len());
                    out.push(Line::Day(name.clone(), 1));
                }
            }
            if !self.folded.contains(&name) {
                out.push(Line::Commit(i));
            }
        }
        if self.list().0 > commits.len() {
            out.push(Line::More);
        }
        out
    }

    fn set_at(&mut self, i: usize) {
        let (at, scroll) = match &mut self.found {
            Some(f) => (&mut f.at, &f.scroll),
            None => (&mut self.at, &self.scroll),
        };
        *at = i;
        let scroll = scroll.clone();
        let of = |l: &Line| match l {
            Line::Commit(at) => *at == i,
            Line::More => i == self.commits().len(),
            Line::Day(..) => false,
        };
        if let Some(line) = self.lines().iter().position(of) {
            scroll.scroll_to_item(line, ScrollStrategy::Nearest);
        }
    }

    fn is_typing(&self, window: &Window, cx: &App) -> bool {
        let fields = [&self.query, &self.a, &self.b];
        fields.into_iter().any(|i| i.focus_handle(cx).is_focused(window))
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let typing = self.is_typing(window, cx);
        self.focus.focus(window, cx);
        if typing {
            return cx.notify();
        }
        if self.shown.is_some() {
            return self.step_file(by, cx);
        }
        let (n, at) = self.list();
        if let Some(next) = step_to(n, Some(at), by) {
            self.set_at(next);
        }
        cx.notify();
    }

    fn page(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown.is_some() {
            self.read_on(down, cx);
        } else {
            self.step(if down { ROWS } else { -ROWS }, window, cx);
        }
    }

    // Opens the commit the keys are on, or loads more on the last row.
    fn open_row(&mut self, cx: &mut Context<Self>) {
        if self.shown.is_some() {
            return;
        }
        let (n, at) = self.list();
        let commit = match &self.found {
            Some(f) => f.commits.get(at).cloned(),
            None => self.rows.get(at).cloned(),
        };
        match commit {
            Some(c) => self.show(What::Commit(c), None, cx),
            None if at < n => self.load_more(cx),
            None => {}
        }
    }

    // Back to the list, on the row of the commit that was open.
    fn leave_shown(&mut self) {
        let Some(s) = self.shown.take() else { return };
        self.reads += 1;
        if let (What::Commit(c), None) = (&s.what, &self.found)
            && let Some(i) = self.row_of(&c.hash)
        {
            self.at = i;
        }
        let (_, at) = self.list();
        self.set_at(at);
    }

    fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typing = self.is_typing(window, cx);
        self.focus.focus(window, cx);
        if self.comparing {
            self.comparing = false;
            self.note = None;
        } else if self.shown.is_some() {
            self.leave_shown();
        } else if self.searching {
            self.searching = false;
            self.clear_search(window, cx);
        } else if !typing {
            cx.emit(CloseHistory);
        }
        cx.notify();
    }

    // Why the commits could not be read. Without any the whole page says it.
    fn failed_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let (what, skip, why) = match (&self.found, &self.unpaged) {
            (Some(f), _) => {
                let (skip, why) = f.failed.as_ref()?;
                ("search the commits", *skip, why)
            }
            (None, Some((skip, why))) if *skip > 0 || !self.rows.is_empty() => ("load more of the commits", *skip, why),
            _ => return None,
        };
        let retry = kit::button("history-retry", "Try again", c).on_click(cx.listener(move |h, _, _, cx| {
            if h.found.is_some() {
                h.search(skip, cx);
            } else {
                h.load_page(skip, cx);
            }
        }));
        let line = crate::theme::failed(cx, format!("Could not {what}: {why}"), Some(retry), c);
        Some(line.w_auto().flex_none().mx(tokens::SPACE_16).mb(tokens::SPACE_8))
    }

    fn day_line(&self, name: &str, n: usize, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let (open, key) = (!self.folded.contains(name), name.to_owned());
        let line = group_line(SharedString::from(format!("day-{name}")), name.to_owned(), n, open, c);
        let line = line.on_click(cx.listener(move |h, _, _, cx| {
            if !h.folded.remove(&key) {
                h.folded.insert(key.clone());
            }
            cx.notify();
        }));
        div().px(tokens::SPACE_8).child(line).into_any_element()
    }

    fn commit_row(&self, i: usize, keys: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let (_, at) = self.list();
        let hover = c.background_row_hover;
        let row = div()
            .id(("commit", i))
            .relative()
            .flex()
            .w_full()
            .items_center()
            .gap(tokens::SPACE_8)
            .h(ROW_H)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .text_size(tokens::TEXT_SMALL)
            .whitespace_nowrap()
            .overflow_hidden()
            .cursor_pointer()
            .map(|d| {
                if i == at && keys {
                    kit::picked(d, keys, c)
                } else {
                    d.hover(move |d| d.bg(hover))
                }
            })
            .on_click(cx.listener(move |h, _, window, cx| {
                h.focus.focus(window, cx);
                h.set_at(i);
                h.open_row(cx);
            }));
        let framed = |row: Stateful<Div>| div().px(tokens::SPACE_8).child(row).into_any_element();
        let Some(commit) = self.commits().get(i) else {
            return framed(row.text_color(c.fg_muted).child("Load more"));
        };
        let small = |text: String| {
            div()
                .flex_none()
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(text)
        };
        let hash: String = commit.hash.chars().take(7).collect();
        let (at_ms, now) = (commit.at as i64, now_ms());
        // The branches and tags that stand on it.
        let names: Vec<&str> = commit.refs.iter().map(|r| r.name.as_str()).collect();
        let named = (!names.is_empty()).then(|| small(names.join(", ")).flex_shrink_1().max_w(px(260.)).truncate());
        let tip = format!("{} · {}", commit.author, stamp(at_ms, now));
        let row = row
            .child(kit::icon("git-commit", tokens::ICON, c.fg_muted).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(kit::cut(commit.subject.clone())),
            )
            .children(named)
            .child(small(hash).font_family(tokens::FONT_CODE))
            .child(Avatar::new(commit.author.clone()).small())
            .child(small(clock(at_ms)).w(px(38.)).text_right())
            .tip(tip);
        framed(row)
    }

    fn list_el(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let (scroll, ready, failed) = match &self.found {
            Some(f) => (&f.scroll, f.text.is_some(), f.failed.is_some()),
            None => (&self.scroll, self.loaded, self.unpaged.is_some()),
        };
        let lines = self.lines();
        if !lines.is_empty() {
            let c = *c;
            let id = if self.found.is_some() { "found" } else { "commits" };
            let more = self.commits().len();
            let n = lines.len();
            let rows = cx.processor(move |h: &mut Self, range: Range<usize>, window, cx| {
                let keys = h.focus.is_focused(window);
                range
                    .map(|at| match &lines[at] {
                        Line::Day(name, n) => h.day_line(name, *n, &c, cx),
                        Line::Commit(i) => h.commit_row(*i, keys, &c, cx),
                        Line::More => h.commit_row(more, keys, &c, cx),
                    })
                    .collect()
            });
            return uniform_list(id, n, rows)
                .track_scroll(scroll)
                .size_full()
                .into_any_element();
        }
        if failed {
            // The line above says why a search failed.
            let Some((_, why)) = self.unpaged.as_ref().filter(|_| self.found.is_none()) else {
                return div().into_any_element();
            };
            let again = Button::new("history-retry", "Try again").on_click(cx.listener(|h, _, _, cx| h.reload(cx)));
            let again = Some(again.into_any_element());
            return nothing("The commits could not be read", why.clone(), again, c).into_any_element();
        }
        if !ready {
            let loading = kit::loading("commits-loading", 8);
            return div().px(tokens::SPACE_16).child(loading).into_any_element();
        }
        let text = self.found.as_ref().and_then(|f| f.text.as_ref());
        match text {
            Some(text) => {
                let under =
                    format!("Nothing matches “{text}”. You can also search with author:name, file:name or sha:hash.");
                nothing("No commits found", under, None, c)
            }
            None => nothing("No commits yet", "The first commit shows here.", None, c),
        }
        .into_any_element()
    }

    // The branch or all of them, and the search.
    fn tools(&self, cx: &Context<Self>) -> [AnyElement; 2] {
        let pick = |label: String, all: bool, now: bool| {
            let me = cx.weak_entity();
            Entry::toggle(label, now, move |_, cx| {
                let _ = me.update(cx, |h, cx| {
                    h.all = all;
                    h.at = 0;
                    h.rows = Rc::default();
                    h.loaded = false;
                    h.reload(cx);
                });
            })
        };
        let branch = if self.branch.is_empty() {
            "This branch".to_owned()
        } else {
            self.branch.clone()
        };
        let label = if self.all {
            "All branches".to_owned()
        } else {
            branch.clone()
        };
        let scope = Button::new("history-branch", label)
            .icon("git-branch")
            .round()
            .menu(vec![
                pick(branch, false, !self.all),
                pick("All branches".into(), true, self.all),
            ]);
        let search = IconButton::new("history-search", "Search commits", "search")
            .round()
            .on(self.searching)
            .on_click(cx.listener(|h, _, window, cx| {
                if h.searching {
                    h.step_back(window, cx);
                } else {
                    h.focus_search(&FindInChat, window, cx);
                }
            }));
        [scope.into_any_element(), search.into_any_element()]
    }

    fn head_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let me = cx.weak_entity();
        let entry = |label: &'static str, icon: &'static str, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let me = me.clone();
            Entry::new(label, icon, move |window, cx| {
                let _ = me.update(cx, |h, cx| act(h, window, cx));
            })
        };
        let path = frame::path(&self.folder, cx);
        let Some(s) = &self.shown else {
            let menu = vec![
                entry("Compare two versions", "diff", Self::ask_compare),
                entry("Refresh", "refresh", |h, _, cx| h.reload(cx)),
            ];
            return frame::head(path.here("Changes"), c)
                .child(menu::more("history-more", menu))
                .child(div().flex_1())
                .child(self.session_button(cx));
        };
        let back = on(cx, |h, window, cx| {
            h.focus.focus(window, cx);
            h.leave_shown();
            cx.notify();
        });
        let (add, del) = s.sums();
        let shape = |label: &'static str, on: bool, set: fn(&mut Shape)| {
            let me = me.clone();
            Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |h, cx| {
                    set(&mut h.shape);
                    h.reshape(cx);
                });
            })
        };
        let mut menu = vec![];
        if let What::Commit(commit) = &s.what {
            let hash = commit.hash.clone();
            menu.push(Entry::new("Copy hash", "copy", move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(hash.clone()));
            }));
            menu.push(entry("Compare with main", "diff", |h, window, cx| {
                if let Some(What::Commit(commit)) = h.shown.as_ref().map(|s| s.what.clone()) {
                    h.show_range("main", &commit.hash, window, cx);
                }
            }));
        } else {
            menu.push(entry("Compare two versions", "diff", Self::ask_compare));
        }
        menu.push(shape("Unified", !self.shape.split, |s| s.split = false).apart());
        menu.push(shape("Side by side", self.shape.split, |s| s.split = true));
        menu.push(shape("Hide changes in spaces", self.shape.no_spaces, |s| {
            s.no_spaces = !s.no_spaces
        }));
        frame::head(path.step("Commits", back).here(s.heading()), c)
            .child(counts(add, del, c))
            .child(menu::more("commit-more", menu))
            .child(div().flex_1())
            .child(self.session_button(cx))
    }

    fn session_button(&self, cx: &Context<Self>) -> IconButton {
        IconButton::new("history-session", "Open the session", "comment")
            .round()
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Leads::Chat)))
    }

    // The question which two versions to compare.
    fn compare_el(&self, cx: &mut Context<Self>) -> Modal {
        let close = |h: &mut Self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>| {
            h.comparing = false;
            h.note = None;
            h.focus.focus(window, cx);
            cx.notify();
        };
        let me = cx.weak_entity();
        let three = tilework_gpui::Checkbox::new("compare-three", "From where the two parted", self.three).on_change(
            move |on, _, cx| {
                let on = *on;
                let _ = me.update(cx, |h, cx| {
                    h.three = on;
                    cx.notify();
                });
            },
        );
        let me = cx.weak_entity();
        let disk = Button::new("compare-disk", "With the files on disk")
            .quiet()
            .on_click(move |_, window, cx| {
                let _ = me.update(cx, |h, cx| {
                    h.b.update(cx, |b, cx| b.set_value(WORKTREE, window, cx));
                    h.compare(cx);
                });
            });
        Modal::new("history-compare", "Compare two versions", cx.listener(close))
            .width(COMPARE_W)
            .focus(&self.a.focus_handle(cx))
            .child(Field::text("From", &self.a).error(self.note))
            .child(Field::text("With", &self.b).help("A branch, a tag or the number of a commit"))
            .child(three)
            .button(disk)
            .button(
                Button::new("compare-run", "Compare")
                    .primary()
                    .on_click(cx.listener(|h, _, _, cx| h.compare(cx))),
            )
    }

    // What a chat reads of it: the open commit, else the commits.
    pub fn page_text(&self) -> PageText {
        let page = PageText::new("Commits");
        if let Some(open) = &self.shown {
            return open.page_text(page);
        }
        let commit = |c: &GraphCommit| format!("{} {} by {}", c.hash, c.subject, c.author);
        let title = if self.found.is_some() {
            "Found commits"
        } else {
            "Commits"
        };
        page.list(title, self.commits().iter().map(commit))
    }

    pub fn bridge_state(&self) -> serde_json::Value {
        serde_json::json!({
            "commits": self.rows.len(),
            "at": self.list().1,
            "found": self.found.as_ref().map(|f| f.commits.iter().map(|c| &c.subject).collect::<Vec<_>>()),
            "shown": self.shown.as_ref().map(Shown::bridge_state),
            "comparing": self.comparing,
            "unpaged": self.unpaged.as_ref().map(|(_, why)| why),
        })
    }
}

impl Render for History {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The fields went away with the answer to a comparison.
        if !self.comparing
            && [&self.a, &self.b]
                .into_iter()
                .any(|i| i.focus_handle(cx).is_focused(window))
        {
            self.focus.focus(window, cx);
        }
        let c = Theme::of(cx).c;
        let listed = self.shown.is_none();
        let failed = listed.then(|| self.failed_el(&c, cx)).flatten();
        let body = match &self.shown {
            Some(s) => self.shown_el(s, cx).into_any_element(),
            None => self.list_el(&c, cx),
        };
        let tabs = listed.then(|| {
            frame::tabs(1, |_, _, cx| cx.emit(CloseHistory), cx)
                .child(div().flex_1())
                .children(self.tools(cx))
        });
        let search = (listed && self.searching).then(|| {
            div()
                .flex_none()
                .px(tokens::SPACE_16)
                .pb(tokens::SPACE_8)
                .child(Input::new(&self.query))
        });
        let ask = self.comparing.then(|| self.compare_el(cx));
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|h, _: &NextRow, window, cx| h.step(1, window, cx)))
            .on_action(cx.listener(|h, _: &PrevRow, window, cx| h.step(-1, window, cx)))
            .on_action(cx.listener(|h, _: &NextPage, window, cx| h.page(true, window, cx)))
            .on_action(cx.listener(|h, _: &PrevPage, window, cx| h.page(false, window, cx)))
            .on_action(cx.listener(|h, _: &OpenRow, _, cx| h.open_row(cx)))
            .on_action(cx.listener(Self::focus_search))
            .on_action(cx.listener(|h, _: &StepBack, window, cx| h.step_back(window, cx)))
            .on_action(cx.listener(|h, _: &Escape, window, cx| h.step_back(window, cx)))
            .flex()
            .flex_col()
            .size_full()
            .text_size(tokens::TEXT_BODY)
            .child(self.head_el(&c, cx))
            .children(tabs)
            .children(search)
            .children(failed)
            .child(div().flex_1().min_h_0().child(body))
            .children(ask)
    }
}
