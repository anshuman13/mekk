// Search beside Files (⇧⌘F): the words in every file of the chat folder, with case, word and regex options and include/exclude globs, results
// grouped by file; a result opens its file at the line. `replace` writes every match of one file or of all.
mod replace;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gpui_kit::component::input::{Enter, Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use replace::{Job, Work};

use super::{HITS, OpenFile, PreviewFile, fetch, files_text, hit_text, page, places_text};
use crate::net::{Api, Places, SearchHit, SearchQuery};
use crate::page_text::PageText;
use crate::shell::{FindInChat, ReplaceInFiles};
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, file_icon, keys, kit, tokens};

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;

// Files were written by a replace, so a shown file reads itself again.
pub struct FilesChanged;

// Whether a chat's file has text that is not saved.
type Unsaved = Box<dyn Fn(&str, &str, &App) -> bool>;

pub struct Search {
    api: Api,
    chat: String,
    q: Entity<InputState>,
    replace: Entity<InputState>,
    include: Entity<InputState>,
    exclude: Entity<InputState>,
    case: bool,
    word: bool,
    regex: bool,
    // The Replace field, and the folders to search in and to leave out: both from the menu.
    show_replace: bool,
    show_details: bool,
    pub hits: Vec<SearchHit>,
    more: bool,
    note: Option<String>,
    // Why the last search did not answer; the hits before it stay.
    failed: Option<String>,
    // Every place of the shown words, counted while the Replace field is open.
    places: Option<Vec<Places>>,
    // The replace of all files that waits for a yes.
    asks: Option<Job>,
    // Each chat's replace: the running one, or what the last did.
    works: HashMap<String, Work>,
    pub unsaved: Unsaved,
    // The words and choices that gave the hits on screen.
    shown: SearchQuery,
    searching: bool,
    // A search answered for the shown query, so no hits means no results.
    searched: bool,
    // The files whose hits are folded away.
    folded: HashSet<String>,
    // Bumped per search, so a slow reply to an older query is dropped.
    run: u64,
    pending: Option<Task<()>>,
    scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl Search {
    // What a chat reads of it.
    pub fn page_text(&self, cx: &App) -> String {
        let hits = self
            .hits
            .iter()
            .map(|h| format!("{}:{} {}", h.path, h.line, h.text.trim()));
        PageText::new("Search")
            .fact("Search in files", self.q.read(cx).value())
            .list("Found", hits)
            .text
    }
}

impl EventEmitter<OpenFile> for Search {}
impl EventEmitter<PreviewFile> for Search {}
impl EventEmitter<FilesChanged> for Search {}

impl Search {
    pub fn new(api: Api, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input =
            |p: &'static str, cx: &mut Context<Self>| cx.new(|cx| InputState::new(window, cx).placeholder(p));
        let q = input("Words in all files", cx);
        let replace = input("New text", cx);
        let include = input("Search in", cx);
        let exclude = input("Leave out", cx);
        let mut subs: Vec<_> = [&q, &include, &exclude]
            .into_iter()
            .map(|i| {
                cx.subscribe(i, |s, _, ev: &InputEvent, cx| match ev {
                    InputEvent::Change => s.later(cx),
                    InputEvent::PressEnter { .. } => s.search(cx),
                    _ => {}
                })
            })
            .collect();
        subs.push(cx.subscribe(&replace, |s, _, ev: &InputEvent, cx| {
            if let InputEvent::PressEnter { secondary: true, .. } = ev {
                s.ask_all(cx);
            }
        }));
        Self {
            api,
            chat: String::new(),
            q,
            replace,
            include,
            exclude,
            case: false,
            word: false,
            regex: false,
            show_replace: false,
            show_details: false,
            hits: vec![],
            more: false,
            note: None,
            failed: None,
            places: None,
            asks: None,
            works: HashMap::new(),
            unsaved: Box::new(|_, _, _| false),
            shown: SearchQuery::default(),
            searching: false,
            searched: false,
            folded: HashSet::new(),
            run: 0,
            pending: None,
            scroll: ScrollHandle::new(),
            _subs: subs,
        }
    }

