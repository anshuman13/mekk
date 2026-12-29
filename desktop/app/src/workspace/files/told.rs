// What the session explains in the review: one place at a time over the open file, its lines marked, the rest dimmed and the
// note under them, with arrows to the next place, in another file too.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Choices, IconButton};

use super::fetch;
use crate::diff::{DiffMode, DiffPane, Mark, inline_rows, told_view};
use crate::net::{Api, NetResult};
use crate::page_text::PageText;
use crate::protocol::Place;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, tokens};
use crate::workspace::changes::changed;
use crate::workspace::editor::{code_lang, grammar};
use crate::workspace::wide::wide_diff;
use crate::workspace::{Main, Pane, Workspace};

const NOTE_W: Pixels = px(620.);

// The two sides of the file, the same when nothing changed in it, and the lines gained and lost.
#[derive(Clone)]
struct Sides {
    old: String,
    new: String,
    lines: (usize, usize),
}

pub struct Told {
    places: Rc<[Place]>,
    at: usize,
    // From the project's folder.
    path: String,
    // The commit that was open, whose changes it shows while the file is still as that commit left it.
    commit: Option<String>,
    sides: Option<Result<Option<Sides>, String>>,
    whole: bool,
    pane: DiffPane,
    wide: ScrollHandle,
}

impl Told {
    fn place(&self) -> &Place {
        &self.places[self.at]
    }

    pub fn page_text(&self) -> PageText {
        let place = self.place();
        PageText::new("Review")
            .on(&self.path)
            .fact(
                "Shows your explanation of lines",
                format!("{}-{}", place.from, place.to),
            )
            .fact("Its note", &place.note)
    }

    // Stands at the lines again, which end with the file when it got shorter.
    fn begin(&mut self) {
        if let Some(Ok(Some(sides))) = &self.sides {
            let last = sides.new.lines().count().max(1);
            let (from, to) = (self.place().from.min(last), self.place().to.min(last));
            self.pane = DiffPane::told(from, to.max(from));
        }
    }
}

fn read(api: &Api, chat: &str, path: &str, commit: Option<&str>) -> NetResult<Option<Sides>> {
    let now = api.read_file(chat, path)?;
    if now.binary || now.image {
        return Ok(None);
    }
    let then = commit.and_then(|hash| {
        let new = api.rev_file(chat, hash, path).ok()?;
        let old = api.rev_file(chat, &format!("{hash}^"), path).ok()?;
        (new.content == now.content && !old.binary).then_some(old.content)
    });
    let (old, new) = (then.unwrap_or(now.original), now.content);
    let rows = inline_rows(&old, &new);
    let of = |mark| rows.iter().filter(|r| r.mark == mark).count();
    let lines = (of(Mark::Add), of(Mark::Del));
    Ok(Some(Sides { old, new, lines }))
}

impl Workspace {
    // The places the session explains and the one that shows, for the list in its answer.
    pub fn tells(&self) -> Option<(Rc<[Place]>, usize)> {
        self.told.as_ref().map(|t| (t.places.clone(), t.at))
    }

    // Shows the place `at` over the file that is open.
    pub fn explain(&mut self, places: Rc<[Place]>, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = places.get(at) else { return };
        self.follow_chat(cx);
        self.show_pane(Pane::Review, cx);
        self.main = Main::Editor;
        self.begins = false;
        let root = format!("{}/", self.dir.trim_end_matches('/'));
        let path = place.path.strip_prefix(&root).unwrap_or(&place.path);
        let path = path.trim_start_matches("./").to_owned();
        // The next place of the same file needs no new read.
        let kept = self.told.take().filter(|t| t.places == places && t.path == path);
        let reads = kept.is_none();
        // A commit stays open under it. Any other file becomes the open one, so that it is there after.
        if self.past.is_none() && reads {
            let all = !self.has_changed(&path, cx);
            self.explorer.update(cx, |e, cx| e.review_all(all, cx));
            self.editor.update(cx, |e, cx| e.preview(&path, None, window, cx));
            self.show_way(window, cx);
        }
        let (whole, sides) = kept.map_or((self.whole, None), |t| (t.whole, t.sides));
        let mut told = Told {
            places,
            at,
            path,
            commit: self.past.as_ref().map(|p| p.hash().to_owned()),
            sides,
            whole,
            pane: DiffPane::default(),
            wide: ScrollHandle::new(),
        };
        told.begin();
        self.told = Some(told);
        if reads {
            self.read_told(cx);
        }
        cx.notify();
    }

