// The properties at the side of the Overview: its state, who reviews it, the checks, the branch and the files.
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Button, SearchMenu};

use super::diff::name;
use super::list::mark;
use super::one::{Asks, Loaded};
use super::{OpenChat, Pulls, github};
use crate::diff::counts;
use crate::ops::data::{CheckState, PersonState, PrCheck, PullStep};
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, kit, tokens};

pub(in crate::ops) const SIDE_W: Pixels = px(284.);
const ROW_H: Pixels = px(30.);
const BAR_W: Pixels = px(64.);
// With more files than this the rest are on Diff.
const MOST_FILES: usize = 12;

pub(in crate::ops) fn check_mark(state: CheckState, c: &Colors) -> (&'static str, Hsla) {
    match state {
        CheckState::Success => ("pass-filled", c.ok),
        CheckState::Failure => ("mark-failed", c.err),
        CheckState::Pending => ("mark-half", c.mark_going),
        CheckState::None => ("mark-empty", c.fg_muted),
    }
}

pub(in crate::ops) fn row(
    id: impl Into<ElementId>,
    (icon, color): (&'static str, Hsla),
    label: impl Into<SharedString>,
    c: &Colors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .h(ROW_H)
        .px(tokens::SPACE_6)
        .rounded(tokens::SPACE_6)
        .child(kit::icon(icon, tokens::ICON_ROW, color).flex_none())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg)
                .child(kit::cut(label)),
        )
}

pub(in crate::ops) fn value(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex_none()
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(text.into())
}

pub(in crate::ops) fn group(label: &'static str, rows: Vec<AnyElement>, c: &Colors) -> Div {
    div()
        .pb(tokens::SPACE_24)
        .child(
            div()
                .h(ROW_H)
                .flex()
                .items_center()
                .px(tokens::SPACE_6)
                .text_color(c.fg_muted)
                .child(label),
        )
        .children(rows)
}

// One part for each check, in the order of the results.
fn bar(checks: &[PrCheck], c: &Colors) -> Div {
    let part = |k: &PrCheck| {
        let color = match k.state {
            CheckState::Success => c.ok,
            CheckState::Failure => c.err,
            _ => c.control,
        };
        div().flex_1().h_full().rounded(tokens::LINE).bg(color)
    };
    let shown = checks.len().min(12);
    div()
        .flex()
        .flex_none()
        .gap(tokens::SPACE_2)
        .w(BAR_W)
        .h(tokens::SPACE_4)
        .children(checks[..shown].iter().map(part))
}

