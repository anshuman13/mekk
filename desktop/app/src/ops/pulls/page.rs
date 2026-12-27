// The page of the open pull request: its title over the line that says what is going on, its text, the one button that
// leads on, a row for each page behind it and the files. The server writes the line and the button.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Banner, Breadcrumbs, Button, Tone};

use super::one::{Loaded, READING, View};
use super::read::{folder, name, words};
use super::{OpenChat, Pulls, github};
use crate::ops::data::{PrFile, PullAct, PullButton};
use crate::theme::menu::{self, Entry};
use crate::theme::press::{found, on};
use crate::theme::table::{self, Column, Row, Sort};
use crate::theme::{Colors, Theme, dialog, keys, kit, tokens};

actions!(pull_page, [Fix, PageUp, PageDown, GoOn, NextFile, PrevFile]);

pub const CONTEXT: &str = "PullPage";
pub const BARE: &str = "PullPage && !Input";
// With more files than this they stand by folder, closed.
const MOST_FILES: usize = 10;
// What a long text shows before "Show all", in lines of about this many letters.
const TEXT_LINES: usize = 6;
const LINE_LETTERS: usize = 95;
// What stays on screen of the page before.
const KEPT: Pixels = px(48.);

const COLUMNS: &[Column] = &[
    Column::first("File", ""),
    Column::new("Folder", "", px(200.)),
    Column::new("Lines", "", px(120.)),
];

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("f", Fix, Some(BARE)),
        KeyBinding::new("n", NextFile, Some(BARE)),
        KeyBinding::new("p", PrevFile, Some(BARE)),
        KeyBinding::new("pageup", PageUp, Some(BARE)),
        KeyBinding::new("pagedown", PageDown, Some(BARE)),
        KeyBinding::new("enter", GoOn, Some("PullPage && !Input && !Control")),
        KeyBinding::new("space", PageDown, Some("PullPage && !Input && !Control")),
        KeyBinding::new("shift-space", PageUp, Some("PullPage && !Input && !Control")),
    ]);
}

// The large title over one line.
pub fn title_el(title: impl Into<SharedString>, under: impl Into<SharedString>, c: &Colors) -> Div {
    let under: SharedString = under.into();
    let line = (!under.is_empty()).then(|| div().text_color(c.fg_muted).child(under));
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_4)
        .child(kit::item_title(title, c))
        .children(line)
}

pub fn count_of(f: &PrFile) -> String {
    match (f.additions, f.deletions) {
        (a, 0) => format!("+{a}"),
        (0, d) => format!("−{d}"),
        (a, d) => format!("+{a} −{d}"),
    }
}

// The files by folder, each in its first place.
pub fn by_folder(files: &[PrFile]) -> Vec<(&str, Vec<&PrFile>)> {
    let mut out: Vec<(&str, Vec<&PrFile>)> = vec![];
    for f in files {
        let of = folder(&f.path);
        match out.iter_mut().find(|(name, _)| *name == of) {
            Some((_, list)) => list.push(f),
            None => out.push((of, vec![f])),
        }
    }
    out
}

fn is_long(text: &str) -> bool {
    let lines = text.trim().lines();
    lines
        .map(|l| l.chars().count().div_ceil(LINE_LETTERS).max(1))
        .sum::<usize>()
        > TEXT_LINES
}

impl Pulls {
    pub(super) fn button_el(&self, b: &PullButton, main: bool, off: bool, cx: &Context<Self>) -> AnyElement {
        let act = b.act;
        let id = if main { "pull-main" } else { "pull-also" };
        let button = Button::new(id, b.label.clone())
            .disabled(off)
            .on_click(cx.listener(move |p, _, window, cx| p.act(act, window, cx)));
        found(id, if main { button.primary() } else { button })
    }

