// Kept copies: what was undone in the project, what a pull set aside and what was stashed by hand, newest first. A row opens
// the copy with its files and the change of the picked one, and buttons that bring it back or remove it.
// The page has the keys: ↑ and ↓ move over the copies or the files of the open one, Enter opens a copy, Page Up and Page
// Down read on, and Escape goes back to the list, then to Source control. No key brings back or removes at once.
use std::collections::HashSet;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Banner, Button, Tone};

use super::copy_words::{self as words, Does};
use super::history::{NextPage, NextRow, OpenRow, PrevPage, PrevRow, StepBack};
use super::rules::{changed_ask, name_of, step_to, undone_text};
use super::{Wrote, changed};
use crate::diff::{DiffMode, DiffPane};
use crate::net::{Api, CopyFile, CopyPage, CopyState, CopyText, KeptCopy, NetResult, UndoReply, Undone};
use crate::page_text::PageText;
use crate::sidebar::parts;
use crate::theme::dialog::{self, Dialog};
use crate::theme::kit::Tip as _;
use crate::theme::{Colors, Theme, keys, kit, menu, tokens};
use crate::time::now_ms;
use crate::workspace::files::fetch;

const CONTEXT: &str = "KeptCopies";
const NOT_ASKED: &str = "KeptCopies && !Question";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("down", NextRow, Some(NOT_ASKED)),
        KeyBinding::new("up", PrevRow, Some(NOT_ASKED)),
        KeyBinding::new("pagedown", NextPage, Some(NOT_ASKED)),
        KeyBinding::new("pageup", PrevPage, Some(NOT_ASKED)),
        KeyBinding::new("enter", OpenRow, Some("KeptCopies && !Question && !Control")),
        KeyBinding::new("escape", StepBack, Some(NOT_ASKED)),
    ]);
}

// Asks to show Source control's list again.
pub struct CloseCopies;
// The copy with this id is not there any more.
pub struct CopyGone(pub String);

#[derive(Clone, Debug, PartialEq)]
enum Run {
    // `over` are the files that changed since and are to be replaced.
    Back { paths: Vec<String>, over: Vec<String> },
    // Takes the last of these back. `force` is the yes to replacing text that changed since.
    Undo { copy: Undone, back: bool, force: bool },
    Remove,
}

// The banner over the page.
enum Said {
    // Whether the files are back, or that was undone.
    Back(Undone, bool),
    // With what Retry does, where trying again can help.
    Refused(String, Option<Run>),
}

enum Ask {
    Remove(usize),
    // These files changed after what is to be undone.
    Over(Vec<String>, Run),
}

struct Open {
    id: String,
    page: Option<CopyPage>,
    unread: Option<String>,
    picked: Option<String>,
    // The two texts of the file they are for.
    text: Option<(String, CopyText)>,
    no_diff: Option<String>,
    // The files you chose to keep as they are, until the copy is left.
    mine: HashSet<String>,
}

impl Open {
    fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            page: None,
            unread: None,
            picked: None,
            text: None,
            no_diff: None,
            mine: HashSet::new(),
        }
    }

    fn files(&self) -> &[CopyFile] {
        self.page.as_ref().map_or(&[], |p| &p.files)
    }

    fn file(&self) -> Option<&CopyFile> {
        let picked = self.picked.as_ref()?;
        self.files().iter().find(|f| f.path == *picked)
    }

    fn at(&self) -> Option<usize> {
        let picked = self.picked.as_ref()?;
        self.files().iter().position(|f| f.path == *picked)
    }

    // Both texts show, to choose one.
    fn compares(&self) -> bool {
        self.file()
            .is_some_and(|f| f.state == CopyState::Changed && !self.mine.contains(&f.path))
    }

    // The file whose change shows by itself. One that has changed since waits for Compare.
    fn first(&self) -> Option<String> {
        let of = |state| self.files().iter().find(|f| f.state == state);
        let first = of(CopyState::Ready).or_else(|| {
            let page = self.page.as_ref()?;
            let settled = words::unsettled(page, &self.mine).is_empty();
            settled.then(|| self.files().first()).flatten()
        });
        first.map(|f| f.path.clone())
    }
}

