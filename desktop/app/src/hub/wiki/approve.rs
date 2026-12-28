// What waits for a yes: the list at the left and one fact beside it, with what was said, what it takes the place of, and
// Approve, Edit and No. An answer stands in its place with Next and Undo. The keys A, R and S decide too.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::Button;

use super::acts::{REASONS, entry, said_line, why};
use super::claims::state;
use super::forms::Form;
use super::rules::{self, page_of, page_title};
use super::{Approve, Reject, Skip, View, Wiki};
use crate::format::plural;
use crate::hub::look;
use crate::hub::pair::{did, foot, pair, pick, pill_menu, quiet, quote};
use crate::hub::rows::key;
use crate::pane;
use crate::theme::dialog::Dialog;
use crate::theme::menu;
use crate::theme::press::{filled, pill, press};
use crate::theme::{Theme, dialog, tokens};

// What was decided on one fact.
#[derive(Clone)]
pub struct Answered {
    pub fact: Row,
    pub yes: bool,
}

// Several facts to decide on at once, once it was confirmed.
#[derive(Clone)]
pub struct Question {
    pub yes: bool,
    pub list: Vec<Row>,
    pub pages: usize,
}

const WAITING: &str = "Wait for your yes";

impl Wiki {
    fn review_list(&self, cx: &App) -> Rc<rules::ReviewList> {
        self.review.get(self.hub.read(cx).rev, || {
            rules::review_list(self.rows("pages", cx), self.rows("facts", cx))
        })
    }

    // The keys of what waits, from the top.
    pub fn review_order(&self, cx: &App) -> Vec<String> {
        let list = self.review_list(cx);
        list.sections.iter().flat_map(|s| s.claims.iter().map(key)).collect()
    }

    // The fact the keys act on: the first one until another is chosen, or when that one is gone.
    pub fn review_focus(&self, order: &[String]) -> Option<String> {
        let at = self.review_at.as_ref().filter(|k| order.contains(k));
        at.or(order.first()).cloned()
    }

    // The fact that follows those that are decided now.
    pub fn after(&self, gone: &[Row], cx: &App) -> Option<String> {
        if self.view != View::Review {
            return None;
        }
        let order = self.review_order(cx);
        let at = gone.first().map(key).or_else(|| self.review_focus(&order))?;
        let gone: Vec<String> = gone.iter().map(key).collect();
        rules::next_claim(&order, &at, &gone)
    }

    // The answer stays in the place of the fact until Next.
    pub fn show_answer(&mut self, fact: Row, yes: bool, next: Option<String>, cx: &mut Context<Self>) {
        if self.view == View::Review {
            self.answered = Some(Answered { fact, yes });
            self.review_at = next;
            self.list.ask();
        }
        cx.notify();
    }

    // The press before this one just decided on a fact, so this one was not meant for what stands there now.
    fn early(&self, cx: &Context<Self>) -> bool {
        let early = self.rest.now(cx);
        if !early {
            self.rest.start(cx);
        }
        early
    }

    pub fn decide(&mut self, list: &[Row], approve: bool, reason: Option<&str>, cx: &mut Context<Self>) {
        if self.away(cx) || self.early(cx) {
            return;
        }
        let next = self.after(list, cx);
        self.act(cx, |d, cx| {
            if approve {
                d.approve(list, cx);
            } else {
                d.reject(list, reason, cx);
            }
        });
        match list {
            [one] => self.show_answer(one.clone(), approve, next, cx),
            _ => self.review_at = next,
        }
    }

    fn replace_similar(&mut self, f: &Row, old: &Row, cx: &mut Context<Self>) {
        if self.away(cx) || self.early(cx) {
            return;
        }
        let next = self.after(std::slice::from_ref(f), cx);
        self.act(cx, |d, cx| d.replace(f, old, cx));
        self.show_answer(f.clone(), true, next, cx);
    }

    // What the fact takes the place of, or what it is like, with the words for that.
    pub fn in_place_of(&self, f: &Row, cx: &App) -> Option<(&'static str, Row)> {
        let old = rules::replaced_claim(f, self.rows("facts", cx)).cloned();
        old.map(|old| ("In place of", old))
            .or_else(|| Some(("Similar to", self.desk.similar(cx).get(&key(f))?.clone())))
    }

    pub fn next(&mut self, cx: &mut Context<Self>) {
        self.answered = None;
        self.desk.note.clear();
        self.list.ask();
        cx.notify();
    }

