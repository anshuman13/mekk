// The box at the top, which says what comes next, with its buttons and what stands under them.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::Changes;
use super::rules;
use super::step::{self, Also, Does, Shows, Step};
use crate::net::GitNext;
use crate::theme::kit::Tip as _;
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
                .disabled(!idle)
                .on_click(cx.listener(move |ch, _, window, cx| ch.act(does, window, cx)));
            match tip(does) {
                Some(tip) => b.tip(tip),
                None => b,
            }
        };
        let main = s.main.map(|p| button("scm-main", p).primary());
        let second = s.second.map(|p| button("scm-second", p));
        let signs = s.main.is_some_and(|p| p.1 == Does::SignIn);
        let steps = signs.then(|| self.signing(c, cx)).flatten();
        let buttons = steps.is_none() && (main.is_some() || second.is_some());
        let small = |text: String| div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted).child(text);
        let push = next.and_then(|n| n.push.as_ref());
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(tokens::SPACE_8)
            .px(tokens::SPACE_12)
            .pt(tokens::SPACE_4)
            .pb(tokens::SPACE_8)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_2)
                    .child(
                        div()
                            .text_size(tokens::TEXT_TITLE)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg_strong)
                            .child(s.title.clone()),
                    )
                    .children(s.under.clone().map(small)),
            )
            .children(match s.shows {
                Shows::Line => push.and_then(|p| p.line.clone()).map(|l| small(l).truncate()),
                Shows::Torn => outside.map(small),
                _ => None,
            })
            .children(steps)
            .when(buttons, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(tokens::SPACE_8)
                        .children(main)
                        .children(second),
                )
            })
            .children(match s.shows {
                Shows::Tail => push.and_then(|p| p.tail.clone()).map(|t| self.tail(t, c)),
                _ => None,
            })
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
            .px(tokens::SPACE_4)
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
            .px(tokens::SPACE_12)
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
