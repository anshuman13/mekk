// The change of the chosen file, beside the list: its lines against the last commit.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::rules::letter;
use super::{Changes, Leads, OpenDiff};
use crate::diff::{CardItem, Cards, FileDiff, Sifting, Sifts, card_head, framed, gap_el};
use crate::net::Api;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, kit, nothing, tokens};
use crate::workspace::files::{OpenFile, fetch};

// What stands beside the list. The one before stays until the new one is here.
pub(super) struct Beside {
    // Its sift holds for the list too.
    pub(super) cards: Cards<()>,
    // What it was read for, so the same is not laid out again.
    texts: Option<(String, String, String)>,
    failed: Option<(String, String)>,
    asked: u64,
}

impl Default for Beside {
    fn default() -> Self {
        Self {
            cards: Cards::default().picked(),
            texts: None,
            failed: None,
            asked: 0,
        }
    }
}

// The two texts of a file: at the last commit and on disk. Empty where it does not exist.
fn texts(api: &Api, chat: &str, path: &str, new: bool, gone: bool) -> Result<(String, String), String> {
    let old = if new {
        String::new()
    } else {
        let f = api.rev_file(chat, "HEAD", path).map_err(|e| e.to_string())?;
        if f.binary {
            return Ok(Default::default());
        } else {
            f.content
        }
    };
    if gone {
        return Ok((old, String::new()));
    }
    let f = api.read_file(chat, path).map_err(|e| e.to_string())?;
    Ok(if f.binary { Default::default() } else { (old, f.content) })
}

impl Changes {
    // The file whose change shows: the one the keys are on, else the first.
    pub(super) fn chosen(&self) -> Option<String> {
        let rows = self.listed();
        let at = |p: &String| rows.iter().any(|r| r.file.path == *p);
        self.selected
            .clone()
            .filter(at)
            .or_else(|| rows.first().map(|r| r.file.path.clone()))
    }

    // Shows other files in the list, or folds the chosen one. What goes into the commit stays as it is.
    pub(super) fn sift(&mut self, sifts: Sifts, cx: &mut Context<Self>) {
        let before = self.chosen();
        self.beside.cards.sift(sifts);
        self.beside.cards.lay_out(|_, _| vec![], |_| vec![]);
        if self.selected.is_some() && self.picked().is_none() {
            self.selected = self.rows().into_iter().next();
        }
        if self.chosen() != before {
            self.read_places(cx);
            self.read_beside(cx);
        }
        cx.notify();
    }

    pub(super) fn sifting(&self, cx: &Context<Self>) -> Sifting {
        let me = cx.weak_entity();
        Rc::new(move |sifts, cx| {
            let _ = me.update(cx, |ch, cx| ch.sift(sifts, cx));
        })
    }

    // Reads the change of the chosen file, after another one was chosen or the files changed.
    pub(super) fn read_beside(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.chosen() else { return };
        let Some(row) = self.list().into_iter().find(|r| r.file.path == path) else {
            return;
        };
        if row.file.conflict {
            return;
        }
        self.beside.asked += 1;
        let status = letter(&row.file);
        let (new, gone) = (matches!(status.as_str(), "?" | "A" | "U" | "R"), status == "D");
        let (api, chat, asked) = (self.api.clone(), self.chat.clone(), self.beside.asked);
        let read = path.clone();
        fetch(
            cx,
            move || texts(&api, &chat, &read, new, gone),
            move |c, got, cx| {
                if c.beside.asked != asked {
                    return;
                }
                match got {
                    Ok((old, new)) => {
                        let texts = Some((path.clone(), old, new));
                        c.beside.failed = None;
                        if c.beside.texts != texts {
                            let (_, old, new) = texts.as_ref().expect("the texts");
                            // Lines you opened stay open while the agent goes on with the file.
                            let mut file = FileDiff::of_texts(&path, old, new);
                            if let Some(before) = c.beside.cards.files.first().filter(|f| f.path == path) {
                                file.keep_open(before);
                            } else {
                                c.beside.cards.list.scroll_to(ListOffset::default());
                            }
                            c.beside.cards.files = vec![file];
                            c.beside.cards.lay_out(|_, _| vec![], |_| vec![]);
                            c.beside.texts = texts;
                        }
                    }
                    Err(e) => c.beside.failed = Some((path, e)),
                }
                cx.notify();
            },
        );
    }