    fn menu(&self, d: &Loaded, cx: &Context<Self>) -> Vec<Entry> {
        let entry = |label: &'static str, icon: &'static str, act: fn(&mut Self, &mut Context<Self>)| {
            let go = on(cx, move |p, _, cx| act(p, cx));
            Entry::new(label, icon, move |window, cx| go(window, cx))
        };
        let r = &self.one.review;
        let open = self.one.is_open();
        let url = d.detail.url.clone();
        let github = Entry::new("Open on GitHub", "link-external", move |_, cx| cx.open_url(&url));
        if !open {
            return vec![github];
        }
        let sent = r.sent.as_ref().is_some_and(|s| s.sha == r.sha);
        let unread = !r.mine && !sent && r.approve.is_some();
        let approve = unread.then(|| {
            entry("Approve without reading", "check", |p, cx| {
                p.one.asks = Some(p.sha());
                cx.notify();
            })
            .disabled(r.newer.is_some() || self.one.sending)
        });
        // The main button merges your own when nothing stands in the way.
        let stops = r.merge.as_ref().is_some_and(|m| m.stops);
        let label = if stops { "Merge anyway" } else { "Merge" };
        let merge = (!r.mine || stops)
            .then(|| entry(label, "source-control", Self::ask_merge).disabled(r.newer.is_some() || self.one.sending));
        let branch = entry("Open the branch in a new chat", "git-branch", Self::open_branch);
        [entry("Ask the agent to review", "sparkle", Self::ask_agent)]
            .into_iter()
            .chain([branch.disabled(self.one.opening.is_some())])
            .chain(approve)
            .chain(merge)
            .chain([github])
            .chain(self.way_entries(cx))
            .collect()
    }

    fn bar(&self, c: &Colors, cx: &Context<Self>) -> Div {
        const NAME: &str = "Pull request";
        let path = Breadcrumbs::new("pull-path");
        let here = match &self.one.view {
            View::File(path) => name(path).to_owned(),
            View::Review => "Your review".into(),
            View::Checks => "Checks".into(),
            View::Comments => "Comments".into(),
            View::Commits => "Commits".into(),
            View::Found => "What the agent found".into(),
            View::Top | View::Merged(_) => String::new(),
        };
        let path = if here.is_empty() {
            path.here(NAME)
        } else {
            path.step(NAME, on(cx, |p, window, cx| p.go(View::Top, window, cx)))
                .here(here)
        };
        let more = self.one.loaded().filter(|_| !matches!(self.one.view, View::Merged(_)));
        let more = more.map(|d| menu::more("pull-more", self.menu(d, cx)));
        kit::page_bar(c).child(path).children(more)
    }

    // Why the last press did nothing, and the chat that is made.
    fn banners(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let refused = self.one.refused.clone().map(|e| {
            let banner = Banner::new("pull-refused", Tone::Err, e.clone());
            // GitHub's page has the people who can review it.
            let url = self.one.loaded().map(|d| d.detail.url.clone());
            let banner = match url.filter(|_| github::lacks_review(&e)) {
                Some(url) => banner.button(
                    Button::new("pull-ask-somebody", "Ask somebody").on_click(move |_, _, cx| cx.open_url(&url)),
                ),
                None => banner,
            };
            banner.on_close(cx.listener(|p, _, _, cx| {
                p.one.refused = None;
                cx.notify();
            }))
        });
        let opening = self.one.opening.is_some();
        let opening = opening.then(|| Banner::new("pull-opening", Tone::Neutral, "Making a folder for the branch"));
        (refused.into_iter().chain(opening))
            .map(IntoElement::into_any_element)
            .collect()
    }

    pub(super) fn newer_el(&self, with_button: bool, cx: &Context<Self>) -> Option<AnyElement> {
        let newer = self.one.review.newer.as_ref()?;
        let banner = Banner::new("pull-newer", Tone::Neutral, newer.text.clone());
        let read =
            Button::new("pull-read-new", "Read the new changes").on_click(cx.listener(|p, _, _, cx| p.read_new(cx)));
        Some(if with_button { banner.button(read) } else { banner }.into_any_element())
    }

    fn text_el(&self, number: u64, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let text = d.detail.body.trim();
        if text.is_empty() {
            return None;
        }
        let cut = is_long(text) && !self.one.all_text;
        let shown = div()
            .text_color(c.fg)
            .when(cut, |d| {
                d.max_h(tokens::LINE_BODY * TEXT_LINES as f32).overflow_hidden()
            })
            .child(words(format!("pull-body-{number}"), text));
        let all = cut.then(|| {
            let all = Button::new("pull-body-all", "Show all")
                .quiet()
                .on_click(cx.listener(|p, _, _, cx| {
                    p.one.all_text = true;
                    cx.notify();
                }));
            div().flex().ml(-tokens::SPACE_12).child(all)
        });
        Some(div().flex().flex_col().gap(tokens::SPACE_4).child(shown).children(all))
    }

