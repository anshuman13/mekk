// The box at the top, which says what comes next, with its buttons and what stands under them.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::Changes;
use super::rules;
use super::step::{self, Also, Does, Shows, Step};
use super::view::boxed;
use crate::net::GitNext;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::press::found;
use crate::theme::{Colors, kit, tokens};
use crate::time::now_ms;

const TAIL_MAX: f32 = 220.;

// The key that does the same.
fn tip(does: Does) -> Option<&'static str> {
    match does {
        Does::Push => Some("Push (P)"),
        Does::Finish => Some("Go on (⌘Enter)"),
        Does::Abort => Some("Take it back (A)"),
        _ => None,
    }
}

// Where the text under a title starts.
const UNDER: Pixels = px(24.);

// The mark of what is so now.
fn sign(s: &Step, push: &str, c: &Colors) -> (&'static str, Hsla) {
    let failed = matches!(s.shows, Shows::Tail | Shows::Torn);
    match push {
        _ if failed => ("mark-failed", c.err),
        "running" => ("mark-half", c.mark_going),
        "behind" | "offline" => ("mark-failed", c.err),
        _ if matches!(s.shows, Shows::Commits) => ("git-commit", c.fg_muted),
        "done" => ("pass-filled", c.ok),
        _ => ("git-branch", c.fg_muted),
    }
}

fn title_line(mark: &str, color: Hsla, title: String, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .child(kit::icon(mark, tokens::ICON_ROW, color).flex_none())
        .child(
            div()
                .min_w_0()
                .text_size(tokens::TEXT_SMALL)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(title),
        )
}