    // A key over an answer only goes on, so nothing is decided that was not seen.
    fn decide_shown(&mut self, approve: bool, cx: &mut Context<Self>) {
        if self.answered.is_some() {
            return self.next(cx);
        }
        let at = self.review_focus(&self.review_order(cx));
        if let Some(f) = at.and_then(|k| self.desk.find(&k, cx)) {
            self.decide(std::slice::from_ref(&f), approve, None, cx);
        }
    }

    pub fn approve_key(&mut self, _: &Approve, _: &mut Window, cx: &mut Context<Self>) {
        self.decide_shown(true, cx);
    }

    pub fn reject_key(&mut self, _: &Reject, _: &mut Window, cx: &mut Context<Self>) {
        self.decide_shown(false, cx);
    }

    // Leaves the fact for later and goes on.
    pub fn skip_key(&mut self, _: &Skip, _: &mut Window, cx: &mut Context<Self>) {
        if self.answered.is_some() {
            return self.next(cx);
        }
        let order = self.review_order(cx);
        if let Some(at) = self.review_focus(&order) {
            let next = rules::next_claim(&order, &at, std::slice::from_ref(&at));
            self.review_at = next.or(Some(at));
            self.list.ask();
            cx.notify();
        }
    }

    pub fn open_from_review(&mut self, f: &Row, window: &mut Window, cx: &mut Context<Self>) {
        self.review_at = Some(key(f));
        self.open_claim(f, window, cx);
        self.from_review = true;
    }

    // Approves all, or what waits on the page of the fact that shows.
    fn review_menu(&self, list: &rules::ReviewList, at: Option<&str>, cx: &Context<Self>) -> Vec<menu::Entry> {
        let mut out = Vec::new();
        let all: Vec<Row> = list.sections.iter().flat_map(|s| s.claims.iter().cloned()).collect();
        if !self.away(cx) {
            let of = list
                .sections
                .iter()
                .find(|s| s.claims.iter().any(|f| Some(key(f).as_str()) == at));
            if let Some(s) = of.filter(|s| s.claims.len() > 1) {
                out.extend(self.all_entries(&s.claims, &s.title, cx));
            }
            if all.len() > 1 {
                let q = Question {
                    yes: true,
                    pages: list.sections.len(),
                    list: all,
                };
                let label = format!("Approve all {}", q.list.len());
                out.push(entry(label, "check-all", cx, move |w, _, cx| {
                    w.question = Some(q.clone());
                    cx.notify();
                }));
            }
        }
        out.push(
            entry("Facts that may be old", "history", cx, |w, window, cx| {
                w.show_old = true;
                w.go(View::Index, window, cx);
            })
            .apart(),
        );
        out
    }

    pub fn question_el(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let q = self.question.clone()?;
        let (n, pages) = (plural(q.list.len(), "fact"), plural(q.pages, "page"));
        let (title, label) = if q.yes {
            (format!("Approve {n} on {pages}?"), "Approve")
        } else {
            (format!("Say no to {n}?"), "No to all")
        };
        Some(dialog::dialog(
            "wiki-all",
            title,
            "",
            label,
            cx.listener(move |w, _, _, cx| {
                w.question = None;
                w.answered = None;
                w.decide(&q.list, q.yes, None, cx);
            }),
            cx.listener(|w, _, _, cx| {
                w.question = None;
                cx.notify();
            }),
        ))
    }

    fn answers_el(&self, f: &Row, similar: Option<Row>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let off = self.rest.now(cx) || self.away(cx);
        let no = REASONS.map(|(label, reason)| {
            let row = f.clone();
            entry(label, "", cx, move |w, _, cx| {
                w.decide(std::slice::from_ref(&row), false, reason, cx);
            })
        });
        let (yes, k) = (f.clone(), key(f));
        let approve = press(
            "review-approve",
            "Approve",
            filled,
            off,
            cx,
            move |w: &mut Self, _, cx| {
                w.decide(std::slice::from_ref(&yes), true, None, cx);
            },
        );
        let edit = press("review-edit", "Edit", pill, off, cx, move |w: &mut Self, window, cx| {
            w.start(Form::Approve(k.clone()), window, cx);
        });
        let replace = similar.map(|old| {
            let new = f.clone();
            press(
                "review-replace",
                "Replace it",
                pill,
                off,
                cx,
                move |w: &mut Self, _, cx| {
                    w.replace_similar(&new, &old, cx);
                },
            )
        });
        let mut buttons = vec![approve, edit];
        buttons.extend(replace);
        buttons.push(pill_menu("review-no", "No", off, no.into(), &c));
        let mut ways = self.ways(f, cx);
        let row = f.clone();
        ways.push(entry("Open the page", "book", cx, move |w, window, cx| {
            w.open_from_review(&row, window, cx);
        }));
        // One way there is a button of its own, several are a menu.
        let link = super::acts::said(f).into_iter().filter_map(|(_, way)| way).next();
        foot(buttons)
            .child(div().flex_1())
            .children(link.map(|way| {
                press(
                    "review-said",
                    "Open where it was said",
                    Button::quiet,
                    false,
                    cx,
                    move |_: &mut Self, _, cx| Self::go_way(&way, cx),
                )
            }))
            .child(menu::more("review-ways", ways))
    }

