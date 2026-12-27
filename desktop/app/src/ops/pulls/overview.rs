// The Overview: the text, what stands in the way, what happened, and what everybody wrote, with the properties at the side.
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Avatar, Button};

use super::diff::{area, head_el, send_button, when, words};
use super::list::small_age;
use super::one::{Asks, Loaded};
use super::page::raised;
use super::{OpenChat, Pulls, github};
use crate::ops::data::{CheckState, PullMoment, PullStep};
use crate::theme::press::found;
use crate::theme::{Colors, kit, tokens};
use crate::workspace::changes::Leads;

const TEXT_W: Pixels = px(817.);
// How far a box goes out over the text on each side.
const OUT: Pixels = tokens::SPACE_16;

fn moment_el(m: &PullMoment, last: bool, c: &Colors) -> Div {
    let (icon, color) = match m.kind.as_str() {
        "opened" => ("pull-request", c.ok),
        "approved" => ("check", c.ok),
        "changes" | "closed" => ("close", c.err),
        "merged" => ("pull-merged", c.mark_done),
        _ => ("comment", c.fg_muted),
    };
    let at = match small_age(&m.at).as_str() {
        "" => String::new(),
        "now" => " · now".to_owned(),
        age => format!(" · {age} ago"),
    };
    let line = (!last).then(|| {
        div()
            .absolute()
            .left(px(8.5))
            .top(px(23.))
            .h(px(16.))
            .w(tokens::LINE)
            .bg(c.border_strong)
    });
    div()
        .relative()
        .flex()
        .items_center()
        .gap(tokens::SPACE_12)
        .h(px(31.))
        .pl(tokens::SPACE_2)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(kit::icon(icon, tokens::ICON, color).flex_none())
        .child(div().min_w_0().truncate().child(format!("{}{at}", m.text)))
        .children(line)
}