    pub fn set_chat(&mut self, chat: &str, cx: &mut Context<Self>) {
        self.chat = chat.to_owned();
        self.folded.clear();
        self.asks = None;
        self.search(cx);
    }

    pub fn open_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_replace = true;
        self.count(cx);
        self.focus(window, cx);
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.q.update(cx, |i, cx| {
            i.focus(window, cx);
            i.select_all(window, cx);
        });
    }

    pub fn field(&self, cx: &App) -> FocusHandle {
        self.q.focus_handle(cx)
    }

    // Escape on a result goes back to the field.
    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.key == "escape" && !self.field(cx).is_focused(window) {
            self.q.update(cx, |i, cx| i.focus(window, cx));
            cx.stop_propagation();
        }
    }

    fn query(&self, cx: &App) -> SearchQuery {
        let q = self.q.read(cx).value();
        SearchQuery {
            // As the server does.
            q: if self.regex { &q[..] } else { q.trim() }.to_owned(),
            case: self.case,
            word: self.word,
            regex: self.regex,
            include: self.include.read(cx).value().to_string(),
            exclude: self.exclude.read(cx).value().to_string(),
        }
    }

    // Other words are typed: a line with Undo stays, one without has been read.
    fn asked(&mut self, cx: &mut Context<Self>) {
        if let Some(w) = self.works.get_mut(&self.chat) {
            w.outcome.take_if(|o| o.wrote.is_empty() && o.rest.is_none());
        }
        cx.notify();
    }

    fn later(&mut self, cx: &mut Context<Self>) {
        self.asked(cx);
        self.pending = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let _ = this.update(cx, |s, cx| s.search(cx));
        }));
    }

    pub fn search(&mut self, cx: &mut Context<Self>) {
        self.pending = None;
        self.run += 1;
        self.places = None;
        let query = self.query(cx);
        if self.chat.is_empty() || query.q.trim().len() < 2 {
            self.hits.clear();
            self.more = false;
            self.note = None;
            self.failed = None;
            self.searched = false;
            self.searching = false;
            cx.notify();
            return;
        }
        self.searching = true;
        cx.notify();
        let asked = query.clone();
        let (api, chat, run) = (self.api.clone(), self.chat.clone(), self.run);
        fetch(
            cx,
            move || api.search(&chat, &query),
            move |s, r, cx| {
                if s.run != run {
                    return;
                }
                s.searching = false;
                s.failed = None;
                match r {
                    Ok(r) => {
                        s.note = r.error;
                        s.shown = asked;
                        s.searched = true;
                        s.hits = r.hits;
                        s.more = r.more;
                        s.count(cx);
                    }
                    Err(e) => {
                        s.note = None;
                        s.failed = Some(format!("Could not search the files: {e}"));
                    }
                }
                cx.notify();
            },
        );
    }

    fn toggle(&mut self, which: u8, cx: &mut Context<Self>) {
        let flag = match which {
            0 => &mut self.case,
            1 => &mut self.word,
            _ => &mut self.regex,
        };
        *flag = !*flag;
        self.asked(cx);
        self.search(cx);
    }
}

