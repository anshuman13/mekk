// The Diff of the pull request: all its files under each other, with the comments under their lines. A file is reviewed
// once its last line was on screen, or by its tick.
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::ElementExt;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Avatar, Banner, Button, Checkbox, IconButton, Tone};

use super::one::{Loaded, Of, View};
use super::page::raised;
use super::{AddToChat, Pulls};
use crate::diff::{
    CardItem, FileDiff, InlineRow, Mark, Patch, Shape, Sifting, Sifts, card_head, framed, gap_el, split_diff,
};
use crate::format::grouped;
use crate::ops::data::{PrFile, PullComment, PullSide, PullThread};
use crate::theme::menu::{self, Entry};
use crate::theme::press::found;
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{day_word, now_ms, parse};
use crate::workspace::editor::{code_lang, grammar};

// A line of the change, as the server and GitHub name it.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub path: String,
    pub line: usize,
    pub side: PullSide,
    pub quote: String,
}

// What the open field writes.
#[derive(Clone, Debug, PartialEq)]
pub enum On {
    Line(Place),
    // The thread it answers, by its id. An answer goes to GitHub at once.
    Reply(String),
    // The comment that waits and is changed, by its id.
    Change(String),
}

impl On {
    fn key(&self) -> String {
        match self {
            Self::Line(p) => format!("{:?} {} {}", p.side, p.line, p.path),
            Self::Reply(id) | Self::Change(id) => id.clone(),
        }
    }
}

pub struct Writing {
    pub on: On,
    field: Entity<TextareaState>,
    failed: Option<String>,
    _sub: Subscription,
}

// What stands under a line: a thread and a comment that waits, by their ids, and the field while you write there.
#[derive(Clone, Debug, PartialEq)]
pub enum Under {
    Thread(String),
    Mine(String),
    Field,
}

pub fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn has(r: &InlineRow, side: PullSide, line: usize) -> bool {
    match side {
        PullSide::Left => r.old == Some(line),
        PullSide::Right => r.new == Some(line),
    }
}

// How much of a file that is too long shows. The phone writes the same (`cutText`).
pub fn cut_text(f: &PrFile) -> Option<String> {
    let count = |n| grouped(n).replace('\u{a0}', ",");
    let (all, shown) = (count(f.lines.unwrap_or_default()), f.shown?);
    Some(if shown == 0 {
        format!("None of its {all} lines are shown")
    } else {
        format!("The first {} of {all} lines are shown", count(shown))
    })
}

fn place_of(path: &str, r: &InlineRow) -> Place {
    let (line, side) = match r.mark {
        Mark::Del => (r.old, PullSide::Left),
        _ => (r.new, PullSide::Right),
    };
    Place {
        path: path.to_owned(),
        line: line.unwrap_or_default(),
        side,
        quote: r.text.clone(),
    }
}

// What the box of the chat gets for a line. The phone writes the same (`linePrompt`).
pub fn line_prompt(number: u64, at: &Place) -> String {
    let side = if at.side == PullSide::Left {
        " (removed line)"
    } else {
        ""
    };
    format!("#{number} {}:{}{side}\n> {}\n\n", at.path, at.line, at.quote)
}

// "yesterday", or nothing when GitHub does not say it.
pub fn when(at: &str) -> String {
    parse(at).map(|t| day_word(t, now_ms())).unwrap_or_default()
}

pub fn words(id: impl Into<SharedString>, text: &str) -> TextView {
    TextView::markdown(ElementId::Name(id.into()), text.to_owned()).selectable(true)
}

// Who said it and when, over what they said.
pub fn head_el(who: &str, when: String, badge: Option<String>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .text_size(tokens::TEXT_SMALL)
        .child(Avatar::new(who.to_owned()).small())
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(who.to_owned()),
        )
        .child(div().text_color(c.fg_muted).child(when))
        .children(badge.map(|b| kit::pill(b, c.fg_muted)))
}