impl Pulls {
    fn people_rows(&self, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let person = |(i, p): (usize, &crate::ops::data::PullPerson)| {
            let (mark, color) = match p.state {
                PersonState::Waiting => (("mark-half", c.mark_going), c.fg_muted),
                PersonState::Approved => (("pass-filled", c.ok), c.fg_muted),
                PersonState::Changes => (("mark-failed", c.err), c.err),
                PersonState::Commented => (("comment", c.fg_muted), c.fg_muted),
            };
            let label = if p.you { "You".to_owned() } else { p.name.clone() };
            row(("pull-person", i), mark, label, c)
                .child(value(p.text.clone(), color))
                .into_any_element()
        };
        let mut out: Vec<AnyElement> = d.detail.people.iter().enumerate().map(person).collect();
        if let Some(text) = self.agent_text() {
            let chat = self
                .one
                .review
                .rows
                .agent
                .as_ref()
                .map(|a| a.chat.clone())
                .unwrap_or_default();
            let hover = c.background_row_hover;
            let el = row("pull-agent", ("sparkle", c.fg_muted), "Agent", c)
                .child(value(text, c.fg_muted))
                .when(!chat.is_empty(), |d| {
                    d.cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenChat(chat.clone()))))
                });
            out.push(el.into_any_element());
        }
        if self.one.is_open() {
            let ask = div().flex().items_center().h(ROW_H).ml(-tokens::SPACE_6);
            out.push(ask.child(self.ask_row(d, cx)).into_any_element());
        }
        out
    }

    // Asks one more person, or the agent.
    fn ask_row(&self, d: &Loaded, cx: &Context<Self>) -> impl IntoElement + use<> {
        let me = cx.weak_entity();
        let known = |name: &String| *name == d.detail.author || d.detail.people.iter().any(|p| p.name == *name);
        let people = self.one.people.iter().flatten().filter(|p| !known(p));
        let mut entries: Vec<Entry> = people
            .map(|name| {
                let (me, who) = (me.clone(), name.clone());
                Entry::new(name.clone(), "person", move |_, cx| {
                    let body = json!({ "name": who });
                    let _ = me.update(cx, |p, cx| {
                        p.act("ask-for", body, |p, got, _| p.one.refused = got.err(), cx)
                    });
                })
            })
            .collect();
        let agent = me.clone();
        entries.push(Entry::new("Agent", "sparkle", move |_, cx| {
            let _ = agent.update(cx, |p, cx| p.ask_agent(cx));
        }));
        let button = Button::new("pull-ask", "Ask for a review").icon("add").quiet();
        SearchMenu::new("pull-ask-menu", button, entries)
            .placeholder("Ask for a review...")
            .on_open_change(move |open, _, cx| {
                if *open {
                    let _ = me.update(cx, |p, cx| p.read_people(cx));
                }
            })
    }

    fn read_people(&mut self, cx: &mut Context<Self>) {
        let (Some((at, era)), None) = (self.about(), &self.one.people) else {
            return;
        };
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.gh_people(&at.dir) }).await;
            let _ = this.update(cx, |p, cx| {
                if p.one.era == era {
                    match got {
                        Ok(people) => p.one.people = Some(people),
                        Err(e) => p.one.refused = Some(format!("The people could not be loaded: {e}")),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // The log of a check, a session that repairs it, and running it again.
    fn check_menu(&self, k: &PrCheck, d: &Loaded, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.weak_entity();
        let url = github::web_url(&k.url, format!("{}/checks", d.detail.url));
        let mut out = vec![Entry::new("Open the log", "link-external", move |_, cx| {
            cx.open_url(&url)
        })];
        if !self.one.is_open() {
            return out;
        }
        if k.state == CheckState::Failure {
            let me = me.clone();
            let fix = Entry::new("Fix in a session", "comment", move |_, cx| {
                let _ = me.update(cx, |p, cx| p.start(Asks::Fix, cx));
            });
            out.push(fix.disabled(self.one.starting.is_some()));
        }
        let url = k.url.clone();
        let again = Entry::new("Run again", "refresh", move |_, cx| {
            let body = json!({ "url": url });
            let _ = me.update(cx, |p, cx| {
                p.act("rerun", body, |p, got, _| p.one.refused = got.err(), cx)
            });
        });
        out.push(again.disabled(k.state == CheckState::Pending || self.one.sending));
        out
    }

    fn change_rows(&self, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![];
        let hover = c.background_row_hover;
        if !d.checks.is_empty() {
            let has = |state| d.checks.iter().any(|k| k.state == state);
            let all = if has(CheckState::Failure) {
                CheckState::Failure
            } else if has(CheckState::Pending) {
                CheckState::Pending
            } else {
                CheckState::Success
            };
            let open = self.one.checks.unwrap_or(all == CheckState::Failure);
            let head = row("pull-checks", check_mark(all, c), "Checks", c)
                .debug_selector(|| "pull-checks".into())
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .child(bar(&d.checks, c))
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.one.checks = Some(!open);
                    cx.notify();
                }));
            out.push(kit::stop(head, c, cx).into_any_element());
            let checks = d.checks.iter().filter(|_| open).enumerate();
            out.extend(checks.map(|(i, k)| {
                let failed = k.state == CheckState::Failure;
                let line = row(("pull-check", i), check_mark(k.state, c), k.name.clone(), c)
                    .ml(tokens::SPACE_24)
                    .child(value(
                        github::check_word(k.state),
                        if failed { c.err } else { c.fg_muted },
                    ))
                    .child(menu::more_small(("pull-check-more", i), self.check_menu(k, d, cx)));
                line.into_any_element()
            }));
        }
        let (branch, text, color) = match d.detail.stand.step {
            PullStep::Merged | PullStep::Closed => {
                let gone = self.one.merged.as_ref().is_some_and(|m| m.removed)
                    || d.detail.moments.iter().any(|m| m.text.contains("removed the branch"));
                (
                    ("git-branch", c.fg_muted),
                    if gone { "Removed" } else { "" },
                    c.fg_muted,
                )
            }
            _ if d.detail.conflicts => (("mark-failed", c.err), "Conflicts", c.err),
            _ => (("pass-filled", c.ok), "No conflicts", c.fg_muted),
        };
        out.push(
            row("pull-branch", branch, "Branch", c)
                .child(value(text, color))
                .into_any_element(),
        );
        out
    }

    fn file_rows(&self, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let files = &d.detail.files;
        let hover = c.background_row_hover;
        let mut out: Vec<AnyElement> = files
            .iter()
            .take(MOST_FILES)
            .enumerate()
            .map(|(i, f)| {
                let path = f.path.clone();
                let color = if self.one.is_read(&f.path) { c.fg_muted } else { c.fg };
                let el = row(("pull-file", i), ("file", c.fg_muted), name(&f.path).to_owned(), c)
                    .debug_selector(move || format!("pull-file-{i}"))
                    .text_color(color)
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(counts(f.additions as usize, f.deletions as usize, c).text_size(tokens::TEXT_META))
                    .on_click(cx.listener(move |p, _, window, cx| p.show_file(&path, None, window, cx)));
                kit::stop(el, c, cx).into_any_element()
            })
            .collect();
        if files.len() > MOST_FILES {
            let more = format!("{} more", files.len() - MOST_FILES);
            let first = files[MOST_FILES].path.clone();
            let el = row("pull-files-more", ("ellipsis", c.fg_muted), more, c)
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .on_click(cx.listener(move |p, _, window, cx| p.show_file(&first, None, window, cx)));
            out.push(kit::stop(el, c, cx).into_any_element());
        }
        out
    }

    pub(super) fn side_el(&self, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Div {
        let word = match d.detail.state.as_str() {
            "MERGED" => "Merged",
            "CLOSED" => "Closed",
            _ if d.detail.draft => "Draft",
            _ => "Open",
        };
        let state = row("pull-state", mark(Some(&d.detail.state), c), word, c).into_any_element();
        div()
            .flex_none()
            .w(SIDE_W)
            .text_size(tokens::TEXT_SMALL)
            .child(group("Status", vec![state], c))
            .child(group("Reviewers", self.people_rows(d, c, cx), c))
            .child(group("Changes", self.change_rows(d, c, cx), c))
            .child(group("Files changed", self.file_rows(d, c, cx), c))
    }
}