    // One fact beside the list, or the answer it got.
    fn one_el(&self, f: &Row, done: Option<bool>, more: bool, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let title = page_of(f).map_or_else(String::new, |id| {
            self.page(id, cx)
                .map_or_else(|| "Page not found".into(), |p| page_title(&p))
        });
        let mut column = look::column()
            .pt(tokens::SPACE_24)
            .child(look::title(text(f, "text").to_owned(), &c))
            .child(quiet(said_line(f), &c).pt(tokens::SPACE_4));
        if !why(f).is_empty() {
            column = column.child(quote(why(f), &c).mt(tokens::SPACE_16));
        }
        let old = if done.is_none() { self.in_place_of(f, cx) } else { None };
        if let Some((label, old)) = &old {
            column = column
                .child(look::sect(*label, "", &c))
                .child(look::prose(text(old, "text").to_owned(), &c).text_color(c.fg_muted));
        }
        let column = match done {
            Some(yes) => {
                let line = if yes {
                    "Every session knows this now"
                } else {
                    "Not in the Library"
                };
                let next =
                    more.then(|| press("review-next", "Next", pill, false, cx, |w: &mut Self, _, cx| w.next(cx)));
                let undo = press(
                    "review-undo",
                    "Undo",
                    Button::quiet,
                    false,
                    cx,
                    |w: &mut Self, _, cx| {
                        w.close_note(true, cx);
                    },
                );
                column
                    .child(did(line, yes, &c))
                    .child(foot(next.into_iter().chain([undo])))
            }
            None => {
                let similar = old.filter(|(label, _)| *label == "Similar to").map(|(_, old)| old);
                column.child(self.answers_el(f, similar, cx))
            }
        };
        look::page().child(look::head("file", title, &c)).child(
            div()
                .id("wiki-one")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(column),
        )
    }

    pub fn review_el(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let list = self.review_list(cx);
        let order = self.review_order(cx);
        let done = self.answered.clone();
        let at = self.review_focus(&order);
        let shown = done
            .as_ref()
            .map(|d| d.fact.clone())
            .or_else(|| at.as_ref().and_then(|k| self.desk.find(k, cx)));
        let folded = self.folded.contains(WAITING);
        let mut rows: Vec<AnyElement> = Vec::new();
        for s in list.sections.iter().filter(|_| !folded) {
            for f in &s.claims {
                let k = key(f);
                let on = done.is_none() && at.as_ref() == Some(&k);
                let to = k.clone();
                let el = pick(
                    SharedString::from(format!("review-{k}")),
                    text(f, "text").to_owned(),
                    Some(s.title.clone()),
                    on,
                    &c,
                )
                .on_click(cx.listener(move |w, _, _, cx| {
                    w.answered = None;
                    w.review_at = Some(to.clone());
                    cx.notify();
                }));
                rows.push(el.into_any_element());
            }
        }
        let bar = look::bar_row()
            .child(self.tabs_el(cx))
            .child(div().flex_1())
            .child(menu::more("review-more", self.review_menu(&list, at.as_deref(), cx)));
        let group = (!order.is_empty()).then(|| {
            pane::group("review-group", WAITING, None, !folded, rows, cx, |w: &mut Self, cx| {
                if !w.folded.remove(WAITING) {
                    w.folded.insert(WAITING.into());
                }
                cx.notify();
            })
        });
        let left = look::page()
            .child(look::head("book", "Library", &c))
            .child(bar)
            .children(look::not_synced(&self.hub, "This list", &c, cx))
            .child(
                div()
                    .id("review-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(group),
            );
        let right = match shown {
            Some(f) if done.is_some() || state(&f) == Some("proposed") => {
                self.one_el(&f, done.map(|d| d.yes), !order.is_empty(), cx)
            }
            _ if self.hub.read(cx).tables.contains_key("facts") => div().size_full().child(crate::theme::nothing(
                "Nothing to approve",
                "New facts come from your meetings and Slack",
                None,
                &c,
            )),
            _ => div(),
        };
        pair(left, right, self.room, &c).into_any_element()
    }
}