    fn read_told(&mut self, cx: &mut Context<Self>) {
        let Some(told) = &mut self.told else { return };
        told.sides = None;
        let (api, chat) = (self.store.read(cx).api(), self.chat.clone());
        let (path, commit) = (told.path.clone(), told.commit.clone());
        let of = (chat.clone(), path.clone());
        fetch(
            cx,
            move || read(&api, &chat, &path, commit.as_deref()),
            move |w, r, cx| {
                let chat = w.chat.clone();
                if let Some(t) = w.told.as_mut().filter(|t| (chat, t.path.clone()) == of) {
                    t.sides = Some(r.map_err(|e| e.to_string()));
                    t.begin();
                    cx.notify();
                }
            },
        );
        cx.notify();
    }

    // Takes the explanation away; false when there was none.
    pub fn leave_told(&mut self, cx: &mut Context<Self>) -> bool {
        let left = self.told.take().is_some();
        if left {
            cx.notify();
        }
        left
    }

    fn step_told(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((places, at)) = self.tells()
            && let Some(at) = at.checked_add_signed(by)
        {
            self.explain(places, at, window, cx);
        }
    }

    pub(super) fn told_head(&self, told: &Told, cx: &mut Context<Self>) -> Div {
        let sides = told.sides.as_ref().and_then(|s| s.as_ref().ok()?.as_ref());
        let lines = sides.map_or((0, 0), |s| s.lines);
        let me = cx.weak_entity();
        let turned = me.clone();
        let ways = (lines != (0, 0)).then(|| {
            let at = usize::from(told.whole);
            Choices::pills("review-ways", "What shows of the file", ["Changes", "File"], at).on_pick(move |i, _, cx| {
                let whole = *i == 1;
                let _ = turned.update(cx, |w, cx| {
                    if let Some(t) = &mut w.told {
                        t.whole = whole;
                        t.begin();
                    }
                    cx.notify();
                });
            })
        });
        let mut entries = vec![Entry::new("Hide the explanation", "close", move |_, cx| {
            let _ = me.update(cx, |w, cx| w.leave_told(cx));
        })];
        entries.extend(self.path_entries(&told.path, cx));
        self.file_bar(&told.path, lines, false, cx)
            .children(ways.map(|w| div().flex_none().child(w)))
            .child(menu::more("file-more", entries))
            .child(self.review_close(cx))
    }

    pub(super) fn told_el(&self, told: &Told, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let sides = match &told.sides {
            None => return changed::loading(0),
            Some(Err(why)) => {
                let again = cx.listener(|w, _, _, cx| w.read_told(cx));
                return changed::no_diff(&told.path, why, again, c, cx);
            }
            Some(Ok(None)) => return changed::says("This file has no text to show", c),
            Some(Ok(Some(sides))) => sides,
        };
        let new = &sides.new;
        let old = if told.whole { new } else { &sides.old };
        let (me, note) = (cx.weak_entity(), told.place().note.clone());
        let (at, size) = (told.at, told.places.len());
        let note = Rc::new(move |cx: &mut App| note_el(&me, &note, at, size, cx));
        let lang = grammar(code_lang(&told.path));
        let diff = told_view("told-diff", (old, new), lang, &told.pane, note, cx);
        wide_diff(("told-diff", 0usize), diff, old, new, DiffMode::Inline, &told.wide, cx)
    }
}

fn note_el(me: &WeakEntity<Workspace>, note: &str, at: usize, size: usize, cx: &mut App) -> AnyElement {
    let c = Theme::of(cx).c;
    let step = |id: &'static str, tip: &'static str, icon: &'static str, by: isize, off: bool| {
        let me = me.clone();
        IconButton::new(id, tip, icon)
            .disabled(off)
            .on_click(move |_, window, cx| {
                let _ = me.update(cx, |w, cx| w.step_told(by, window, cx));
            })
    };
    div()
        .flex()
        .items_start()
        .gap(tokens::SPACE_8)
        .max_w(NOTE_W)
        .mx(tokens::SPACE_16)
        .my(tokens::SPACE_8)
        .px(tokens::SPACE_12)
        .py(tokens::SPACE_8)
        .rounded(tokens::R_CARD)
        .border_1()
        .border_color(c.border)
        .bg(c.surf_card)
        .text_size(tokens::TEXT_SMALL)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .py(px(2.))
                .text_color(c.fg)
                .child(note.to_owned()),
        )
        .when(size > 1, |d| {
            d.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(tokens::SPACE_4)
                    .child(div().text_color(c.fg_muted).child(format!("{} of {size}", at + 1)))
                    .child(step("told-before", "Previous", "arrow-up", -1, at == 0))
                    .child(step("told-next", "Next", "arrow-down", 1, at + 1 == size)),
            )
        })
        .into_any_element()
}
