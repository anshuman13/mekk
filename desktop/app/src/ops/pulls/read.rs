// One file of the pull request: its lines, one row each so that a long one stays fast, with the comments under their
// lines. It is read once its last line was on screen.
use std::rc::Rc;

use gpui_kit::component::ElementExt;
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Banner, Button, Field, Tone};

use super::one::{Loaded, View};
use super::{AddToChat, Pulls};
use crate::diff::{InlineRow, Mark, Patch};
use crate::format::grouped;
use crate::ops::data::{PrFile, PullComment, PullReview, PullSide, PullThread};
use crate::theme::menu::{self, Entry};
use crate::theme::press::found;
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{day_word, now_ms, parse};
use crate::workspace::editor::{code_lang, grammar};

// What stays on screen of the page before.
const KEPT: Pixels = px(48.);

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
    // The thread it answers, by its id.
    Reply(PullThreadPlace),
    // The comment it changes, by its id.
    Change(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PullThreadPlace {
    pub id: String,
    pub place: Place,
}

impl On {
    fn key(&self) -> String {
        match self {
            Self::Line(p) => format!("{:?} {} {}", p.side, p.line, p.path),
            Self::Reply(t) => t.id.clone(),
            Self::Change(id) => id.clone(),
        }
    }
}

pub struct Writing {
    pub on: On,
    field: Entity<TextareaState>,
    failed: Option<String>,
    _sub: Subscription,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Head,
    // A line of the patch, or the gap between two parts, by its place in it.
    Line(usize),
    // A thread and a comment that waits, by their ids.
    Thread(String),
    Mine(String),
    // The field for a new comment.
    Field,
    // A file without lines to show, such as a picture.
    Bare,
    // Says how much of a file that is too long shows.
    Cut,
    Foot,
}

pub struct Reader {
    pub path: String,
    pub patch: Patch,
    pub rows: Vec<Row>,
    pub list: ListState,
    // The choices of the line that was pressed, by its row.
    menu: Option<(usize, Entity<PopupMenu>, Subscription)>,
    // Its last line was on screen.
    ended: bool,
}

pub fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn has(r: &InlineRow, side: PullSide, line: usize) -> bool {
    match side {
        PullSide::Left => r.old == Some(line),
        PullSide::Right => r.new == Some(line),
    }
}

// What stands under a line: the threads on it, your comments that wait, and the field while you write there.
fn under(r: &InlineRow, threads: &[&PullThread], review: &PullReview, path: &str, on: Option<&On>, out: &mut Vec<Row>) {
    let here = threads.iter().filter(|t| has(r, t.side, t.line));
    out.extend(here.map(|t| Row::Thread(t.id.clone())));
    let mine = review.comments.iter().filter(|k| k.path == path && k.reply.is_none());
    let mine = mine.filter(|k| !k.gone && has(r, k.side, k.line));
    out.extend(mine.map(|k| Row::Mine(k.id.clone())));
    if let Some(On::Line(p)) = on
        && has(r, p.side, p.line)
    {
        out.push(Row::Field);
    }
}

pub fn rows(patch: &Patch, d: &Loaded, review: &PullReview, path: &str, on: Option<&On>) -> Vec<Row> {
    let threads = d.detail.threads.iter();
    let threads: Vec<_> = threads.filter(|t| t.path == path && !t.solved && t.line > 0).collect();
    let mut out = vec![Row::Head];
    for (i, r) in patch.rows().iter().enumerate() {
        out.push(Row::Line(i));
        if let Some(r) = r {
            under(r, &threads, review, path, on, &mut out);
        }
    }
    let cut = d.file(path).is_some_and(|(_, f)| f.shown.is_some());
    if cut {
        out.push(Row::Cut);
    } else if patch.rows().is_empty() {
        out.push(Row::Bare);
    }
    out.push(Row::Foot);
    out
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

// "Grace, yesterday".
pub fn by(author: &str, at: &str) -> String {
    match parse(at) {
        Some(t) => format!("{author}, {}", day_word(t, now_ms())),
        None => author.to_owned(),
    }
}

// The column that the page's other parts stand in.
fn lane(el: impl IntoElement) -> Div {
    div()
        .w_full()
        .max_w(kit::COLUMN_W)
        .mx_auto()
        .px(tokens::SPACE_32)
        .child(el)
}

pub fn words(id: impl Into<SharedString>, text: &str) -> TextView {
    TextView::markdown(ElementId::Name(id.into()), text.to_owned()).selectable(true)
}

impl Pulls {
    // Shows this file from where you left it.
    pub(super) fn open_file(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(d) = self.one.loaded().cloned() else { return };
        let Some((_, file)) = d.file(path) else {
            self.one.view = View::Top;
            return;
        };
        let patch = d.patches.get(path).map_or("", String::as_str);
        let list = ListState::new(0, ListAlignment::Top, px(400.));
        self.one.reader = Some(Reader {
            path: path.to_owned(),
            patch: Patch::new(patch, grammar(code_lang(path))),
            rows: vec![],
            list: list.clone(),
            menu: None,
            ended: false,
        });
        self.lay_out(cx);
        if let Some(top) = self.one.tops.get(path) {
            list.scroll_to(*top);
        }
        self.mark(file, "opened", cx);
    }

    pub(super) fn leave_file(&mut self) {
        if let Some(r) = self.one.reader.take() {
            self.one.tops.insert(r.path, r.list.logical_scroll_top());
        }
    }

    pub(super) fn mark(&mut self, f: &PrFile, mark: &'static str, cx: &mut Context<Self>) {
        let body = json!({ "path": f.path, "hash": f.hash, "as": mark, "sha": self.sha() });
        // A mark that was not kept leaves the file open, which is what you see.
        self.write("mark", body, |_, _, _| {}, cx);
    }

    // The rows again, after the threads, your comments or the field changed.
    pub(super) fn lay_out(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.one.loaded().cloned() else { return };
        let Some(r) = &self.one.reader else {
            // It was asked for before the pull request was here.
            if let View::File(path) = self.one.view.clone() {
                self.open_file(&path, cx);
            }
            return;
        };
        let on = self.one.field.as_ref().map(|w| &w.on);
        let rows = rows(&r.patch, &d, &self.one.review, &r.path, on);
        let r = self.one.reader.as_mut().expect("the reader");
        if rows != r.rows {
            let top = r.list.logical_scroll_top();
            r.list.reset(rows.len());
            r.list.scroll_to(top);
            r.rows = rows;
            r.menu = None;
        }
        cx.notify();
    }

    // Once the frame is laid out: the last line is on screen, or was scrolled past.
    fn look_end(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.one.reader.as_mut().filter(|r| !r.ended) else {
            return;
        };
        let line = |row: &Row| matches!(row, Row::Line(_) | Row::Bare);
        let Some(last) = r.rows.iter().rposition(line) else {
            return;
        };
        let view = r.list.viewport_bounds();
        let seen = match r.list.bounds_for_item(last) {
            Some(b) => b.size.height > px(0.) && b.bottom() <= view.bottom() + px(1.),
            None => r.list.logical_scroll_top().item_ix > last,
        };
        if view.size.height <= px(0.) || !seen {
            return;
        }
        r.ended = true;
        let path = r.path.clone();
        let file = self
            .one
            .loaded()
            .and_then(|d| Some(d.file(&path)?.1.clone()))
            .filter(|f| f.shown.is_none() && !self.one.is_read(&path));
        if let Some(f) = file {
            self.mark(&f, "read", cx);
        }
    }

    // The file after or before this one.
    pub(super) fn step_file(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let View::File(path) = &self.one.view else { return };
        let to = self.one.loaded().and_then(|d| {
            let at = d.file(path)?.0.checked_add_signed(by)?;
            Some(d.detail.files.get(at)?.path.clone())
        });
        if let Some(to) = to {
            self.one.tops.remove(&to);
            self.go(View::File(to), window, cx);
        }
    }

    // The next one you have not read, else your review.
    pub(super) fn next_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.after_this().map_or(View::Review, View::File);
        if let View::File(path) = &to {
            self.one.tops.remove(path);
        }
        self.go(to, window, cx);
    }

    fn after_this(&self) -> Option<String> {
        let View::File(path) = &self.one.view else { return None };
        self.one.next_unread(Some(self.one.loaded()?.file(path)?.0))
    }

    pub(super) fn page_file(&self, pages: f32, cx: &mut Context<Self>) {
        if let Some(r) = &self.one.reader {
            let page = (r.list.viewport_bounds().size.height - KEPT).max(KEPT);
            r.list.scroll_by(page * pages);
            cx.notify();
        }
    }

    // Shows the line of a comment, with a few lines above it.
    pub(super) fn go_to_line(
        &mut self,
        path: &str,
        side: PullSide,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go(View::File(path.to_owned()), window, cx);
        let Some(r) = &self.one.reader else { return };
        let at = r.rows.iter().position(|row| match row {
            Row::Line(i) => r.patch.rows()[*i].as_ref().is_some_and(|l| has(l, side, line)),
            _ => false,
        });
        r.list.scroll_to(ListOffset {
            item_ix: at.unwrap_or_default().saturating_sub(4),
            offset_in_item: px(0.),
        });
    }

    // The two things a line is pressed for, under it.
    fn press_line(&mut self, row: usize, at: Place, window: &mut Window, cx: &mut Context<Self>) {
        let Some(number) = self.open else { return };
        let me = cx.entity().downgrade();
        let (write, prompt) = (On::Line(at.clone()), line_prompt(number, &at));
        let entries = [
            Entry::new("Write a comment", "comment", move |window, cx| {
                let _ = me.update(cx, |p, cx| p.open_field(write.clone(), "", window, cx));
            }),
            Entry::new("Ask the agent", "sparkle", {
                let me = cx.entity().downgrade();
                move |_, cx| {
                    let _ = me.update(cx, |_, cx| cx.emit(AddToChat(prompt.clone())));
                }
            }),
        ];
        let back = window.focused(cx);
        let menu = PopupMenu::build(window, cx, |m, window, cx| {
            let m = back.clone().into_iter().fold(m, PopupMenu::action_context);
            menu::fill(m, &entries, window, cx)
        });
        menu.focus_handle(cx).focus(window, cx);
        let closed = cx.subscribe_in(&menu, window, move |p: &mut Self, _, _: &DismissEvent, window, cx| {
            if let Some(r) = &mut p.one.reader {
                r.menu = None;
            }
            // The field may have taken the keys.
            if p.one.field.is_none() {
                p.page_focus.focus(window, cx);
            }
            cx.notify();
        });
        if let Some(r) = &mut self.one.reader {
            r.menu = Some((row, menu, closed));
        }
        cx.notify();
    }

    // The field for a comment, with what was typed there before.
    pub(super) fn open_field(&mut self, on: On, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_field(cx);
        let kept = self.one.kept.get(&on.key()).cloned();
        let text = kept.unwrap_or_else(|| text.to_owned());
        let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 12).default_value(text));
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

    // Keeps the comment on the server until the review goes out.
    pub(super) fn add_comment(&mut self, cx: &mut Context<Self>) {
        let sha = self.sha();
        let Some(w) = self.one.field.as_mut().filter(|_| !self.one.saving) else {
            return;
        };
        let text = w.field.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let new = uuid::Uuid::new_v4().to_string();
        let at = |p: &Place| json!({ "id": new, "path": p.path, "line": p.line, "side": p.side, "quote": p.quote });
        let mut body = match &w.on {
            On::Line(p) => at(p),
            On::Reply(t) => {
                let mut body = at(&t.place);
                body["reply"] = json!(t.id);
                body
            }
            On::Change(id) => json!({ "id": id }),
        };
        body["text"] = json!(text);
        body["sha"] = json!(sha);
        w.failed = None;
        self.one.saving = true;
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
                Err(e) => {
                    if let Some(w) = &mut p.one.field {
                        w.failed = Some(e);
                    }
                }
            }
        };
        self.write("comment", body, done, cx);
        cx.notify();
    }

    pub(super) fn uncomment(&mut self, id: &str, cx: &mut Context<Self>) {
        self.one.kept.remove(id);
        self.write("uncomment", json!({ "id": id }), Self::say_refused, cx);
    }

    fn field_el(&self, w: &Writing, c: &Colors, cx: &Context<Self>) -> Div {
        let (label, add) = match w.on {
            On::Line(_) => ("Your comment", "Add comment"),
            On::Reply(_) => ("Your reply", "Add reply"),
            On::Change(_) => ("Your comment", "Save"),
        };
        let empty = w.field.read(cx).value().trim().is_empty();
        let save = Button::new("pull-add", add)
            .primary()
            .tip(format!("{add} (⌘Enter)"))
            .disabled(empty)
            .loading(self.one.saving)
            .on_click(cx.listener(|p, _, _, cx| p.add_comment(cx)));
        let cancel = Button::new("pull-cancel", "Cancel")
            .tip("Cancel (Escape)")
            .on_click(cx.listener(|p, _, window, cx| p.close_field(window, cx)));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .child(Field::area(label, &w.field).error(w.failed.clone()))
            .child(
                div()
                    .flex()
                    .gap(tokens::SPACE_8)
                    .child(found("pull-add", save))
                    .child(cancel),
            )
            .text_color(c.fg)
    }

    // The field, while it is open for this.
    pub(super) fn field_on(&self, is: impl Fn(&On) -> bool, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let w = self.one.field.as_ref().filter(|w| is(&w.on))?;
        Some(self.field_el(w, c, cx))
    }

    // One of your comments that waits, under `head`.
    pub(super) fn mine_el(
        &self,
        k: &PullComment,
        head: String,
        end: Option<Button>,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Div {
        let body = self.field_on(|on| *on == On::Change(k.id.clone()), c, cx);
        let open = body.is_some();
        let (id, text, gone) = (k.id.clone(), k.text.clone(), k.id.clone());
        let change = Button::new(SharedString::from(format!("change-{id}")), "Change")
            .quiet()
            .on_click(cx.listener(move |p, _, window, cx| p.open_field(On::Change(id.clone()), &text, window, cx)));
        let remove = Button::new(SharedString::from(format!("remove-{gone}")), "Remove")
            .quiet()
            .on_click(cx.listener(move |p, _, _, cx| p.uncomment(&gone, cx)));
        let shown = k.id.clone();
        div()
            .debug_selector(move || format!("mine-{shown}"))
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(div().text_color(c.fg_muted).child(head))
            .child(body.unwrap_or_else(|| div().child(words(format!("mine-text-{}", k.id), &k.text))))
            .when(!open, |d| {
                let row = div().flex().flex_wrap().ml(-tokens::SPACE_12).gap(tokens::SPACE_8);
                d.child(row.children(end).child(change).child(remove))
            })
    }

    // A thread of GitHub with your answers that wait.
    pub(super) fn thread_el(
        &self,
        t: &PullThread,
        head: Option<&str>,
        end: Option<Button>,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Div {
        let said = t.comments.iter().enumerate().map(|(i, k)| {
            let who = if k.mine { "You" } else { k.author.as_str() };
            let who = match head.filter(|_| i == 0) {
                Some(place) => format!("{who}, {place}"),
                None => who.to_owned(),
            };
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_4)
                .child(div().text_color(c.fg_muted).child(by(&who, &k.at)))
                .child(words(format!("said-{}-{i}", t.id), &k.text))
        });
        let mine = self.one.review.comments.iter();
        let mine = mine.filter(|k| k.reply.as_ref() == Some(&t.id));
        let mine = mine.map(|k| self.mine_el(k, format!("You. {}", k.note), None, c, cx));
        let id = t.id.clone();
        let field = self.field_on(|on| matches!(on, On::Reply(r) if r.id == id), c, cx);
        let at = PullThreadPlace {
            id: t.id.clone(),
            place: Place {
                path: t.path.clone(),
                line: t.line,
                side: t.side,
                quote: String::new(),
            },
        };
        let (key, shown) = (SharedString::from(format!("reply-{}", t.id)), t.id.clone());
        let reply = Button::new(key, "Reply")
            .quiet()
            .on_click(cx.listener(move |p, _, window, cx| p.open_field(On::Reply(at.clone()), "", window, cx)));
        let row = div()
            .flex()
            .flex_wrap()
            .ml(-tokens::SPACE_12)
            .gap(tokens::SPACE_8)
            .children(end)
            .child(reply);
        div()
            .debug_selector(move || format!("thread-{shown}"))
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .children(said)
            .children(mine)
            .child(field.unwrap_or(row))
    }

    fn line_el(&self, at: usize, i: usize, r: &Reader, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let line = r.patch.row(i, cx);
        let Some(row) = &r.patch.rows()[i] else {
            return line.into_any_element();
        };
        let place = place_of(&r.path, row);
        let menu = r.menu.as_ref().filter(|m| m.0 == at).map(|m| m.1.clone());
        let hover = c.list_hover;
        let shown = place.line;
        let line = kit::stop(line.id(("pull-line", i)), c, cx)
            .debug_selector(move || format!("line-{shown}"))
            .relative()
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .on_click(cx.listener(move |p, _, window, cx| p.press_line(at, place.clone(), window, cx)));
        div()
            .child(line)
            .children(menu.map(|menu| {
                let open = anchored().snap_to_window_with_margin(tokens::SPACE_8).child(menu);
                div().pl(tokens::SPACE_40).child(deferred(open).with_priority(1))
            }))
            .into_any_element()
    }

    fn head_el(&self, r: &Reader, d: &Loaded, c: &Colors) -> Div {
        let (at, all) = (d.file(&r.path).map_or(0, |(i, _)| i + 1), d.detail.files.len());
        let count = format!("{at} of {all}");
        let under = match folder(&r.path) {
            "" => count,
            folder => format!("{folder}, {count}"),
        };
        super::page::title_el(name(&r.path).to_owned(), under, c)
            .pt(tokens::SPACE_24)
            .pb(tokens::SPACE_24)
    }

    fn foot_el(&self, cx: &Context<Self>) -> Div {
        let label = if self.after_this().is_some() {
            "Next file"
        } else {
            "Finish the review"
        };
        let next = Button::new("pull-next", label)
            .primary()
            .on_click(cx.listener(|p, _, window, cx| p.next_file(window, cx)));
        div()
            .flex()
            .pt(tokens::SPACE_24)
            .pb(tokens::SPACE_48)
            .child(found("pull-next", next))
    }

    // Row `at`, in the page's column. The lines and what stands between them are one box.
    fn row_el(&self, at: usize, cx: &Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let (Some(r), Some(d)) = (&self.one.reader, self.one.loaded()) else {
            return div().into_any_element();
        };
        let Some(row) = r.rows.get(at) else {
            return div().into_any_element();
        };
        let card = |el: Div| {
            let card = kit::card(&c).p(tokens::SPACE_12).child(el);
            div()
                .p(tokens::SPACE_12)
                .text_size(tokens::TEXT_BODY)
                .child(card)
                .into_any_element()
        };
        let url = format!("{}/files", d.detail.url);
        let github = Button::new("pull-rest", "Open on GitHub").on_click(move |_, _, cx| cx.open_url(&url));
        let inside = match row {
            Row::Head => return lane(self.head_el(r, d, &c)).into_any_element(),
            Row::Foot => return lane(self.foot_el(cx)).into_any_element(),
            Row::Cut => {
                let text = d.file(&r.path).and_then(|(_, f)| cut_text(f)).unwrap_or_default();
                let more = Banner::new("pull-cut", Tone::Neutral, text).button(github);
                return lane(
                    div()
                        .debug_selector(|| "pull-cut".into())
                        .pt(tokens::SPACE_16)
                        .child(more),
                )
                .into_any_element();
            }
            Row::Bare => {
                let more = Banner::new("pull-bare", Tone::Neutral, "This file has no lines to show").button(github);
                return lane(more).into_any_element();
            }
            Row::Line(i) => self.line_el(at, *i, r, &c, cx),
            Row::Thread(id) => match d.detail.threads.iter().find(|t| t.id == *id) {
                Some(t) => card(self.thread_el(t, None, None, &c, cx)),
                None => div().into_any_element(),
            },
            Row::Mine(id) => match self.one.review.comments.iter().find(|k| k.id == *id) {
                Some(k) => card(self.mine_el(k, format!("You. {}", k.note), None, &c, cx)),
                None => div().into_any_element(),
            },
            Row::Field => match self.field_on(|on| matches!(on, On::Line(_)), &c, cx) {
                Some(field) => card(field),
                None => div().into_any_element(),
            },
        };
        let first = at == 1;
        let last = matches!(r.rows.get(at + 1), Some(Row::Cut | Row::Foot));
        let side = |d: Div| d.bg(c.background_quiet).border_color(c.border_card).border_x_1();
        lane(
            side(div())
                .when(first, |d| d.border_t_1().rounded_t(tokens::R_CARD).pt(tokens::SPACE_8))
                .when(last, |d| d.border_b_1().rounded_b(tokens::R_CARD).pb(tokens::SPACE_8))
                .child(inside),
        )
        .into_any_element()
    }

    pub(super) fn file_el(&self, cx: &mut Context<Self>) -> Div {
        let Some(r) = &self.one.reader else { return div() };
        let rows = list(
            r.list.clone(),
            cx.processor(|p: &mut Self, at: usize, _, cx| p.row_el(at, cx)),
        );
        let me = cx.entity().downgrade();
        div()
            .size_full()
            .child(rows.size_full())
            .on_prepaint(move |_, window, cx| {
                let me = me.clone();
                window.defer(cx, move |_, cx| {
                    let _ = me.update(cx, Self::look_end);
                });
            })
    }
}

// The lines around one of the file, for what stands on a page of its own.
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