pub struct Copies {
    pub focus: FocusHandle,
    api: Api,
    chat: String,
    rows: Option<Vec<KeptCopy>>,
    unread: Option<String>,
    // The row the keys act on.
    at: usize,
    open: Option<Open>,
    // An answer to an earlier read is dropped.
    reads: u64,
    texts: u64,
    busy: bool,
    said: Option<Said>,
    ask: Option<Ask>,
    scroll: ScrollHandle,
    files_scroll: ScrollHandle,
    pane: DiffPane,
    wide: ScrollHandle,
}

impl EventEmitter<CloseCopies> for Copies {}
impl EventEmitter<CopyGone> for Copies {}
impl EventEmitter<Wrote> for Copies {}

fn is_gone(e: &str) -> bool {
    e.contains("That copy is gone")
}

impl Copies {
    pub fn new(api: Api, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            api,
            chat: String::new(),
            rows: None,
            unread: None,
            at: 0,
            open: None,
            reads: 0,
            texts: 0,
            busy: false,
            said: None,
            ask: None,
            scroll: ScrollHandle::new(),
            files_scroll: ScrollHandle::new(),
            pane: DiffPane::default(),
            wide: ScrollHandle::new(),
        }
    }

    pub fn set_chat(&mut self, chat: &str, cx: &mut Context<Self>) {
        self.chat = chat.to_owned();
        self.rows = None;
        self.unread = None;
        self.at = 0;
        self.open = None;
        self.busy = false;
        self.said = None;
        self.ask = None;
        self.reads += 1;
        cx.notify();
    }

    // Shows the list, or the copy with this id, with the keys on the page.
    pub fn show(&mut self, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.said = None;
        self.at = 0;
        self.scroll.set_offset(Point::default());
        match id {
            Some(id) => self.open_copy(id, cx),
            None => {
                self.open = None;
                self.refresh(cx);
            }
        }
    }

    fn open_copy(&mut self, id: &str, cx: &mut Context<Self>) {
        self.open = Some(Open::new(id));
        self.files_scroll.set_offset(Point::default());
        self.refresh(cx);
    }

    // Reads what shows again. It stays until the answer is here.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.chat.is_empty() {
            return;
        }
        self.reads += 1;
        let (api, chat, asked) = (self.api.clone(), self.chat.clone(), self.reads);
        cx.notify();
        let Some(open) = &self.open else {
            return fetch(
                cx,
                move || api.copies(&chat),
                move |p, r, cx| {
                    if p.reads == asked {
                        p.take_rows(r, cx);
                    }
                },
            );
        };
        let id = open.id.clone();
        fetch(
            cx,
            move || api.copy(&chat, &id),
            move |p, r, cx| {
                if p.reads == asked {
                    p.take_copy(r, cx);
                }
            },
        );
    }

    fn take_rows(&mut self, r: NetResult<Vec<KeptCopy>>, cx: &mut Context<Self>) {
        match r {
            Ok(rows) => {
                let on = self.rows.as_ref().and_then(|r| r.get(self.at)).map(|r| &r.id);
                let at = on.and_then(|id| rows.iter().position(|r| r.id == *id));
                self.at = at.unwrap_or(self.at).min(rows.len().saturating_sub(1));
                self.rows = Some(rows);
                self.unread = None;
            }
            Err(e) => self.unread = Some(e.to_string()),
        }
        cx.notify();
    }

    fn take_copy(&mut self, r: NetResult<CopyPage>, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else { return };
        match r {
            Ok(page) => {
                let compared = open.compares();
                open.page = Some(page);
                open.unread = None;
                // One that changed meanwhile is told of first.
                if open.file().is_none() || (open.compares() && !compared) {
                    open.picked = open.first();
                }
                self.load_text(cx);
            }
            Err(e) if is_gone(&e.to_string()) => {
                let id = open.id.clone();
                if self.said.is_none() {
                    self.said = Some(Said::Refused("That copy is gone.".into(), None));
                }
                self.leave_copy(cx);
                cx.emit(CopyGone(id));
            }
            Err(e) => open.unread = Some(e.to_string()),
        }
        cx.notify();
    }

    fn pick(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else { return };
        open.picked = Some(path.to_owned());
        if let Some(i) = open.at() {
            self.files_scroll.scroll_to_item(i);
        }
        self.load_text(cx);
    }

    // The change of the picked file. The one before it stays until the new one is here.
    fn load_text(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.texts += 1;
        let Some(open) = &mut self.open else { return };
        open.no_diff = None;
        let Some(path) = open.picked.clone() else {
            open.text = None;
            return;
        };
        let (api, chat, id, asked) = (self.api.clone(), self.chat.clone(), open.id.clone(), self.texts);
        let p = path.clone();
        fetch(
            cx,
            move || api.copy_text(&chat, &id, &p),
            move |page, r, cx| {
                let Some(open) = page.open.as_mut().filter(|_| page.texts == asked) else {
                    return;
                };
                match r {
                    Ok(text) => {
                        if open.text.as_ref().is_none_or(|t| t.0 != path) {
                            page.wide.set_offset(Point::default());
                        }
                        open.text = Some((path, text));
                    }
                    Err(e) => {
                        open.text = None;
                        open.no_diff = Some(e.to_string());
                    }
                }
                cx.notify();
            },
        );
    }

    fn leave_copy(&mut self, cx: &mut Context<Self>) {
        self.texts += 1;
        if let Some(open) = self.open.take()
            && let Some(at) = self.rows.iter().flatten().position(|r| r.id == open.id)
        {
            self.at = at;
        }
        self.refresh(cx);
    }

    fn run(&mut self, run: Run, cx: &mut Context<Self>) {
        let id = self.open.as_ref().map(|o| o.id.clone());
        if self.busy || (id.is_none() && !matches!(run, Run::Undo { .. })) {
            return;
        }
        self.busy = true;
        self.said = None;
        self.ask = None;
        cx.notify();
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let (asked, id, does) = (chat.clone(), id.unwrap_or_default(), run.clone());
        fetch(
            cx,
            move || match &does {
                Run::Back { paths, over } => api.copy_back(&chat, &id, paths, over),
                Run::Undo { copy, force, .. } => api.bring_back(&chat, &copy.id, *force),
                Run::Remove => api.copy_remove(&chat, &id).map(|()| UndoReply::default()),
            },
            move |p, r, cx| {
                if p.chat == asked {
                    p.busy = false;
                    p.ran(run, r, cx);
                }
            },
        );
    }

    fn ran(&mut self, run: Run, r: NetResult<UndoReply>, cx: &mut Context<Self>) {
        match r {
            Ok(said) if !said.changed.is_empty() => {
                // Nothing was written. An open copy says so itself once it is read again.
                if let Run::Undo { copy, back, .. } = run {
                    let run = Run::Undo {
                        copy: copy.clone(),
                        back,
                        force: true,
                    };
                    self.said = Some(Said::Back(copy, back));
                    self.ask = Some(Ask::Over(said.changed, run));
                }
                self.refresh(cx);
            }
            Ok(said) => {
                let back = match &run {
                    Run::Undo { back, .. } => !back,
                    Run::Back { .. } | Run::Remove => true,
                };
                self.said = said.undone.map(|copy| Said::Back(copy, back));
                if self.is_spent(&run) {
                    if let Some(open) = self.open.as_ref().filter(|_| run == Run::Remove) {
                        cx.emit(CopyGone(open.id.clone()));
                    }
                    self.leave_copy(cx);
                } else {
                    self.refresh(cx);
                }
                if run != Run::Remove {
                    cx.emit(Wrote);
                }
            }
            Err(e) => {
                let why = e.to_string();
                let line = match run {
                    Run::Remove => format!("Not removed: {why}"),
                    _ if why.starts_with("Nothing was") => why.clone(),
                    _ => format!("Nothing was brought back. {why}"),
                };
                self.said = Some(Said::Refused(line, (!is_gone(&why)).then_some(run)));
                self.refresh(cx);
            }
        }
    }

    // Nothing is left of the open copy. Git keeps a stash as one piece, so that one stays.
    fn is_spent(&self, run: &Run) -> bool {
        let Some(open) = &self.open else { return false };
        match run {
            Run::Remove => true,
            Run::Back { paths, .. } => {
                !open.id.starts_with("stash:") && open.files().iter().all(|f| paths.contains(&f.path))
            }
            Run::Undo { .. } => false,
        }
    }

    fn act(&mut self, does: Does, cx: &mut Context<Self>) {
        let Some((open, page)) = self.open.as_ref().and_then(|o| Some((o, o.page.as_ref()?))) else {
            return;
        };
        match does {
            Does::Back => {
                let paths = words::sends(page);
                self.run(Run::Back { paths, over: vec![] }, cx);
            }
            Does::Compare => {
                let first = words::unsettled(page, &open.mine).first().map(|p| (*p).to_owned());
                if let Some(path) = first {
                    self.pick(&path, cx);
                }
            }
            Does::Remove => {
                self.ask = Some(Ask::Remove(page.lost));
                cx.notify();
            }
        }
    }

    #[cfg(test)]
    pub(super) fn bring_all(&mut self, cx: &mut Context<Self>) {
        self.act(Does::Back, cx);
    }

    #[cfg(test)]
    pub(super) fn ask_remove(&mut self, cx: &mut Context<Self>) {
        self.act(Does::Remove, cx);
    }

    // Changes nothing on disk or in the copy.
    pub(super) fn keep_mine(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else { return };
        open.mine.insert(path);
        open.picked = open.first();
        self.load_text(cx);
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(open) = &self.open {
            let next = step_to(open.files().len(), open.at(), by).filter(|i| Some(*i) != open.at());
            if let Some(path) = next.map(|i| open.files()[i].path.clone()) {
                self.pick(&path, cx);
            }
            return;
        }
        let rows = self.rows.as_ref().map_or(0, Vec::len);
        if let Some(next) = step_to(rows, Some(self.at), by) {
            self.at = next;
            self.scroll.scroll_to_item(next);
            cx.notify();
        }
    }

    fn open_row(&mut self, cx: &mut Context<Self>) {
        let row = self.rows.as_ref().and_then(|r| r.get(self.at));
        if let Some(id) = row.filter(|_| self.open.is_none()).map(|r| r.id.clone()) {
            self.said = None;
            self.open_copy(&id, cx);
        }
    }

    fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        if self.open.is_some() {
            self.said = None;
            self.leave_copy(cx);
        } else {
            cx.emit(CloseCopies);
        }
    }

    fn head_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let to = if self.open.is_some() {
            "Back to the list (Escape)"
        } else {
            "Back to Source control (Escape)"
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_8)
            .px(tokens::SPACE_12)
            .h(tokens::H_HEADER)
            .border_b_1()
            .border_color(c.border)
            .child(
                parts::act("copies-back", "arrow-left", c)
                    .tip(to)
                    .on_click(cx.listener(|p, _, window, cx| p.step_back(window, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child("Kept copies"),
            )
            .child(
                parts::act("copies-close", "close", c)
                    .tip("Close")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(CloseCopies))),
            )
    }

    fn banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (tone, line, button) = match self.said.as_ref()? {
            Said::Back(copy, back) => {
                let (line, label) = undone_text(&copy.files, *back);
                let run = Run::Undo {
                    copy: copy.clone(),
                    back: *back,
                    force: false,
                };
                (Tone::Neutral, line, Some((label, run)))
            }
            Said::Refused(line, run) => (Tone::Err, line.clone(), run.clone().map(|r| ("Retry", r))),
        };
        let mut banner = Banner::new("copies-said", tone, line);
        if let Some((label, run)) = button {
            let again = Button::new("copies-said-does", label)
                .disabled(self.busy)
                .on_click(cx.listener(move |p, _, _, cx| p.run(run.clone(), cx)));
            banner = banner.button(again);
        }
        // Enter on its button is its own.
        let place = div().flex_none().key_context(keys::CONTROL);
        Some(place.px(tokens::SPACE_16).pt(tokens::SPACE_12).child(banner))
    }

    fn list_el(&self, keys: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let page = div().p(tokens::SPACE_16);
        if let Some(why) = &self.unread {
            let retry = kit::button("copies-retry", "Retry", c).on_click(cx.listener(|p, _, _, cx| p.refresh(cx)));
            let line = crate::theme::failed(cx, format!("The copies did not load: {why}"), Some(retry), c);
            return page.child(line).into_any_element();
        }
        let Some(rows) = &self.rows else {
            return page.child(kit::loading("copies-loading", 4)).into_any_element();
        };
        if rows.is_empty() {
            let empty = kit::empty_state("history", "No copies", "What you undo is kept here for 7 days.", c);
            return page.child(empty).into_any_element();
        }
        let now = now_ms();
        let row = |(i, r): (usize, &KeptCopy)| {
            let files = if r.files == 1 {
                "1 file".into()
            } else {
                format!("{} files", r.files)
            };
            kit::row(("copy", i), c)
                .when(keys && i == self.at, |d| d.bg(c.list_selected))
                .child(kit::lines(r.title.clone(), Some(words::row_line(r, now)), c))
                .child(kit::meta(files, c.fg_muted))
                .child(kit::icon("chevron-right", tokens::ICON_ROW, c.fg_muted))
                .on_click(cx.listener(move |p, _, window, cx| {
                    p.focus.focus(window, cx);
                    p.at = i;
                    p.open_row(cx);
                }))
                .into_any_element()
        };
        let rows = rows.iter().enumerate().map(row).collect();
        div()
            .id("copies-list")
            .size_full()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.scroll)
            .child(
                page.w_full()
                    .max_w(tokens::W_COLUMN)
                    .mx_auto()
                    .child(kit::list(rows, kit::ROW_PAD, c)),
            )
            .into_any_element()
    }

    fn copy_el(&self, open: &Open, keys: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let column = div().flex().flex_col().size_full();
        if let Some(why) = &open.unread {
            let retry = kit::button("copy-retry", "Retry", c).on_click(cx.listener(|p, _, _, cx| p.refresh(cx)));
            let line = crate::theme::failed(cx, format!("The copy did not load: {why}"), Some(retry), c);
            return column.child(line.w_auto().flex_none().m(tokens::SPACE_16));
        }
        let Some(page) = &open.page else {
            let loading = kit::loading("copy-loading", 3);
            return column.child(div().p(tokens::SPACE_16).child(loading));
        };
        let head = words::head(page, &open.mine, open.compares(), now_ms());
        let leads_remove = head.main.as_ref().is_some_and(|m| m.1 == Does::Remove);
        let me = cx.entity().downgrade();
        let more = (!leads_remove).then(|| {
            let remove = menu::Entry::new("Remove", "trash", move |_, cx| {
                let _ = me.update(cx, |p, cx| p.act(Does::Remove, cx));
            });
            menu::more_small("copy-more", vec![remove.danger().disabled(self.busy)])
        });
        let button = |id: &'static str, (label, does): words::Press, cx: &mut Context<Self>| {
            Button::new(id, label)
                .disabled(self.busy)
                .on_click(cx.listener(move |p, _, _, cx| p.act(does, cx)))
        };
        let main = head.main.map(|m| button("copy-main", m, cx).primary());
        let second = head.second.map(|s| button("copy-second", s, cx));
        let rows = open.files().iter().enumerate().map(|(i, f)| {
            let path = f.path.clone();
            let mine = open.mine.contains(&f.path);
            let end = words::row_end(f, mine);
            let counts = f.state != CopyState::Changed && !f.binary;
            changed::row(i, &f.path, (open.at() == Some(i)).then_some(keys), c)
                .map(|d| {
                    if counts {
                        d.children(changed::counts(f.add, f.del, c))
                    } else {
                        d.child(changed::word(end, c))
                    }
                })
                .tip(f.path.clone())
                .on_click(cx.listener(move |p, _, window, cx| {
                    p.focus.focus(window, cx);
                    p.pick(&path, cx);
                }))
        });
        let files = changed::list(&self.files_scroll, c).border_t_1().children(rows);
        column
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_col()
                    .gap(tokens::SPACE_12)
                    .px(tokens::SPACE_16)
                    .py(tokens::SPACE_16)
                    .key_context(keys::CONTROL)
                    .child(kit::heading(head.title, Some(head.under), c).children(more))
                    .when(main.is_some(), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(tokens::SPACE_8)
                                .children(main)
                                .children(second),
                        )
                    }),
            )
            .child(files)
            .children(open.file().map(|f| self.file_head(open, f, c, cx)))
            .child(div().flex_1().min_h_0().child(self.diff_el(open, c, cx)))
    }

    // The name of the picked file, with what can be done with it alone.
    fn file_head(&self, open: &Open, f: &CopyFile, c: &Colors, cx: &mut Context<Self>) -> Div {
        let mine = open.mine.contains(&f.path);
        let button = |id: &'static str, label: &'static str| Button::new(id, label).disabled(self.busy);
        let back = |b: Button, over: bool, cx: &mut Context<Self>| {
            let paths = vec![f.path.clone()];
            let over = if over { paths.clone() } else { vec![] };
            b.on_click(cx.listener(move |p, _, _, cx| {
                let (paths, over) = (paths.clone(), over.clone());
                p.run(Run::Back { paths, over }, cx);
            }))
        };
        let buttons: Vec<Button> = match f.state {
            CopyState::Ready => vec![back(button("copy-file-back", "Bring back this file"), false, cx)],
            CopyState::Changed => {
                let path = f.path.clone();
                let keep = button("copy-keep-mine", "Keep mine")
                    .on_click(cx.listener(move |p, _, _, cx| p.keep_mine(path.clone(), cx)));
                let take = back(button("copy-use", "Use the copy"), true, cx);
                (!mine).then_some(keep).into_iter().chain([take]).collect()
            }
            CopyState::There => vec![],
        };
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(tokens::SPACE_4)
            .px(tokens::SPACE_16)
            .py(tokens::SPACE_8)
            .key_context(keys::CONTROL)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(tokens::SPACE_8)
                    .min_h(tokens::H_CONTROL)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg_strong)
                            .child(kit::cut(name_of(&f.path).to_owned())),
                    )
                    .children(buttons),
            )
            .when(f.state == CopyState::Changed && !f.binary, |d| {
                d.child(div().text_color(c.fg_muted).child(words::BOTH))
            })
    }

    fn diff_el(&self, open: &Open, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let Some(path) = &open.picked else {
            return div().into_any_element();
        };
        if let Some(why) = &open.no_diff {
            return changed::no_diff(path, why, cx.listener(|p, _, _, cx| p.load_text(cx)), c, cx);
        }
        // Another file's text would stand under the wrong name and buttons.
        let Some((_, text)) = open.text.as_ref().filter(|t| t.0 == *path) else {
            return changed::loading(self.texts);
        };
        if text.binary {
            return changed::says("This file has no text to show", c);
        }
        changed::Texts {
            id: "copy",
            path,
            old: &text.old,
            new: &text.new,
            mode: DiffMode::Inline,
        }
        .diff(&self.pane, &self.wide, c, cx)
    }

    fn question(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let ask = self.ask.as_ref()?;
        let (title, text, label, run) = match ask {
            Ask::Remove(lost) => {
                let (title, text) = words::remove_ask(*lost);
                (title.to_owned(), text, "Remove", Run::Remove)
            }
            Ask::Over(files, run) => {
                let (title, text) = changed_ask(files);
                (title, text, "Replace", run.clone())
            }
        };
        let removes = run == Run::Remove;
        let dialog = dialog::dialog(
            "copies-ask",
            title,
            text,
            label,
            cx.listener(move |p, _, _, cx| p.run(run.clone(), cx)),
            cx.listener(|p, _, _, cx| {
                p.ask = None;
                cx.notify();
            }),
        );
        Some(if removes { dialog.careful().for_good() } else { dialog })
    }

    // What a chat reads of it.
    pub fn page_text(&self) -> PageText {
        let page = PageText::new("Kept copies");
        let now = now_ms();
        let Some(open) = &self.open else {
            let row = |r: &KeptCopy| format!("{}, {}, files: {}", r.title, words::row_line(r, now), r.files);
            return page.list("Copies", self.rows.iter().flatten().map(row));
        };
        let Some(copy) = &open.page else { return page };
        let said = words::head(copy, &open.mine, open.compares(), now);
        let file = |f: &CopyFile| {
            let end = words::row_end(f, open.mine.contains(&f.path));
            if end.is_empty() {
                f.path.clone()
            } else {
                format!("{}, {end}", f.path)
            }
        };
        page.on(&copy.title)
            .line(said.title)
            .line(said.under)
            .fact("Open file", open.picked.as_deref().unwrap_or_default())
            .list("Files", copy.files.iter().map(file))
    }

    pub fn bridge_state(&self) -> serde_json::Value {
        let open = self.open.as_ref();
        let page = open.and_then(|o| Some((o, o.page.as_ref()?)));
        let head = page.map(|(o, p)| words::head(p, &o.mine, o.compares(), now_ms()));
        let press = |p: &Option<words::Press>| p.as_ref().map(|p| p.0.clone());
        serde_json::json!({
            "rows": self.rows.as_ref().map(|r| r.iter().map(|r| &r.title).collect::<Vec<_>>()),
            "at": self.at,
            "open": open.map(|o| &o.id),
            "title": head.as_ref().map(|h| &h.title),
            "under": head.as_ref().map(|h| &h.under),
            "main": head.as_ref().and_then(|h| press(&h.main)),
            "second": head.as_ref().and_then(|h| press(&h.second)),
            "picked": open.and_then(|o| o.picked.as_ref()),
            "said": self.said.as_ref().map(|s| match s {
                Said::Back(copy, back) => undone_text(&copy.files, *back).0,
                Said::Refused(line, _) => line.clone(),
            }),
            "asks": self.ask.is_some(),
            "failed": self.unread.as_ref().or(open.and_then(|o| o.unread.as_ref().or(o.no_diff.as_ref()))),
        })
    }
}

impl Render for Copies {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let keys = self.focus.is_focused(window);
        let body = match &self.open {
            Some(open) => self.copy_el(open, keys, &c, cx).into_any_element(),
            None => self.list_el(keys, &c, cx),
        };
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|p, _: &NextRow, _, cx| p.step(1, cx)))
            .on_action(cx.listener(|p, _: &PrevRow, _, cx| p.step(-1, cx)))
            .on_action(cx.listener(|p, _: &NextPage, _, cx| {
                p.pane.page(true);
                cx.notify();
            }))
            .on_action(cx.listener(|p, _: &PrevPage, _, cx| {
                p.pane.page(false);
                cx.notify();
            }))
            .on_action(cx.listener(|p, _: &OpenRow, _, cx| p.open_row(cx)))
            .on_action(cx.listener(|p, _: &StepBack, window, cx| p.step_back(window, cx)))
            .flex()
            .flex_col()
            .size_full()
            .bg(c.surf_bg)
            .text_size(tokens::TEXT_BODY)
            .child(self.head_el(&c, cx))
            .children(self.banner(cx))
            .child(div().flex_1().min_h_0().child(body))
            .children(self.question(cx))
    }
}