impl Render for Search {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let icon = |name: &str, color: Hsla| kit::icon(name, tokens::ICON, color).flex_none();
        let tool = |id: &'static str, name: &'static str, on: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(tokens::H_PILL)
                .rounded(tokens::R_ROW)
                .cursor_pointer()
                .when(on, |d| d.bg(c.list_selected))
                .when(!on, |d| d.hover(|d| d.bg(c.list_hover)))
                .child(icon(name, if on { c.fg_strong } else { c.fg_muted }))
        };
        let flag =
            |id: &'static str, name: &'static str, tip: &'static str, on: bool, which: u8, cx: &mut Context<Self>| {
                tool(id, name, on)
                    .aria_label(tip)
                    .tip(tip)
                    .on_click(cx.listener(move |s, _, _, cx| s.toggle(which, cx)))
            };
        let toggles = [
            flag("case", "case-sensitive", "Match case", self.case, 0, cx),
            flag("word", "whole-word", "Whole word", self.word, 1, cx),
            flag("regex", "regex", "Pattern", self.regex, 2, cx),
        ];
        let field = |lead: Option<&'static str>, input: &Entity<InputState>| {
            kit::field(&c)
                .h(tokens::H_LIST)
                .px(tokens::SPACE_8)
                .gap(tokens::SPACE_4)
                .rounded(tokens::R_CONTROL)
                .border_color(c.border_card)
                .children(lead.map(|name| icon(name, c.fg_muted)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(input).appearance(false).text_size(tokens::TEXT_SMALL)),
                )
        };
        let ready = self.can_replace();
        let removes = self.replace.read(cx).value().is_empty();
        let swap = |id: &'static str| {
            let tip = if removes {
                "Remove from this file"
            } else {
                "Replace in this file"
            };
            if ready {
                tool(id, "replace-all", false).tip(tip)
            } else {
                let still = div().id(id).flex_none().p(tokens::SPACE_2).opacity(tokens::OFF);
                still.child(icon("replace-all", c.fg)).tip(tip)
            }
        };
        let mark = HighlightStyle {
            background_color: Some(c.selection),
            ..Default::default()
        };
        let mut groups: Vec<AnyElement> = vec![];
        let mut last: Option<&str> = None;
        // While files are written the rows are those of before.
        let hits = if self.writing() { &[][..] } else { &self.hits[..] };
        for (i, h) in hits.iter().enumerate() {
            if last != Some(h.path.as_str()) {
                last = Some(&h.path);
                let path = h.path.clone();
                let (dir, name) = h.path.rsplit_once('/').unwrap_or(("", &h.path));
                let count = hits.iter().filter(|x| x.path == h.path).count();
                let (fold, open) = (h.path.clone(), !self.folded.contains(&h.path));
                let head = div()
                    .id(("hit-file", i))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(tokens::SPACE_6)
                    .h(tokens::H_TREE)
                    .px(tokens::SPACE_8)
                    .rounded(tokens::SPACE_6)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|d| d.bg(c.list_hover))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if !s.folded.remove(&fold) {
                            s.folded.insert(fold.clone());
                        }
                        cx.notify();
                    }))
                    .child(kit::icon(
                        if open { "fold-open" } else { "fold-shut" },
                        tokens::ICON_SMALL,
                        c.fg_muted,
                    ))
                    .child(file_icon::icon(name, false, false))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg)
                            .child(name.to_owned()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_color(c.fg_muted)
                            .child(dir.to_owned()),
                    )
                    .when(self.show_replace, |d| {
                        d.child(swap("replace-file").on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.replace_in(&path, cx)
                        })))
                    })
                    .child(div().flex_none().text_color(c.fg_muted).child(count.to_string()));
                // A folded file is a row the arrows stop at, an open one has its hits.
                groups.push(if open {
                    head.into_any_element()
                } else {
                    kit::stop(head, &c, cx).into_any_element()
                });
            }
            if self.folded.contains(&h.path) {
                continue;
            }
            let (path, line) = (h.path.clone(), Some(h.line));
            let (text, found) = hit_text(&h.text, &h.ranges);
            groups.push(
                kit::stop(div().id(("hit", i)), &c, cx)
                    .flex()
                    .flex_none()
                    .gap(tokens::SPACE_8)
                    .pl(tokens::SPACE_40)
                    .pr(tokens::SPACE_8)
                    .h(tokens::H_TREE)
                    .rounded(tokens::SPACE_6)
                    .font_family(tokens::FONT_CODE)
                    .text_color(c.fg_muted)
                    .items_center()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .cursor_pointer()
                    .hover(|d| d.bg(c.list_hover))
                    .child(StyledText::new(text).with_highlights(found.into_iter().map(|r| (r, mark))))
                    // Enter and a double click keep the file open and give it the keys.
                    .on_click(cx.listener(move |_, ev: &ClickEvent, _, cx| {
                        let path = path.clone();
                        if ev.is_keyboard() || ev.click_count() > 1 {
                            cx.emit(OpenFile { path, line });
                        } else {
                            cx.emit(PreviewFile { path, line });
                        }
                    }))
                    .into_any_element(),
            );
        }
        let files = hits
            .iter()
            .map(|h| &h.path)
            .collect::<std::collections::HashSet<_>>()
            .len();
        let summary = match (hits.len(), self.more) {
            _ if self.writing() => None,
            (n, more) if n > 0 && self.places.is_some() => {
                let all = self.places.iter().flatten();
                let places = places_text(all.clone().map(|f| f.places).sum());
                let shown = if more {
                    format!(". The first {n} lines are listed.")
                } else {
                    String::new()
                };
                Some(format!("{places} in {}{shown}", files_text(all.count())))
            }
            (0, _) => (self.searched && self.note.is_none() && self.failed.is_none()).then(|| "No results".to_owned()),
            (n, more) => Some(format!(
                "{n}{} {} in {files} {}",
                if more { "+" } else { "" },
                if n == 1 { "result" } else { "results" },
                if files == 1 { "file" } else { "files" },
            )),
        };
        let me = cx.entity();
        let details = self.show_details;
        let more = vec![
            Entry::new("Replace", "arrow-swap", |window, cx| {
                window.dispatch_action(Box::new(ReplaceInFiles), cx);
            })
            .keys("secondary-shift-h"),
            Entry::new("Only in some folders", "folder", move |_, cx| {
                me.update(cx, |s, cx| {
                    s.show_details = !s.show_details;
                    cx.notify();
                });
            })
            .on(details),
        ];
        let replaces = self.show_replace.then(|| {
            let cancel = Button::new("replace-cancel", "Cancel").quiet().round();
            let cancel = cancel.on_click(cx.listener(|s, _, window, cx| {
                s.show_replace = false;
                s.focus(window, cx);
                cx.notify();
            }));
            let row = div()
                .flex()
                .items_center()
                .child(self.all_button(cx))
                .child(div().flex_1())
                .child(cancel);
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_8)
                .child(field(Some("arrow-swap"), &self.replace))
                .child(row)
        });
        let form = div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(tokens::SPACE_8)
            .px(tokens::SPACE_8)
            .pb(tokens::SPACE_4)
            // Enter in a field has searched already. Without this it would replace the selected words with nothing.
            .on_action(|_: &Enter, _, _| {})
            .child(field(Some("search"), &self.q).children(toggles))
            .children(replaces)
            .when(details, |d| {
                d.child(field(Some("folder"), &self.include))
                    .child(field(Some("circle-slash"), &self.exclude))
            });
        keys::over(div(), HITS, Some(&self.scroll))
            .on_key_down(cx.listener(Self::key))
            // ⌘F and / while the keys are in this pane.
            .on_action(cx.listener(|s, _: &FindInChat, window, cx| s.focus(window, cx)))
            .flex()
            .flex_col()
            .size_full()
            .text_size(tokens::TEXT_SMALL)
            .child(page::pane_bar(1).child(menu::more("search-more", more)))
            .child(form)
            .children(self.note.clone().map(|n| {
                div()
                    .px(tokens::SPACE_16)
                    .py(tokens::SPACE_4)
                    .text_color(c.fg_muted)
                    .child(n)
            }))
            .children(self.work_line(&c, cx))
            .children(self.failed.clone().map(|e| {
                let retry = kit::button("search-retry", "Retry", &c).on_click(cx.listener(|s, _, _, cx| s.search(cx)));
                crate::theme::failed(cx, e, Some(retry), &c)
                    .flex_none()
                    .mx(tokens::SPACE_8)
            }))
            .children(summary.map(|s| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(tokens::H_LIST)
                    .px(tokens::SPACE_16)
                    .text_size(tokens::TEXT_META)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_muted)
                    .child(s)
            }))
            .child(
                div()
                    .id("search-hits")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .px(tokens::SPACE_8)
                    .pb(tokens::SPACE_8)
                    .text_size(tokens::TEXT_META)
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.scroll)
                    .children(groups),
            )
            .children(self.question(cx))
    }
}
