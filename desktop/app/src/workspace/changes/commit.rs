// What Commits opens: a commit with its title, who made it and its message, or what changed between two versions. All its
// files stand under each other with their changes.
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Avatar;

use super::history::History;
use crate::diff::{CardItem, Cards, FileDiff, Gap, Sifting, card_head, framed, gap_el, split_diff};
use crate::net::{Api, GraphCommit, NetResult};
use crate::page_text::PageText;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{now_ms, stamp};
use crate::workspace::files::{OpenFile, fetch};

// Git's hash of an empty folder, which a first commit is compared with.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
// A side naming the work tree, as the server's compare route takes it.
pub(super) const WORKTREE: &str = "WORKTREE";
// The files on disk have no patch, so each is read. More than this would take too long.
const MOST_READ: usize = 100;
const TEXT_W: Pixels = px(860.);

#[derive(Clone)]
pub(super) enum What {
    Commit(GraphCommit),
    // `three` compares from the merge base of the two.
    Range { a: String, b: String, three: bool },
}

// The answer to a commit or a range.
struct Read {
    message: String,
    // The commit the newer side names, which hidden lines are read from. None for the files on disk.
    to: Option<String>,
    files: Vec<Raw>,
}

// A changed file before its lines are laid out.
struct Raw {
    path: String,
    add: usize,
    del: usize,
    lines: Lines,
}

enum Lines {
    Patch(String),
    Texts(String, String),
    Unread,
}

impl Raw {
    fn draw(self) -> FileDiff {
        match self.lines {
            Lines::Patch(patch) => FileDiff::of_patch(&self.path, &patch, self.add, self.del),
            Lines::Texts(old, new) => FileDiff::of_texts(&self.path, &old, &new),
            Lines::Unread => {
                let mut file = FileDiff::of_patch(&self.path, "", self.add, self.del);
                file.cut = Some("Its lines are not shown, as too many files changed".into());
                file
            }
        }
    }
}

pub(super) struct Shown {
    pub(super) what: What,
    to: Option<String>,
    message: String,
    pub(super) cards: Cards<()>,
    loaded: bool,
    // The file to show first.
    first: Option<String>,
    unread: Option<String>,
}

fn read(api: &Api, chat: &str, what: &What) -> NetResult<Read> {
    let (a, b, three, message) = match what {
        What::Commit(c) => {
            let d = api.commit_details(chat, &c.hash)?;
            // A commit that is not pushed comes without its parents, and git names the one before it.
            let before = match c.parents.first() {
                Some(p) => p.clone(),
                None => format!("{}^", c.hash),
            };
            (before, c.hash.clone(), false, d.message)
        }
        What::Range { a, b, three } => (a.clone(), b.clone(), *three, String::new()),
    };
    let r = match (api.compare(chat, &a, &b, three), what) {
        (Err(_), What::Commit(c)) if c.parents.is_empty() => api.compare(chat, EMPTY_TREE, &b, false)?,
        (r, _) => r?,
    };
    let patches: HashMap<String, String> = split_diff(&r.diff).into_iter().collect();
    let from = r.from.clone().unwrap_or(a);
    let files = r.files.iter().enumerate().map(|(i, f)| {
        let lines = if b != WORKTREE {
            Lines::Patch(patches.get(&f.path).cloned().unwrap_or_default())
        } else if i < MOST_READ {
            let old = if f.new {
                Ok(String::new())
            } else {
                text_at(api, chat, &from, &f.path)
            };
            // One that is gone from disk has no text there.
            let new = text_at(api, chat, WORKTREE, &f.path).unwrap_or_default();
            old.map_or(Lines::Unread, |old| Lines::Texts(old, new))
        } else {
            Lines::Unread
        };
        Raw {
            path: f.path.clone(),
            add: f.additions,
            del: f.deletions,
            lines,
        }
    });
    Ok(Read {
        message,
        files: files.collect(),
        to: r.to.or((b != WORKTREE).then_some(b)),
    })
}