impl Pulls {
    // One line about what is in the way with the buttons that help, or what comes after the merge.
    fn note(&self, d: &Loaded, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let stand = &d.detail.stand;
        let started = self.one.starting.is_some();
        let small = |id: &'static str, label: &'static str| Button::new(id, label).round();
        let (icon, color, text, under, buttons): (&str, Hsla, String, String, Vec<AnyElement>) = match stand.step {
            PullStep::Merged => {
                let live = self.one.merged.as_ref().is_some_and(|m| m.live);
                let under = if live { "Not live yet" } else { "" };
                let go = live.then(|| {
                    let go = small("merged-live", "See what can go live")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Leads::Live)));
                    found("merged-live", go)
                });
                (
                    "pull-merged",
                    c.mark_done,
                    stand.title.clone(),
                    under.into(),
                    go.into_iter().collect(),
                )
            }
            PullStep::Checks | PullStep::Conflicts if self.helper(cx).is_some() => {
                let id = self.helper(cx)?;
                let text = if stand.step == PullStep::Checks {
                    "A session is fixing the checks"
                } else {
                    "A session is solving the conflicts"
                };
                let open = small("pull-helper", "Open the session")
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenChat(id.clone()))));
                (
                    "mark-half",
                    c.mark_going,
                    text.into(),
                    String::new(),
                    vec![open.into_any_element()],
                )
            }
            PullStep::Checks => {
                let failed: Vec<_> = d.checks.iter().filter(|k| k.state == CheckState::Failure).collect();
                let page = format!("{}/checks", d.detail.url);
                let log = failed.first().map(|k| github::web_url(&k.url, page))?;
                let log = small("pull-log", "Open the log")
                    .quiet()
                    .on_click(move |_, _, cx| cx.open_url(&log));
                let fix = small("pull-fix", "Fix in a session")
                    .tip("Fix in a session (F)")
                    .disabled(started)
                    .on_click(cx.listener(|p, _, _, cx| p.start(Asks::Fix, cx)));
                let names = if failed.len() > 1 {
                    failed.iter().map(|k| k.name.as_str()).collect::<Vec<_>>().join(", ")
                } else {
                    String::new()
                };
                (
                    "mark-failed",
                    c.err,
                    stand.title.clone(),
                    names,
                    vec![log.into_any_element(), found("pull-fix", fix)],
                )
            }
            PullStep::Conflicts => {
                let own = small("pull-solve-self", "Solve it yourself")
                    .quiet()
                    .disabled(started)
                    .on_click(cx.listener(|p, _, _, cx| p.start(Asks::SolveSelf, cx)));
                let solve = small("pull-solve", "Solve in a session")
                    .disabled(started)
                    .on_click(cx.listener(|p, _, _, cx| p.start(Asks::Solve, cx)));
                (
                    "mark-failed",
                    c.err,
                    stand.title.clone(),
                    String::new(),
                    vec![own.into_any_element(), solve.into_any_element()],
                )
            }
            _ => return None,
        };
        // Only your own is repaired here.
        if !self.one.review.mine && stand.step != PullStep::Merged {
            return None;
        }
        Some(
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_8)
                .min_h(px(41.))
                .mx(-OUT)
                .mt(tokens::SPACE_16)
                .px(OUT)
                .py(tokens::SPACE_6)
                .rounded(tokens::R_CARD)
                .border_1()
                .border_color(c.border_card)
                .text_size(tokens::TEXT_SMALL)
                .child(kit::icon(icon, tokens::ICON_ROW, color).flex_none())
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.fg)
                        .child(text),
                )
                .child(div().flex_1().min_w_0().truncate().text_color(c.fg_muted).child(under))
                .children(buttons),
        )
    }

    // The field at the foot, whose text goes out at once.
    fn say_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextareaState> {
        if let Some((field, _)) = &self.one.say {
            return field.clone();
        }
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 12)
                .placeholder("Leave a comment...")
        });
        let sub = cx.subscribe_in(&field, window, |p, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { secondary: true, .. } => p.say(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        self.one.say = Some((field.clone(), sub));
        field
    }

    // What you typed stays when it does not get there.
    fn say(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((field, _)) = &self.one.say else { return };
        let (field, text) = (field.clone(), field.read(cx).value().trim().to_owned());
        if text.is_empty() {
            return;
        }
        let window = window.window_handle();
        let done = move |p: &mut Self, got: Result<(), String>, cx: &mut Context<Self>| match got {
            Ok(()) => cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, cx| {
                    field.update(cx, |f, cx| f.set_value("", window, cx))
                });
            }),
            Err(e) => p.one.refused = Some(format!("The comment was not sent: {e}")),
        };
        self.act("say", json!({ "text": text }), done, cx);
    }

    fn wrote_els(&self, d: &Rc<Loaded>, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let boxed = |el: Div| {
            raised(c)
                .mx(-OUT)
                .text_size(tokens::TEXT_BODY)
                .child(el)
                .into_any_element()
        };
        let mut out = vec![];
        let said = d
            .detail
            .reviews
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.body.trim().is_empty());
        out.extend(said.map(|(i, r)| {
            let badge = match r.state.as_str() {
                "APPROVED" => Some("Approved".to_owned()),
                "CHANGES_REQUESTED" => Some("Changes requested".to_owned()),
                _ => None,
            };
            boxed(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_8)
                    .child(head_el(&r.author, when(&r.at), badge, c))
                    .child(words(format!("pull-review-{i}"), &r.body)),
            )
        }));
        let (solved, open): (Vec<_>, Vec<_>) = d.detail.threads.iter().partition(|t| t.solved);
        out.extend(open.into_iter().map(|t| boxed(self.thread_el(t, true, c, cx))));
        let mine = self.one.review.comments.iter().filter(|k| k.reply.is_none());
        out.extend(mine.map(|k| boxed(self.mine_el(k, true, c, cx))));
        out.extend(self.found_els(d, c, cx).into_iter().map(boxed));
        if !solved.is_empty() && !self.one.solved {
            let text = if solved.len() == 1 {
                "1 is solved".into()
            } else {
                format!("{} are solved", solved.len())
            };
            let more = kit::more_link("pull-solved", text, c).on_click(cx.listener(|p, _, _, cx| {
                p.one.solved = true;
                cx.notify();
            }));
            out.push(div().flex().child(more).into_any_element());
        } else {
            out.extend(solved.into_iter().map(|t| boxed(self.thread_el(t, true, c, cx))));
        }
        out
    }

    pub(super) fn overview_el(
        &mut self,
        d: &Rc<Loaded>,
        c: &Colors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let field = self.say_field(window, cx);
        let empty = field.read(cx).value().trim().is_empty();
        let send = send_button("pull-say", "Send", empty || self.one.sending)
            .on_click(cx.listener(|p, _, window, cx| p.say(window, cx)));
        let composer = raised(c)
            .mx(-OUT)
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .py(tokens::SPACE_4)
            .pl(tokens::SPACE_4)
            .pr(tokens::SPACE_8)
            .child(div().flex_1().min_w_0().child(area(&field)))
            .child(send);
        let mono = |text: String| {
            div()
                .min_w_0()
                .truncate()
                .font_family(tokens::FONT_CODE)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(text)
        };
        let from = (!d.detail.branch.is_empty()).then(|| {
            [
                kit::icon("arrow-left", tokens::ICON, c.fg_muted)
                    .flex_none()
                    .into_any_element(),
                mono(d.detail.branch.clone()).into_any_element(),
            ]
        });
        let by = div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_6)
            .pt(tokens::SPACE_8)
            .text_size(tokens::TEXT_SMALL)
            .child(Avatar::new(d.detail.author.clone()).small())
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg)
                    .child(d.detail.author.clone()),
            )
            .child(div().text_color(c.fg_muted).child("·"))
            .child(mono(d.detail.base.clone()))
            .children(from.into_iter().flatten());
        let body = d.detail.body.trim();
        let number = self.open.as_ref().map(|at| at.number).unwrap_or_default();
        let body = (!body.is_empty()).then(|| {
            div()
                .pt(tokens::SPACE_24)
                .text_size(tokens::TEXT_READING)
                .line_height(tokens::LINE_READING)
                .text_color(c.fg)
                .child(words(format!("pull-body-{number}"), body))
        });
        let n = d.detail.moments.len();
        let moments = d.detail.moments.iter().enumerate();
        let moments = moments.map(|(i, m)| moment_el(m, i + 1 == n, c));
        let activity = div()
            .pt(tokens::SPACE_32)
            .child(
                div()
                    .pb(tokens::SPACE_16)
                    .text_size(tokens::TEXT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg_strong)
                    .child("Activity"),
            )
            .children(moments);
        let open = self.one.is_open();
        let column = div()
            .flex_1()
            .min_w_0()
            .max_w(TEXT_W)
            .child(
                div()
                    .text_size(tokens::TEXT_PAGE_TITLE)
                    .line_height(tokens::LINE_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg_strong)
                    .child(d.detail.title.clone()),
            )
            .child(by)
            .children(self.note(d, c, cx))
            .children(body)
            .child(activity)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_12)
                    .pt(tokens::SPACE_12)
                    .children(self.wrote_els(d, c, cx))
                    .children(open.then_some(composer)),
            );
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(50.))
            .pt(tokens::SPACE_16)
            .pb(tokens::SPACE_48)
            .pl(px(56.))
            .pr(px(48.))
            .child(column)
            .child(self.side_el(d, c, cx))
    }
}