    // A row for each page behind this one.
    fn rows_el(&self, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Div {
        let row = |id: &'static str, title: &'static str, end: String| {
            kit::stop(kit::row(id, c), c, cx)
                .debug_selector(move || id.into())
                .child(kit::lines(title, None, c))
                .child(kit::end(end, c.fg_muted))
                .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted))
        };
        let to =
            |view: View| cx.listener(move |p: &mut Self, _: &ClickEvent, window, cx| p.go(view.clone(), window, cx));
        let r = &self.one.review.rows;
        let agent = r.agent.clone().map(|a| {
            let chat = matches!(a.text.as_str(), READING | "No answer").then_some(a.chat);
            row("pull-found", "What the agent found", a.text).on_click(cx.listener(
                move |p, _, window, cx| match &chat {
                    Some(chat) => cx.emit(OpenChat(chat.clone())),
                    None => p.go(View::Found, window, cx),
                },
            ))
        });
        let checks =
            (!d.checks.is_empty()).then(|| row("pull-checks", "Checks", r.checks.clone()).on_click(to(View::Checks)));
        let comments = row("pull-comments", "Comments", r.comments.clone()).on_click(to(View::Comments));
        let commits = row("pull-commits", "Commits", d.detail.commits.len().to_string()).on_click(to(View::Commits));
        let rows = agent.into_iter().chain(checks).chain([comments, commits]);
        kit::list(rows.map(IntoElement::into_any_element).collect(), kit::ROW_PAD, c)
    }

    // Marks a file by hand. One that is too long to show whole is never read.
    fn file_menu(&self, f: &PrFile, cx: &Context<Self>) -> Option<Vec<Entry>> {
        if f.shown.is_some() {
            return None;
        }
        let read = self.one.is_read(&f.path);
        let (label, icon, mark) = if read {
            ("Mark as not read", "circle-large", "unread")
        } else {
            ("Mark as read", "check", "read")
        };
        let f = f.clone();
        let go = on(cx, move |p, _, cx| p.mark(&f, mark, cx));
        Some(vec![Entry::new(label, icon, move |window, cx| go(window, cx))])
    }

    fn files_el(&self, d: &Rc<Loaded>, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let files = &d.detail.files;
        if files.is_empty() {
            return None;
        }
        if files.len() > MOST_FILES {
            let head = kit::section(format!("{} files", files.len()), c);
            return Some(kit::group(head, self.folders_el(files, c, cx)));
        }
        let menus: Vec<_> = files
            .iter()
            .map(|f| Some((f.path.clone(), self.file_menu(f, cx)?)))
            .collect();
        let (me, held, c) = (cx.entity().downgrade(), d.clone(), *c);
        let read: Vec<bool> = files.iter().map(|f| self.one.is_read(&f.path)).collect();
        let table = table::table(
            "pull-files",
            COLUMNS,
            Sort::up(""),
            |_, _, _| {},
            files.len(),
            move |i, _, cx| {
                let f = &held.detail.files[i];
                let (me, path) = (me.clone(), f.path.clone());
                let (strong, fg) = if read[i] {
                    (c.fg_muted, c.fg_muted)
                } else {
                    (c.fg_strong, c.fg)
                };
                let shown = name(&f.path).to_owned();
                let said = if read[i] {
                    format!("{shown}, read")
                } else {
                    shown.clone()
                };
                let frame = kit::stop(kit::row(SharedString::from(format!("pull-file-{i}")), &c), &c, cx)
                    .debug_selector(move || format!("pull-file-{i}"))
                    .aria_label(said)
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |p, cx| p.go(View::File(path.clone()), window, cx));
                    });
                let cell = |text: String, color: Hsla| div().text_color(color).child(kit::cut(text)).into_any_element();
                Row {
                    frame,
                    cells: vec![
                        cell(shown, strong),
                        cell(folder(&f.path).to_owned(), fg),
                        table::number(count_of(f), fg, None, &c),
                    ],
                }
            },
        )
        .label("Files")
        .menu(move |i| menus.get(i).cloned().flatten());
        Some(kit::group(kit::section("Files", &c), table))
    }

    fn folders_el(&self, files: &[PrFile], c: &Colors, cx: &Context<Self>) -> Div {
        let mut rows = vec![];
        for (of, list) in by_folder(files) {
            let open = self.one.folders.contains(of);
            let read = list.iter().all(|f| self.one.is_read(&f.path));
            let count = if list.len() == 1 {
                "1 file".into()
            } else {
                format!("{} files", list.len())
            };
            let end = if read { format!("{count}, read") } else { count };
            let (title, key) = (if of.is_empty() { "No folder" } else { of }, of.to_owned());
            let color = if read { c.fg_muted } else { c.fg_strong };
            let chevron = if open { "chevron-down" } else { "chevron-right" };
            let selector = format!("pull-folder-{of}");
            let row = kit::stop(kit::row(SharedString::from(selector.clone()), c), c, cx)
                .debug_selector(move || selector)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(color)
                        .child(kit::cut(title.to_owned())),
                )
                .child(kit::end(end, c.fg_muted))
                .child(kit::icon(chevron, tokens::ICON, c.fg_muted))
                .on_click(cx.listener(move |p, _, _, cx| {
                    if !p.one.folders.remove(&key) {
                        p.one.folders.insert(key.clone());
                    }
                    cx.notify();
                }));
            rows.push(row.into_any_element());
            if open {
                rows.extend(list.iter().map(|f| self.folder_file(f, c, cx)));
            }
        }
        kit::list(rows, kit::ROW_PAD, c)
    }

    fn folder_file(&self, f: &PrFile, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let color = if self.one.is_read(&f.path) {
            c.fg_muted
        } else {
            c.fg_strong
        };
        let path = f.path.clone();
        let row = kit::stop(kit::row(SharedString::from(format!("in-{path}")), c), c, cx)
            .pl(tokens::SPACE_32)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(color)
                    .child(kit::cut(name(&path).to_owned())),
            )
            .child(kit::end(count_of(f), c.fg_muted))
            .on_click(cx.listener(move |p, _, window, cx| p.go(View::File(path.clone()), window, cx)));
        match self.file_menu(f, cx) {
            Some(entries) => menu::on_right_click(&f.path, row, Rc::new(entries)),
            None => row.into_any_element(),
        }
    }

    fn top_el(&self, number: u64, d: &Rc<Loaded>, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let r = &self.one.review;
        // The answer to a merge is not here yet, or there is something you have not seen.
        let off = |b: &PullButton| b.act == PullAct::Merge && (self.one.sending || r.newer.is_some());
        let main = r.button.as_ref().map(|b| self.button_el(b, true, off(b), cx));
        let also = r.also.as_ref().map(|b| self.button_el(b, false, false, cx));
        let done = main.is_none() && also.is_none();
        let buttons = (!done).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(tokens::SPACE_8)
                .children(main)
                .children(also)
        });
        let mut parts = vec![title_el(d.detail.title.clone(), r.line.clone(), c).into_any_element()];
        parts.extend(self.newer_el(false, cx));
        // Once you are done with it the text says nothing new.
        if !done && r.newer.is_none() {
            parts.extend(self.text_el(number, d, c, cx).map(IntoElement::into_any_element));
        }
        parts.extend(buttons.map(IntoElement::into_any_element));
        parts.push(self.rows_el(d, c, cx).into_any_element());
        parts.extend(self.files_el(d, c, cx).map(IntoElement::into_any_element));
        parts
    }

    fn none_yet(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let Some(Err(e)) = &self.one.got else {
            return div().child(kit::loading("pull-loading", 4));
        };
        let retry = kit::button("pull-retry", "Retry", c)
            .debug_selector(|| "pull-retry".into())
            .on_click(cx.listener(|p, _, _, cx| p.read_one(cx)));
        crate::theme::failed(cx, format!("The pull request did not load: {e}"), Some(retry), c)
    }

    // Enter presses the main button of the page, and never one that sends something.
    fn go_on(&mut self, _: &GoOn, window: &mut Window, cx: &mut Context<Self>) {
        if !self.page_focus.is_focused(window) {
            return cx.propagate();
        }
        match &self.one.view {
            View::Top => {
                if let Some(act) = self.one.review.button.as_ref().map(|b| b.act) {
                    self.act(act, window, cx);
                }
            }
            View::File(_) if self.one.review.newer.is_some() => self.read_new(cx),
            View::File(_) => self.next_file(window, cx),
            View::Checks => self.fix_failed(cx),
            _ => {}
        }
    }

    fn scroll_page(&self, pages: f32, cx: &mut Context<Self>) {
        if matches!(self.one.view, View::File(_)) {
            return self.page_file(pages, cx);
        }
        let scroll = self.page_scroll.show(&self.scroll_name(), true);
        let (at, step) = (scroll.offset(), scroll.bounds().size.height - KEPT);
        let y = (at.y - step * pages).clamp(-scroll.max_offset().y, px(0.));
        scroll.set_offset(point(at.x, y));
        cx.notify();
    }

    fn question(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if self.one.merging.is_some() {
            return self.merge_el(cx).map(IntoElement::into_any_element);
        }
        let ask = self.one.review.approve.as_ref().filter(|_| self.one.asks.is_some())?;
        let yes = cx.listener(|p, _, window, cx| p.approve_unread(window, cx));
        let no = cx.listener(|p, _, _, cx| {
            p.one.asks = None;
            cx.notify();
        });
        let ask = dialog::dialog("pull-ask", ask.title.clone(), ask.text.clone(), "Approve", yes, no);
        // Cancel is the filled button.
        Some(ask.for_good().into_any_element())
    }

    pub(super) fn page_el(&mut self, number: u64, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        let bar = self.bar(&c, cx);
        let banners = self.banners(cx);
        let question = self.question(cx);
        let root = div().id("pull-page");
        let root = if matches!(self.one.view, View::File(_)) && self.one.reader.is_some() {
            let newer = self.newer_el(true, cx);
            let top = (newer.is_some() || !banners.is_empty()).then(|| {
                let top = kit::column().flex_none().pt(tokens::SPACE_12).pb(tokens::SPACE_12);
                top.gap(tokens::SPACE_8).children(banners).children(newer)
            });
            let body = div().flex_1().min_h_0().child(self.file_el(cx));
            keys::over(root, CONTEXT, None)
                .track_focus(&self.page_focus)
                .child(bar)
                .children(top)
                .child(body)
        } else {
            let parts = match self.one.loaded().cloned() {
                None => vec![self.none_yet(&c, cx).into_any_element()],
                Some(d) => match self.one.view.clone() {
                    View::Review => self.review_el(&c, cx),
                    View::Checks => self.checks_el(&d, &c, cx),
                    View::Comments => self.comments_el(&d, &c, cx),
                    View::Commits => self.commits_el(&d, &c, cx),
                    View::Found => self.found_el(&d, &c, cx),
                    View::Merged(step) => self.merged_el(&step, &c, cx),
                    View::Top | View::File(_) => self.top_el(number, &d, &c, cx),
                },
            };
            let body = kit::column().pt(tokens::SPACE_24).children(banners).children(parts);
            let scroll = self.page_scroll.show(&self.scroll_name(), self.one.got.is_some());
            let page = kit::page("pull-scroll", body).track_scroll(scroll);
            keys::over_own(root, CONTEXT, scroll, &self.page_focus)
                .child(bar)
                .child(div().flex_1().min_h_0().child(page))
        };
        root.on_action(cx.listener(Self::back))
            .on_action(cx.listener(|p, _: &gpui_kit::component::input::Escape, window, cx| {
                if p.one.field.is_some() {
                    p.close_field(window, cx);
                } else {
                    // The keys go from the text to the page.
                    p.page_focus.focus(window, cx);
                }
            }))
            .on_action(cx.listener(Self::go_on))
            .on_action(cx.listener(|p, _: &Fix, _, cx| p.fix_failed(cx)))
            .on_action(cx.listener(|p, _: &NextFile, window, cx| p.step_file(1, window, cx)))
            .on_action(cx.listener(|p, _: &PrevFile, window, cx| p.step_file(-1, window, cx)))
            .on_action(cx.listener(|p, _: &PageUp, _, cx| p.scroll_page(-1., cx)))
            .on_action(cx.listener(|p, _: &PageDown, _, cx| p.scroll_page(1., cx)))
            .flex()
            .flex_col()
            .size_full()
            .children(question)
    }
}