impl Pulls {
    // Tells the server that a file was read, opened or is not read any more.
    pub(super) fn mark(&mut self, f: &PrFile, mark: &'static str, cx: &mut Context<Self>) {
        let body = json!({ "path": f.path, "hash": f.hash, "as": mark, "sha": self.sha() });
        // A mark that was not kept leaves the file open, which is what you see.
        self.one.marking = true;
        let done = |p: &mut Self, _: Result<(), String>, cx: &mut Context<Self>| {
            p.one.marking = false;
            p.look_end(cx);
        };
        self.write("mark", body, done, cx);
    }

    fn files(&self, d: &Loaded) -> Option<Vec<FileDiff>> {
        let one = |path: &str, patch: Option<&String>, add, del| {
            FileDiff::of_patch(path, patch.map_or("", String::as_str), add, del)
        };
        match &self.one.of {
            Of::All => {
                let files = d.detail.files.iter().map(|f| {
                    let mut diff = one(
                        &f.path,
                        d.patches.get(&f.path),
                        f.additions as usize,
                        f.deletions as usize,
                    );
                    diff.cut = cut_text(f);
                    diff
                });
                Some(files.collect())
            }
            Of::Commit(_, patches) => {
                let count = |patch: &str, sign: char| patch.lines().filter(|l| l.starts_with(sign)).count();
                let mut files: Vec<_> = patches.as_ref()?.iter().collect();
                files.sort();
                let files = files.into_iter();
                Some(
                    files
                        .map(|(path, patch)| one(path, Some(patch), count(patch, '+'), count(patch, '-')))
                        .collect(),
                )
            }
        }
    }

    // The rows of the Diff again, after another commit came or the threads, your comments or the field changed.
    pub(super) fn lay_out(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.one.loaded().cloned().filter(|_| self.one.view == View::Diff) else {
            return;
        };
        let of = match &self.one.of {
            Of::All => String::new(),
            Of::Commit(sha, _) => sha.clone(),
        };
        let carded = Some((d.detail.sha.clone(), of));
        if self.one.carded != carded {
            let Some(files) = self.files(&d) else {
                self.one.carded = None;
                return self.one.cards.set(vec![]);
            };
            self.one.cards.set(files);
            self.one.carded = carded;
        }
        let one = &mut self.one;
        // The lines of one commit are not those of the whole change.
        let all = matches!(one.of, Of::All);
        let (review, on) = (&one.review, one.field.as_ref().map(|w| &w.on));
        let under = |file: &FileDiff, r: &InlineRow| {
            let mut out = vec![];
            if !all {
                return out;
            }
            let threads = d.detail.threads.iter().filter(|t| !t.solved && t.line > 0);
            let here = threads.filter(|t| t.path == file.path && has(r, t.side, t.line));
            out.extend(here.map(|t| Under::Thread(t.id.clone())));
            let mine = review.comments.iter().filter(|k| k.reply.is_none() && !k.gone);
            let mine = mine.filter(|k| k.path == file.path && has(r, k.side, k.line));
            out.extend(mine.map(|k| Under::Mine(k.id.clone())));
            if let Some(On::Line(p)) = on
                && p.path == file.path
                && has(r, p.side, p.line)
            {
                out.push(Under::Field);
            }
            out
        };
        if let Some((path, _)) = &one.shows {
            one.cards.sift.reveal(path);
        }
        one.cards.lay_out(under, |_| vec![]);
        if let Some((path, line)) = one.shows.take()
            && let Some(f) = one.cards.files.iter().position(|f| f.path == path)
        {
            match line {
                Some((side, line)) => one.cards.show_line(f, |r| has(r, side, line)),
                None => one.cards.show_file(f),
            }
        }
        cx.notify();
    }

    pub(super) fn show_file(
        &mut self,
        path: &str,
        line: Option<(PullSide, usize)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.one.shows = Some((path.to_owned(), line));
        self.one.of = Of::All;
        self.go(View::Diff, window, cx);
        self.lay_out(cx);
    }