impl Changes {
    pub(super) fn step_box(&self, s: &Step, c: &Colors, cx: &mut Context<Self>) -> Div {
        let next = self.next.as_ref();
        let outside = self
            .status
            .as_ref()
            .and_then(|s| rules::outside_text(&s.outside.conflicts));
        let idle = self.busy.is_none();
        let button = |id: &'static str, (label, does): step::Press| {
            let b = Button::new(id, label)
                .round()
                .disabled(!idle)
                .on_click(cx.listener(move |ch, _, window, cx| ch.act(does, window, cx)));
            match tip(does) {
                Some(tip) => b.tip(tip),
                None => b,
            }
        };
        let main = s.main.map(|p| button("scm-main", p).primary());
        // What runs is only stopped, so its button is no quiet one.
        let second = s.second.map(|p| {
            let b = button("scm-second", p);
            if s.main.is_some() { b.quiet() } else { b }
        });
        let signs = s.main.is_some_and(|p| p.1 == Does::SignIn);
        let steps = signs.then(|| self.signing(c, cx)).flatten();
        let buttons = steps.is_none() && (main.is_some() || second.is_some());
        let small = |text: String| div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted).child(text);
        let push = next.and_then(|n| n.push.as_ref());
        let (mark, color) = sign(s, push.map_or("", |p| p.state.as_str()), c);
        boxed(c)
            .gap(tokens::SPACE_4)
            .p(tokens::SPACE_12)
            .child(title_line(mark, color, s.title.clone(), c))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_4)
                    .pl(UNDER)
                    .children(s.under.clone().map(small))
                    .children(match s.shows {
                        Shows::Line => push.and_then(|p| p.line.clone()).map(|l| small(l).truncate()),
                        Shows::Torn => outside.map(small),
                        _ => None,
                    })
                    .children(steps)
                    .children(match s.shows {
                        Shows::Tail => push.and_then(|p| p.tail.clone()).map(|t| self.tail(t, c)),
                        _ => None,
                    }),
            )
            .when(buttons, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_end()
                        .pt(tokens::SPACE_4)
                        .gap(tokens::SPACE_4)
                        .children(second)
                        .children(main),
                )
            })
    }

    // The box of a merge whose places are chosen on the page.
    pub(super) fn clash_box(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = self.places.state.as_ref();
        let (ours, theirs) = state.map_or(("", ""), |s| (&s.ours, &s.theirs));
        let n = state.map_or(0, |s| s.files.len() + s.outside);
        let files = match n {
            0 => "All files are solved.".to_owned(),
            1 => "1 file has the same lines changed twice.".to_owned(),
            n => format!("{n} files have the same lines changed twice."),
        };
        let outside = self.status.as_ref();
        let outside = outside.and_then(|s| rules::outside_text(&s.outside.conflicts));
        let idle = self.busy.is_none();
        let me = cx.weak_entity();
        let stop = Entry::new("Stop the merge", "close", move |_, cx| {
            let _ = me.update(cx, |ch, cx| ch.ask_abort(cx));
        })
        .note("A")
        .disabled(!idle);
        let done = self.all_chosen();
        let act = |id: &'static str, label: &'static str, does: Does| {
            Button::new(id, label)
                .round()
                .on_click(cx.listener(move |ch, _, window, cx| ch.act(does, window, cx)))
        };
        let solve = act("scm-solve", "Solve in the session", Does::Solve)
            .quiet()
            .disabled(!idle || n == 0);
        let finish = act("scm-finish", "Finish the merge", Does::Finish)
            .tip("Finish the merge (⌘Enter)")
            .disabled(!idle || !done);
        let finish = if done { finish.primary() } else { finish };
        let small = |text: String| div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted).child(text);
        boxed(c)
            .gap(tokens::SPACE_4)
            .p(tokens::SPACE_12)
            .child(title_line("mark-failed", c.err, "Stopped on a conflict".into(), c))
            .child(
                div()
                    .pl(UNDER)
                    .child(small(format!("Getting the newest from {theirs} into {ours}. {files}")))
                    .children(outside.map(small)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_4)
                    .pt(tokens::SPACE_4)
                    .child(menu::more("scm-clash-more", vec![stop]))
                    .child(div().flex_1())
                    .child(solve)
                    .child(found("scm-finish", finish)),
            )
    }

    // The last lines a check or git printed. It opens at the end, where they say why.
    fn tail(&self, text: String, c: &Colors) -> Div {
        let copy = text.clone();
        div()
            .relative()
            .rounded(tokens::R_CARD)
            .border_1()
            .border_color(c.border_card)
            .child(
                div()
                    .id("scm-tail")
                    .max_h(px(TAIL_MAX))
                    .overflow_y_scroll()
                    .track_scroll(&self.tail_scroll)
                    .restrict_scroll_to_axis()
                    .p(tokens::SPACE_8)
                    .pr(tokens::SPACE_24)
                    .font_family(tokens::FONT_CODE)
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(c.fg)
                    .child(text),
            )
            .child(
                div().absolute().top(tokens::SPACE_2).right(tokens::SPACE_2).child(
                    kit::icon_button("scm-tail-copy", "Copy", "copy", c)
                        .size(tokens::H_TREE)
                        .tip("Copy")
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                        }),
                ),
            )
    }

    // The commits that are not pushed. A press shows one in the history.
    pub(super) fn commits(&self, next: &GitNext, c: &Colors, cx: &mut Context<Self>) -> Div {
        let now = now_ms();
        let more = next.unpushed.saturating_sub(next.commits.len());
        let row = |(n, commit): (usize, &crate::net::UnpushedCommit)| {
            let shown = commit.clone();
            div()
                .id(("scm-unpushed", n))
                .flex()
                .flex_col()
                .px(tokens::SPACE_8)
                .py(tokens::SPACE_4)
                .rounded(tokens::R_ROW)
                .cursor_pointer()
                .hover(|d| d.bg(c.list_hover))
                .child(div().truncate().text_color(c.fg).child(commit.subject.clone()))
                .child(
                    div()
                        .truncate()
                        .text_size(tokens::TEXT_SMALL)
                        .text_color(c.fg_muted)
                        .child(step::commit_line(commit, now)),
                )
                .on_click(cx.listener(move |ch, _, _, cx| ch.show_commit(&shown, cx)))
        };
        div()
            .flex()
            .flex_none()
            .flex_col()
            .children(next.commits.iter().enumerate().map(row))
            .when(more > 0, |d| {
                d.child(
                    div()
                        .px(tokens::SPACE_8)
                        .text_size(tokens::TEXT_SMALL)
                        .text_color(c.fg_muted)
                        .child(format!("And {more} more")),
                )
            })
    }

    // The quiet line with its button, while the filled one is Commit. A sign-in has its steps under it.
    pub(super) fn also_line(&self, also: Also, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (label, does) = also.press;
        let steps = (does == Does::SignIn).then(|| self.signing(c, cx)).flatten();
        let button = Button::new("scm-also", label)
            .quiet()
            .disabled(self.busy.is_some())
            .on_click(cx.listener(move |ch, _, window, cx| ch.act(does, window, cx)));
        let button = match tip(does) {
            Some(tip) => button.tip(tip),
            None => button,
        };
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(tokens::SPACE_4)
            .px(tokens::SPACE_4)
            .pb(tokens::SPACE_8)
            .text_size(tokens::TEXT_SMALL)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_8)
                    .child(div().flex_1().min_w_0().text_color(c.fg).child(also.title))
                    .children(steps.is_none().then_some(button)),
            )
            .children(steps)
    }
}