// The file's text on one side; empty where it does not exist.
fn text_at(api: &Api, chat: &str, rev: &str, path: &str) -> NetResult<String> {
    if rev == WORKTREE {
        let f = api.read_file(chat, path)?;
        return Ok(if f.binary { "Binary file".into() } else { f.content });
    }
    let f = api.rev_file(chat, rev, path)?;
    Ok(if f.binary { "Binary file".into() } else { f.content })
}

// The message without its title, which git ends at the first empty line.
fn rest_of(message: &str) -> &str {
    message.split_once("\n\n").map_or("", |(_, rest)| rest.trim())
}

// A full hash as its first seven letters; a branch or tag as it is.
pub(super) fn shown_ref(r: &str) -> &str {
    if r == EMPTY_TREE {
        return "nothing";
    }
    let hash = r.len() == 40 && r.bytes().all(|b| b.is_ascii_hexdigit());
    if hash { &r[..7] } else { r }
}

impl Shown {
    // Its name in the path.
    pub(super) fn heading(&self) -> String {
        match &self.what {
            What::Commit(c) => c.subject.clone(),
            What::Range { a, b, .. } => {
                let b = if b == WORKTREE {
                    "the files on disk"
                } else {
                    shown_ref(b)
                };
                format!("{} and {b}", shown_ref(a))
            }
        }
    }

    pub(super) fn sums(&self) -> (usize, usize) {
        let files = &self.cards.files;
        (files.iter().map(|f| f.add).sum(), files.iter().map(|f| f.del).sum())
    }

    // What a chat reads of it.
    pub(super) fn page_text(&self, page: PageText) -> PageText {
        let page = match &self.what {
            What::Commit(c) => page
                .on(&c.subject)
                .fact("Commit", &c.hash)
                .fact("Message", &self.message),
            What::Range { a, b, .. } => page.on(&format!("{} to {}", shown_ref(a), shown_ref(b))),
        };
        page.list("Files", self.cards.files.iter().map(|f| f.path.clone()))
    }

    pub(super) fn bridge_state(&self) -> serde_json::Value {
        serde_json::json!({
            "commit": match &self.what { What::Commit(c) => Some(&c.subject), What::Range { .. } => None },
            "message": self.message,
            "files": self.cards.files.iter().map(|f| &f.path).collect::<Vec<_>>(),
            "failed": self.unread,
        })
    }
}

impl History {
    // Opens a commit or a range, at `first` or at its start.
    pub(super) fn show(&mut self, what: What, first: Option<String>, cx: &mut Context<Self>) {
        self.shown = Some(Shown {
            what,
            to: None,
            message: String::new(),
            cards: Cards::topped().picked(),
            loaded: false,
            first,
            unread: None,
        });
        self.load_shown(cx);
    }