    // Once the frame is laid out: the files whose end is on screen, or was scrolled past.
    fn look_end(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self
            .one
            .loaded()
            .cloned()
            .filter(|_| matches!(self.one.of, Of::All) && !self.one.marking)
        else {
            return;
        };
        let ended = self.one.cards.ended();
        let paths = ended.into_iter().map(|f| self.one.cards.files[f].path.clone());
        for path in paths.collect::<Vec<_>>() {
            let Some((_, f)) = d.file(&path).filter(|_| !self.one.marked.contains(&path)) else {
                continue;
            };
            self.one.marked.insert(path.clone());
            // One that is too long to show whole is never read.
            let whole = f.shown.is_none() && d.patches.contains_key(&path);
            if !self.one.is_read(&path) {
                return self.mark(f, if whole { "read" } else { "opened" }, cx);
            }
        }
    }

    // Shows other files, or folds some. One that does not show its lines is not read by that.
    pub(super) fn sift(&mut self, sifts: Sifts, cx: &mut Context<Self>) {
        self.one.cards.sift(sifts);
        // What you typed there waits until the line is pressed again.
        let sift = &self.one.cards.sift;
        let gone = self.one.field.as_ref().is_some_and(|w| match &w.on {
            On::Line(p) => !sift.shows(&p.path) || sift.folds(&p.path),
            _ => false,
        });
        if gone {
            self.keep_field(cx);
        }
        self.lay_out(cx);
        cx.notify();
    }

    fn sifting(&self, cx: &Context<Self>) -> Sifting {
        let me = cx.weak_entity();
        Rc::new(move |sifts, cx| {
            let _ = me.update(cx, |p, cx| p.sift(sifts, cx));
        })
    }

    // The file after or before the one at the top.
    pub(super) fn step_file(&mut self, by: isize, cx: &mut Context<Self>) {
        let cards = &self.one.cards;
        if self.one.view == View::Diff
            && let Some(to) = cards.beside(cards.at(), by)
        {
            cards.show_file(to);
            cx.notify();
        }
    }