    pub(super) fn page_beside(&self, down: bool, cx: &mut Context<Self>) {
        self.beside.cards.page(down);
        cx.notify();
    }

    pub(super) fn step_change(&self, down: bool, cx: &mut Context<Self>) {
        self.beside.cards.step_change(down);
        cx.notify();
    }

    fn file_menu(&self, path: &str, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.weak_entity();
        type Act = fn(&mut Changes, String, &mut Context<Changes>);
        let entry = |label: &'static str, icon: &'static str, act: Act| {
            let (me, path) = (me.clone(), path.to_owned());
            Entry::new(label, icon, move |_, cx| {
                let _ = me.update(cx, |ch, cx| act(ch, path.clone(), cx));
            })
        };
        let idle = self.busy.is_none();
        let undoes = idle && self.can_undo().0.iter().any(|r| r.file.path == path);
        let gone = self.list().iter().any(|r| r.file.path == path && r.file.status == "D");
        let sift = &self.beside.cards.sift;
        let mut out = sift.entries(path, &self.rows_paths(), &self.sifting(cx));
        out.extend([
            entry("Undo the changes", "discard", |ch, p, cx| ch.undo(vec![p], false, cx))
                .disabled(!undoes)
                .apart(),
            // The editor has each change with its own button.
            entry("Leave one change out", "check", |_, p, cx| {
                cx.emit(OpenDiff { path: p, stay: false })
            })
            .disabled(self.halts() || gone),
            entry("Show to the session", "comment", |_, p, cx| cx.emit(Leads::Show(p))),
            entry("Open the file", "file", |_, p, cx| {
                cx.emit(OpenFile { path: p, line: None })
            })
            .disabled(gone)
            .apart(),
            entry("Copy path", "copy", |_, p, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(p));
            }),
        ]);
        out
    }

    fn beside_item(&self, at: usize, cx: &Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let cards = &self.beside.cards;
        let Some(item) = cards.items.get(at) else {
            return div().into_any_element();
        };
        let inside = match item {
            CardItem::Head(f) | CardItem::Folded(f) => {
                let file = &cards.files[*f];
                card_head(&file.path, file.add, file.del, &c)
                    .child(cards.sift.arrow("beside-fold", &file.path, &self.sifting(cx)))
                    .child(menu::more_small("beside-more", self.file_menu(&file.path, cx)))
                    .into_any_element()
            }
            CardItem::Line(f, i) => cards.line(at, *f, *i, cx).into_any_element(),
            CardItem::Pair(f, l, r) => cards.pair(at, *f, *l, *r, cx).into_any_element(),
            CardItem::Gap(f, gap) => {
                let (f, shown) = (*f, gap.clone());
                gap_el(("beside-gap", at), gap, &c)
                    .on_click(cx.listener(move |ch, _, _, cx| {
                        ch.beside.cards.open_gap(f, &shown);
                        ch.beside.cards.lay_out(|_, _| vec![], |_| vec![]);
                        cx.notify();
                    }))
                    .into_any_element()
            }
            CardItem::Bare(_) => div()
                .p(tokens::SPACE_16)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .child("This file has no lines to show")
                .into_any_element(),
            CardItem::Top | CardItem::Own(..) | CardItem::Cut(_) | CardItem::End(_) => div().into_any_element(),
        };
        framed(item, inside, &c)
    }

    pub(super) fn beside_el(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        if self.chosen().is_none() {
            if !self.list().is_empty() {
                return nothing("No files to show", "", None, c).into_any_element();
            }
            // What the box says tells more while there is one.
            let clean = self.next.is_some() && self.unread.is_none();
            return if clean {
                nothing("Nothing to commit", "", None, c).into_any_element()
            } else {
                div().into_any_element()
            };
        }
        if let Some((path, e)) = &self.beside.failed {
            let retry =
                kit::button("beside-retry", "Try again", c).on_click(cx.listener(|ch, _, _, cx| ch.read_beside(cx)));
            return crate::theme::failed(cx, format!("Could not load {path}: {e}"), Some(retry), c).into_any_element();
        }
        let rows = list(
            self.beside.cards.list.clone(),
            cx.processor(|ch: &mut Self, at: usize, _, cx| ch.beside_item(at, cx)),
        );
        self.beside.cards.over(rows.size_full())
    }
}