    fn load_shown(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &mut self.shown else { return };
        s.unread = None;
        self.reads += 1;
        let (api, chat, what, asked) = (self.api.clone(), self.chat.clone(), s.what.clone(), self.reads);
        fetch(
            cx,
            move || read(&api, &chat, &what),
            move |h, r, cx| {
                let shape = h.shape;
                let Some(s) = h.shown.as_mut().filter(|_| h.reads == asked) else {
                    return;
                };
                match r {
                    Ok(r) => {
                        s.message = r.message;
                        s.to = r.to;
                        s.loaded = true;
                        s.cards.files = r.files.into_iter().map(Raw::draw).collect();
                        s.cards.shape = shape;
                        s.cards.lay_out(|_, _| vec![], |_| vec![]);
                        let first = s.first.take();
                        if let Some(at) = first.and_then(|p| s.cards.files.iter().position(|f| f.path == p)) {
                            s.cards.show_file(at);
                        }
                    }
                    Err(e) => s.unread = Some(e.to_string()),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    // Unified or side by side, and with or without changes in spaces.
    pub(super) fn reshape(&mut self, cx: &mut Context<Self>) {
        let shape = self.shape;
        if let Some(s) = &mut self.shown {
            s.cards.shape = shape;
            s.cards.lay_out(|_, _| vec![], |_| vec![]);
        }
        cx.notify();
    }

    pub(super) fn step_file(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(s) = &self.shown else { return };
        let at = s.cards.list.logical_scroll_top().item_ix;
        // From what stands over the files down is the first one.
        let to = if at == 0 && by > 0 {
            s.cards.first()
        } else {
            s.cards.beside(s.cards.at(), by)
        };
        match to {
            Some(to) => s.cards.show_file(to),
            None if by < 0 => s.cards.list.scroll_to(ListOffset::default()),
            None => {}
        }
        cx.notify();
    }

    pub(super) fn read_on(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(s) = &self.shown {
            s.cards.page(down);
        }
        cx.notify();
    }

    // Shows other files of it, or folds some.
    fn sifting(&self, cx: &Context<Self>) -> Sifting {
        let me = cx.weak_entity();
        Rc::new(move |sifts, cx| {
            let _ = me.update(cx, |h, cx| {
                if let Some(s) = &mut h.shown {
                    s.cards.sift(sifts);
                    s.cards.lay_out(|_, _| vec![], |_| vec![]);
                }
                cx.notify();
            });
        })
    }

    // How many files there are, with what picks some of them. One file needs none of it.
    fn files_el(&self, s: &Shown, c: &Colors, cx: &Context<Self>) -> Div {
        let (paths, act) = (s.cards.paths(), self.sifting(cx));
        let sift = &s.cards.sift;
        let line = sift.line("commit-sift", &paths, &act);
        if paths.len() < 2 && line.is_none() {
            return div();
        }
        div()
            .px(tokens::SPACE_16)
            .pb(tokens::SPACE_8)
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(tokens::H_CONTROL)
                    .gap(tokens::SPACE_4)
                    .text_size(tokens::TEXT_SMALL)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_muted)
                    .child(sift.count_text(&paths))
                    .children(sift.button("commit-langs", &paths, &act)),
            )
            .children(line)
    }

    fn open_gap(&mut self, f: usize, gap: &Gap, cx: &mut Context<Self>) {
        let Some(s) = &mut self.shown else { return };
        s.cards.open_gap(f, gap);
        if s.cards.is_whole(f) {
            s.cards.lay_out(|_, _| vec![], |_| vec![]);
            return cx.notify();
        }
        let Some(rev) = s.to.clone() else { return };
        let (api, chat, asked, path) = (
            self.api.clone(),
            self.chat.clone(),
            self.reads,
            s.cards.files[f].path.clone(),
        );
        let read = path.clone();
        fetch(
            cx,
            move || text_at(&api, &chat, &rev, &read),
            move |h, got, cx| {
                let Some(s) = h.shown.as_mut().filter(|_| h.reads == asked) else {
                    return;
                };
                if let (Ok(text), Some(file)) = (got, s.cards.files.iter_mut().find(|f| f.path == path)) {
                    file.fill(&text);
                    s.cards.lay_out(|_, _| vec![], |_| vec![]);
                }
                cx.notify();
            },
        );
    }

    // The title, who made it and when, and its message.
    fn top_el(&self, s: &Shown, c: &Colors) -> Div {
        let What::Commit(commit) = &s.what else {
            return div().h(tokens::SPACE_12);
        };
        let rest = rest_of(&s.message);
        let mono = |text: String| {
            div()
                .font_family(tokens::FONT_CODE)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(text)
        };
        let dot = || div().text_color(c.fg_muted).child("·");
        let text = div()
            .w_full()
            .max_w(TEXT_W)
            .px(tokens::SPACE_24)
            .pt(tokens::SPACE_24)
            .pb(tokens::SPACE_24)
            .child(
                div()
                    .text_size(tokens::TEXT_PAGE_TITLE)
                    .line_height(tokens::LINE_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg_strong)
                    .child(commit.subject.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_6)
                    .pt(tokens::SPACE_8)
                    .text_size(tokens::TEXT_SMALL)
                    .child(Avatar::new(commit.author.clone()).small())
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg)
                            .child(commit.author.clone()),
                    )
                    .child(dot())
                    .child(mono(shown_ref(&commit.hash).to_owned()))
                    .child(dot())
                    .child(div().text_color(c.fg_muted).child(stamp(commit.at as i64, now_ms()))),
            )
            .when(!rest.is_empty(), |d| {
                d.child(
                    div()
                        .pt(tokens::SPACE_24)
                        .text_size(tokens::TEXT_READING)
                        .line_height(tokens::LINE_READING)
                        .text_color(c.fg)
                        .child(rest.to_owned()),
                )
            });
        div().w_full().flex().justify_center().child(text)
    }