    // Shows the lines a patch leaves out. They are read once for each file.
    fn open_gap(&mut self, f: usize, gap: &crate::diff::Gap, cx: &mut Context<Self>) {
        self.one.cards.open_gap(f, gap);
        if self.one.cards.is_whole(f) {
            return self.lay_out(cx);
        }
        let Some((at, era)) = self.about() else { return };
        let sha = match &self.one.of {
            Of::All => self.sha(),
            Of::Commit(sha, _) => sha.clone(),
        };
        let (api, path) = (self.api.clone(), self.one.cards.files[f].path.clone());
        cx.spawn(async move |this, cx| {
            let asked = path.clone();
            let got = cx.background_spawn(async move { api.gh_file(&at, &asked, &sha) }).await;
            let _ = this.update(cx, |p, cx| {
                if p.one.era != era {
                    return;
                }
                match got {
                    Ok(text) => {
                        if let Some(file) = p.one.cards.files.iter_mut().find(|f| f.path == path) {
                            file.fill(&text);
                        }
                        p.lay_out(cx);
                    }
                    Err(e) => p.one.refused = Some(format!("The lines could not be loaded: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // The field for a comment, with what was typed there before.
    pub(super) fn open_field(&mut self, on: On, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_field(cx);
        let kept = self.one.kept.get(&on.key()).cloned();
        let text = kept.unwrap_or_else(|| text.to_owned());
        let hint = match on {
            On::Reply(_) => "Leave a reply...",
            _ => "Write a comment...",
        };
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 12)
                .placeholder(hint)
                .default_value(text)
        });
        let sub = cx.subscribe(&field, |p: &mut Self, _, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { secondary: true, .. } => p.add_comment(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        field.update(cx, |f, cx| f.focus(window, cx));
        self.one.field = Some(Writing {
            on,
            field,
            failed: None,
            _sub: sub,
        });
        self.lay_out(cx);
        cx.notify();
    }

    fn keep_field(&mut self, cx: &App) {
        if let Some(w) = self.one.field.take() {
            self.one.kept.insert(w.on.key(), w.field.read(cx).value().to_string());
        }
    }

    pub(super) fn close_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_field(cx);
        self.lay_out(cx);
        self.page_focus.focus(window, cx);
        cx.notify();
    }

    // A comment on a line waits on the server until the review goes out. A reply goes out now.
    pub(super) fn add_comment(&mut self, cx: &mut Context<Self>) {
        let sha = self.sha();
        let Some(w) = self
            .one
            .field
            .as_mut()
            .filter(|_| !self.one.saving && !self.one.sending)
        else {
            return;
        };
        let text = w.field.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        w.failed = None;
        let key = w.on.key();
        let done = move |p: &mut Self, got: Result<(), String>, cx: &mut Context<Self>| {
            p.one.saving = false;
            match got {
                Ok(()) => {
                    p.one.kept.remove(&key);
                    if p.one.field.as_ref().is_some_and(|w| w.on.key() == key) {
                        p.one.field = None;
                    }
                    p.lay_out(cx);
                }
                Err(e) => match &mut p.one.field {
                    Some(w) => w.failed = Some(e),
                    None => p.one.refused = Some(e),
                },
            }
        };
        let body = match &w.on {
            On::Reply(thread) => {
                let body = json!({ "thread": thread, "text": text });
                return self.act("reply", body, done, cx);
            }
            On::Line(p) => json!({
                "id": uuid::Uuid::new_v4().to_string(), "path": p.path, "line": p.line, "side": p.side,
                "quote": p.quote, "text": text, "sha": sha,
            }),
            On::Change(id) => json!({ "id": id, "text": text, "sha": sha }),
        };
        self.one.saving = true;
        self.write("comment", body, done, cx);
        cx.notify();
    }

    pub(super) fn uncomment(&mut self, id: &str, cx: &mut Context<Self>) {
        self.one.kept.remove(id);
        self.write("uncomment", json!({ "id": id }), Self::say_refused, cx);
    }

    // What you typed at a line goes to the box of the open chat with the line, not sent.
    fn ask_at(&mut self, cx: &mut Context<Self>) {
        let (Some(at), Some(w)) = (&self.open, &self.one.field) else {
            return;
        };
        if let On::Line(place) = &w.on {
            let text = w.field.read(cx).value().trim().to_owned();
            cx.emit(AddToChat(format!("{}{text}", line_prompt(at.number, place))));
        }
    }

    fn field_el(&self, w: &Writing, c: &Colors, cx: &Context<Self>) -> Div {
        let (add, at_line) = match w.on {
            On::Line(_) => ("Add comment", true),
            On::Reply(_) => ("Reply", false),
            On::Change(_) => ("Save", false),
        };
        let empty = w.field.read(cx).value().trim().is_empty();
        let busy = self.one.saving || self.one.sending;
        let save = Button::new("pull-add", add)
            .primary()
            .round()
            .tip(format!("{add} (⌘Enter)"))
            .disabled(empty)
            .loading(busy)
            .on_click(cx.listener(|p, _, _, cx| p.add_comment(cx)));
        let cancel = Button::new("pull-cancel", "Cancel")
            .quiet()
            .tip("Cancel (Escape)")
            .on_click(cx.listener(|p, _, window, cx| p.close_field(window, cx)));
        let ask = at_line.then(|| {
            Button::new("pull-ask-line", "Ask the agent")
                .quiet()
                .on_click(cx.listener(|p, _, _, cx| p.ask_at(cx)))
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(area(&w.field))
            .children(w.failed.clone().map(|e| kit::error_line(e, c)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_4)
                    .children(ask)
                    .child(div().flex_1())
                    .child(cancel)
                    .child(found("pull-add", save)),
            )
    }

    // The field, while it is open for this.
    pub(super) fn field_on(&self, is: impl Fn(&On) -> bool, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let w = self.one.field.as_ref().filter(|w| is(&w.on))?;
        Some(self.field_el(w, c, cx))
    }

    // One of your comments that waits.
    pub(super) fn mine_el(&self, k: &PullComment, placed: bool, c: &Colors, cx: &Context<Self>) -> Div {
        let field = self.field_on(|on| *on == On::Change(k.id.clone()), c, cx);
        let me = cx.weak_entity();
        let (id, text, other) = (k.id.clone(), k.text.clone(), me.clone());
        let change = Entry::new("Change", "edit", move |window, cx| {
            let _ = me.update(cx, |p, cx| p.open_field(On::Change(id.clone()), &text, window, cx));
        });
        let id = k.id.clone();
        let remove = Entry::new("Remove", "trash", move |_, cx| {
            let _ = other.update(cx, |p, cx| p.uncomment(&id, cx));
        });
        let more = menu::more_small(SharedString::from(format!("mine-more-{}", k.id)), vec![change, remove]);
        // Only a comment without its line says something else than that it waits.
        let waits = if k.gone {
            k.note.clone()
        } else {
            "Waits for your review".into()
        };
        let badge = if placed { format!("{waits}, {}", k.place) } else { waits };
        let shown = k.id.clone();
        div()
            .debug_selector(move || format!("mine-{shown}"))
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(
                head_el("You", String::new(), Some(badge), c)
                    .child(div().flex_1())
                    .child(more),
            )
            .child(field.unwrap_or_else(|| said(words(format!("mine-text-{}", k.id), &k.text))))
    }

    // A thread of GitHub, with the field for an answer.
    pub(super) fn thread_el(&self, t: &PullThread, placed: bool, c: &Colors, cx: &Context<Self>) -> Div {
        let place = match t.line {
            0 => name(&t.path).to_owned(),
            line => format!("{}, line {line}", name(&t.path)),
        };
        let rows = t.comments.iter().enumerate().map(|(i, k)| {
            let who = if k.mine { "You" } else { k.author.as_str() };
            let badge = (placed && i == 0).then(|| place.clone());
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_8)
                .child(head_el(who, when(&k.at), badge, c))
                .child(said(words(format!("said-{}-{i}", t.id), &k.text)))
        });
        let (id, asked) = (t.id.clone(), t.id.clone());
        let field = self.field_on(|on| *on == On::Reply(id.clone()), c, cx);
        let reply = div()
            .id(SharedString::from(format!("reply-{}", t.id)))
            .cursor_text()
            .text_color(c.fg_muted)
            .child("Leave a reply...")
            .on_click(cx.listener(move |p, _, window, cx| p.open_field(On::Reply(asked.clone()), "", window, cx)));
        let shown = t.id.clone();
        // One that waits from before stands under what it answers.
        let mine = self.one.review.comments.iter();
        let mine = mine.filter(|k| k.reply.as_ref() == Some(&t.id));
        let mine = mine.map(|k| self.mine_el(k, false, c, cx));
        div()
            .debug_selector(move || format!("thread-{shown}"))
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .children(rows)
            .children(mine)
            .child(
                div()
                    .mx(-tokens::SPACE_16)
                    .px(tokens::SPACE_16)
                    .pt(tokens::SPACE_12)
                    .border_t_1()
                    .border_color(c.border)
                    .child(field.unwrap_or_else(|| div().child(reply))),
            )
    }

    fn file_menu(&self, f: &FileDiff, d: &Loaded, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.weak_entity();
        let mut out = vec![];
        let file = d.file(&f.path).map(|(_, f)| f.clone());
        if let Some(file) = file.filter(|f| f.shown.is_none() && matches!(self.one.of, Of::All)) {
            let read = self.one.is_read(&file.path);
            let (label, mark) = if read {
                ("Mark as not reviewed", "unread")
            } else {
                ("Mark as reviewed", "read")
            };
            out.push(Entry::new(label, "check", move |_, cx| {
                let _ = me.update(cx, |p, cx| p.mark(&file, mark, cx));
            }));
        }
        out.extend(
            self.one
                .cards
                .sift
                .entries(&f.path, &self.one.cards.paths(), &self.sifting(cx)),
        );
        let repo = d.detail.url.split("/pull/").next().unwrap_or_default();
        let url = format!("{repo}/blob/{}/{}", d.detail.sha, f.path);
        let path = f.path.clone();
        out.push(Entry::new("Open on GitHub", "link-external", move |_, cx| cx.open_url(&url)).apart());
        out.push(Entry::new("Copy path", "copy", move |_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
        }));
        out
    }

    fn card_head_el(&self, f: usize, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Div {
        let file = &self.one.cards.files[f];
        let head = card_head(&file.path, file.add, file.del, c);
        let known = d.file(&file.path).map(|(_, f)| f.clone());
        let tick = known.filter(|_| matches!(self.one.of, Of::All)).map(|known| {
            let read = self.one.is_read(&known.path);
            let me = cx.weak_entity();
            let cut = known.shown.is_some();
            Checkbox::new(("pull-reviewed", f), "Reviewed", read)
                .disabled(cut)
                .on_change(move |on, _, cx| {
                    let mark = if *on { "read" } else { "unread" };
                    let _ = me.update(cx, |p, cx| p.mark(&known, mark, cx));
                })
        });
        head.children(tick.map(|t| div().flex_none().pl(tokens::SPACE_8).child(t)))
            .child(
                self.one
                    .cards
                    .sift
                    .arrow(("pull-fold", f), &file.path, &self.sifting(cx)),
            )
            .child(menu::more_small(("pull-file-more", f), self.file_menu(file, d, cx)))
    }

    fn line_el(&self, line: Div, f: usize, i: usize, c: &Colors, cx: &Context<Self>) -> AnyElement {
        if !matches!(self.one.of, Of::All) || !self.one.is_open() {
            return line.into_any_element();
        }
        let file = &self.one.cards.files[f];
        let place = place_of(&file.path, file.row(i));
        let group = SharedString::from(format!("pull-line-{f}-{i}"));
        let shown = place.line;
        let plus = div()
            .absolute()
            .left(tokens::SPACE_8)
            .top_0()
            .invisible()
            .group_hover(group.clone(), |d| d.visible())
            .flex()
            .items_center()
            .justify_center()
            .size(tokens::LINE_BODY)
            .rounded(tokens::R_ROW)
            .bg(c.primary)
            .child(kit::icon("add", tokens::ICON, c.on_primary));
        let row = line
            .id(group.clone())
            .group(group)
            .debug_selector(move || format!("line-{f}-{shown}"))
            .child(plus)
            .on_click(cx.listener(move |p, _, window, cx| p.open_field(On::Line(place.clone()), "", window, cx)));
        kit::stop(row, c, cx).into_any_element()
    }

    fn item_el(&self, at: usize, cx: &Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let cards = &self.one.cards;
        let (Some(item), Some(d)) = (cards.items.get(at), self.one.loaded()) else {
            return div().into_any_element();
        };
        let boxed = |el: Div| {
            let el = raised(&c).text_size(tokens::TEXT_BODY).child(el);
            div().p(tokens::SPACE_12).child(el).into_any_element()
        };
        let gone = || div().into_any_element();
        let url = format!("{}/files", d.detail.url);
        let github = Button::new(("pull-rest", at), "Open on GitHub").on_click(move |_, _, cx| cx.open_url(&url));
        let note = |id: &'static str, text: String, button: Button| {
            let note = Banner::new(id, Tone::Neutral, text).button(button);
            div()
                .debug_selector(move || id.into())
                .p(tokens::SPACE_12)
                .child(note)
                .into_any_element()
        };
        let inside = match item {
            CardItem::Head(f) | CardItem::Folded(f) => self.card_head_el(*f, d, &c, cx).into_any_element(),
            CardItem::Top | CardItem::End(_) => gone(),
            CardItem::Line(f, i) => self.line_el(cards.line(at, *f, *i, cx), *f, *i, &c, cx),
            CardItem::Pair(f, l, r) => {
                let line = cards.pair(at, *f, *l, *r, cx);
                match r.or(*l) {
                    Some(i) => self.line_el(line, *f, i, &c, cx),
                    None => line.into_any_element(),
                }
            }
            CardItem::Gap(f, gap) => {
                let (f, shown) = (*f, gap.clone());
                gap_el(("pull-gap", at), gap, &c)
                    .on_click(cx.listener(move |p, _, _, cx| p.open_gap(f, &shown, cx)))
                    .into_any_element()
            }
            CardItem::Bare(_) => note("pull-bare", "This file has no lines to show".into(), github),
            CardItem::Cut(f) => note("pull-cut", cards.files[*f].cut.clone().unwrap_or_default(), github),
            CardItem::Own(_, Under::Thread(id)) => match d.detail.threads.iter().find(|t| t.id == *id) {
                Some(t) => boxed(self.thread_el(t, false, &c, cx)),
                None => gone(),
            },
            CardItem::Own(_, Under::Mine(id)) => match self.one.review.comments.iter().find(|k| k.id == *id) {
                Some(k) => boxed(self.mine_el(k, false, &c, cx)),
                None => gone(),
            },
            CardItem::Own(_, Under::Field) => match self.field_on(|on| matches!(on, On::Line(_)), &c, cx) {
                Some(field) => boxed(field),
                None => gone(),
            },
        };
        let framed = framed(item, inside, &c);
        div().px(tokens::SPACE_16).child(framed).into_any_element()
    }

    // The bar over the files: a way to each of them, whose changes show, and how.
    fn diff_bar(&self, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Div {
        let me = cx.weak_entity();
        let files = self.one.cards.files.iter().map(|f| {
            let (me, path) = (me.clone(), f.path.clone());
            Entry::new(name(&f.path).to_owned(), "file", move |_, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.one.shows = Some((path.clone(), None));
                    p.lay_out(cx);
                });
            })
            .note(super::page::count_text(f.add as u64, f.del as u64))
        });
        let shown = match &self.one.of {
            Of::All => None,
            Of::Commit(sha, _) => Some(sha.as_str()),
        };
        let commits = &d.detail.commits;
        let pick = |label: String, sha: Option<String>, on: bool| {
            let me = me.clone();
            Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |p, cx| p.show_commit(sha.clone(), cx));
            })
        };
        let newest = commits.last().map(|m| m.oid.clone());
        let mut of = vec![pick("All commits".into(), None, shown.is_none())];
        of.extend(newest.map(|sha| {
            let on = shown == Some(sha.as_str());
            pick("Newest commit only".into(), Some(sha), on)
        }));
        of.extend(commits.iter().rev().enumerate().map(|(i, m)| {
            let title = m.message.lines().next().unwrap_or_default().to_owned();
            let url = format!("{}/commits/{}", d.detail.url, m.oid);
            let entry = Entry::new(title, "git-commit", move |_, cx| cx.open_url(&url)).note(when(&m.at));
            if i == 0 { entry.apart() } else { entry }
        }));
        let shape = self.one.cards.shape;
        let draw = |label: &'static str, to: Shape, on: bool| {
            let me = me.clone();
            Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.one.cards.shape = to;
                    p.lay_out(cx);
                });
            })
        };
        let look = vec![
            draw("Unified", Shape { split: false, ..shape }, !shape.split),
            draw("Side by side", Shape { split: true, ..shape }, shape.split),
            draw(
                "Hide changes in spaces",
                Shape {
                    no_spaces: !shape.no_spaces,
                    ..shape
                },
                shape.no_spaces,
            )
            .apart(),
        ];
        let (sift, paths, act) = (&self.one.cards.sift, self.one.cards.paths(), self.sifting(cx));
        let part = |id: &'static str, label: &'static str, icon: &'static str, n: usize, entries: Vec<Entry>| {
            Button::new(id, label)
                .icon(icon)
                .quiet()
                .note(n.to_string())
                .menu(entries)
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_4)
            .h(crate::diff::HEAD_H)
            .mx(tokens::SPACE_16)
            .mb(tokens::SPACE_12)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .border_1()
            .border_color(c.border_card)
            .bg(c.background_lane_card)
            .child(part(
                "pull-files",
                "Files",
                "list-tree",
                self.one.cards.files.len(),
                files.collect(),
            ))
            .child(part("pull-commits", "Commits", "git-commit", commits.len(), of))
            .child(div().flex_1())
            .children(sift.button("pull-langs", &paths, &act))
            .child(menu::icon("pull-look", "sliders", "Display options", look))
    }

    // The changes of one commit, or of all of them.
    fn show_commit(&mut self, sha: Option<String>, cx: &mut Context<Self>) {
        self.one.of = match &sha {
            Some(sha) => Of::Commit(sha.clone(), None),
            None => Of::All,
        };
        self.lay_out(cx);
        cx.notify();
        let (Some(sha), Some((at, era))) = (sha, self.about()) else {
            return;
        };
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let asked = sha.clone();
            let got = cx.background_spawn(async move { api.gh_commit(&at, &asked) }).await;
            let _ = this.update(cx, |p, cx| {
                let waits = matches!(&p.one.of, Of::Commit(of, None) if *of == sha);
                if p.one.era != era || !waits {
                    return;
                }
                match got {
                    Ok(diff) => {
                        let patches: HashMap<String, String> = split_diff(&diff).into_iter().collect();
                        p.one.of = Of::Commit(sha, Some(Rc::new(patches)));
                    }
                    Err(e) => {
                        p.one.of = Of::All;
                        p.one.refused = Some(format!("The commit could not be loaded: {e}"));
                    }
                }
                p.lay_out(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn diff_el(&self, d: &Rc<Loaded>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let waits = matches!(self.one.of, Of::Commit(_, None));
        let bar = self.diff_bar(d, c, cx);
        let (sift, paths) = (&self.one.cards.sift, self.one.cards.paths());
        let line = sift.line_counted("pull-sift", &paths, &self.sifting(cx), c);
        let line = line.map(|l| l.px(tokens::SPACE_16).pb(tokens::SPACE_12));
        let rows = list(
            self.one.cards.list.clone(),
            cx.processor(|p: &mut Self, at: usize, _, cx| p.item_el(at, cx)),
        );
        let me = cx.entity().downgrade();
        let body = if waits {
            div().px(tokens::SPACE_16).child(kit::loading("pull-commit-loading", 4))
        } else {
            div()
                .size_full()
                .child(rows.size_full())
                .on_prepaint(move |_, window, cx| {
                    let me = me.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = me.update(cx, Self::look_end);
                    });
                })
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(bar)
            .children(line)
            .child(div().flex_1().min_h_0().child(body))
    }
}

// A field without a frame of its own, for a box that has one.
pub fn area(field: &Entity<TextareaState>) -> Textarea {
    Textarea::new(field)
        .appearance(false)
        .text_size(tokens::TEXT_BODY)
        .line_height(tokens::LINE_READING)
}

// The arrow that sends what is typed beside it.
pub fn send_button(id: &'static str, label: &'static str, off: bool) -> IconButton {
    IconButton::new(id, label, "arrow-up").round().disabled(off)
}

fn said(text: TextView) -> Div {
    div().text_size(tokens::TEXT_BODY).child(text)
}

// The lines around one of the file, for what stands on the overview.
pub fn around(d: &Rc<Loaded>, path: &str, line: usize) -> Option<(Patch, std::ops::Range<usize>, String)> {
    const NEAR: usize = 3;
    let patch = Patch::new(d.patches.get(path)?, grammar(code_lang(path)));
    let rows = patch.rows();
    let at = rows
        .iter()
        .position(|r| r.as_ref().is_some_and(|r| has(r, PullSide::Right, line)))?;
    let from = (at.saturating_sub(NEAR)..at)
        .rev()
        .take_while(|i| rows[*i].is_some())
        .last()
        .unwrap_or(at);
    let to = (at + 1..(at + 1 + NEAR).min(rows.len()))
        .take_while(|i| rows[*i].is_some())
        .last()
        .unwrap_or(at);
    let text = rows[at].as_ref()?.text.clone();
    Some((patch, from..to + 1, text))
}