    fn file_menu(&self, path: &str, cx: &Context<Self>) -> Vec<Entry> {
        let (me, open, copied) = (cx.weak_entity(), path.to_owned(), path.to_owned());
        let shown = self.shown.as_ref();
        let mut out = shown.map_or(vec![], |s| {
            s.cards.sift.entries(path, &s.cards.paths(), &self.sifting(cx))
        });
        out.extend([
            Entry::new("Open the file", "file", move |_, cx| {
                let path = open.clone();
                let _ = me.update(cx, |_, cx| cx.emit(OpenFile { path, line: None }));
            })
            .apart(),
            Entry::new("Copy path", "copy", move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
            }),
        ]);
        out
    }

    fn card_item(&self, at: usize, cx: &Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let Some(s) = &self.shown else {
            return div().into_any_element();
        };
        let Some(item) = s.cards.items.get(at) else {
            return div().into_any_element();
        };
        let says = |text: String| {
            div()
                .p(tokens::SPACE_16)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .child(text)
                .into_any_element()
        };
        let inside = match item {
            CardItem::Top => {
                let top = div().child(self.top_el(s, &c)).child(self.files_el(s, &c, cx));
                return top.into_any_element();
            }
            CardItem::Head(f) | CardItem::Folded(f) => {
                let file = &s.cards.files[*f];
                card_head(&file.path, file.add, file.del, &c)
                    .child(s.cards.sift.arrow(("commit-fold", *f), &file.path, &self.sifting(cx)))
                    .child(menu::more_small(("commit-file", *f), self.file_menu(&file.path, cx)))
                    .into_any_element()
            }
            CardItem::Line(f, i) => s.cards.line(at, *f, *i, cx).into_any_element(),
            CardItem::Pair(f, l, r) => s.cards.pair(at, *f, *l, *r, cx).into_any_element(),
            CardItem::Gap(f, gap) => {
                let (f, shown) = (*f, gap.clone());
                gap_el(("commit-gap", at), gap, &c)
                    .on_click(cx.listener(move |h, _, _, cx| h.open_gap(f, &shown, cx)))
                    .into_any_element()
            }
            CardItem::Bare(_) => says("This file has no lines to show".into()),
            CardItem::Cut(f) => says(s.cards.files[*f].cut.clone().unwrap_or_default()),
            CardItem::Own(..) | CardItem::End(_) => div().into_any_element(),
        };
        let framed = framed(item, inside, &c);
        div().px(tokens::SPACE_16).child(framed).into_any_element()
    }

    pub(super) fn shown_el(&self, s: &Shown, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        if let Some(why) = &s.unread {
            let what = match &s.what {
                What::Commit(_) => "load the commit".to_owned(),
                What::Range { a, b, .. } => format!("compare {} with {}", shown_ref(a), shown_ref(b)),
            };
            let retry =
                kit::button("shown-retry", "Try again", &c).on_click(cx.listener(|h, _, _, cx| h.load_shown(cx)));
            let line = crate::theme::failed(cx, format!("Could not {what}: {why}"), Some(retry), &c);
            return div().p(tokens::SPACE_16).child(line);
        }
        if !s.loaded {
            let loading = kit::loading(("shown-loading", self.reads as usize), 3);
            return div()
                .child(self.top_el(s, &c))
                .child(div().px(tokens::SPACE_16).child(loading));
        }
        if s.cards.files.is_empty() {
            return div().child(self.top_el(s, &c)).child(
                div()
                    .px(tokens::SPACE_24)
                    .text_color(c.fg_muted)
                    .text_center()
                    .child("No files changed in this folder"),
            );
        }
        let rows = list(
            s.cards.list.clone(),
            cx.processor(|h: &mut Self, at: usize, _, cx| h.card_item(at, cx)),
        );
        div().size_full().child(s.cards.over(rows.size_full()))
    }
}
