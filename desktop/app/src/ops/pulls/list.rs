// The list: what needs you and what waits, with the picture beside it that says how many there are.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Choice, Choices, IconButton, SearchMenu};

use super::{Back, CONTEXT, NewPull, Pulls, github};
use crate::hub::board::bar::{bar_row, page_head};
use crate::ops::data::{PullGroup, PullRequest};
use crate::shell::RunInTerminal;
use crate::theme::in_view::rows_in_view;
use crate::theme::menu::Entry;
use crate::theme::{Colors, Theme, group_line, keys, kit, nothing, tokens};
use crate::time::{now_ms, parse};
use crate::workspace::editor::gutter::age;

const LIST_W: Pixels = px(481.);
const ROW_H: Pixels = px(36.);
const AGE_W: Pixels = px(26.);

// "1h", as the times in the sidebar are written.
pub(super) fn small_age(at: &str) -> String {
    parse(at).map(|t| age(t as f64, now_ms() as f64)).unwrap_or_default()
}

// The icon of a pull request in the colour of its state.
pub(super) fn mark(state: Option<&str>, c: &Colors) -> (&'static str, Hsla) {
    match state {
        Some("MERGED") => ("pull-merged", c.mark_done),
        Some("CLOSED") => ("pull-request", c.err),
        _ => ("pull-request", c.ok),
    }
}

impl Pulls {
    fn shown(&self) -> impl Iterator<Item = &PullRequest> {
        self.all.pulls.iter().filter(|p| !self.hidden.contains(&p.dir))
    }

    fn head_el(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let new = IconButton::new("pulls-new", "New pull request", "add")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(NewPull)));
        let hub = cx.weak_entity();
        let projects = self.all.projects.iter().map(|p| {
            let (me, dir) = (hub.clone(), p.dir.clone());
            Entry::toggle(p.name.clone(), !self.hidden.contains(&dir), move |_, cx| {
                let _ = me.update(cx, |p, cx| {
                    if !p.hidden.remove(&dir) {
                        p.hidden.insert(dir.clone());
                    }
                    cx.notify();
                });
            })
            .mark("folder", c.fg_muted)
        });
        let button = IconButton::new("pulls-filter", "Filter", "funnel-lines").on(!self.hidden.is_empty());
        let filter = SearchMenu::new("pulls-filter-menu", button, projects.collect())
            .several()
            .placeholder("Project");
        page_head(c)
            .child("Pull requests")
            .child(div().flex_1())
            .child(new)
            .children((!self.all.projects.is_empty()).then_some(filter))
    }

    fn row_el(&self, p: &PullRequest, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let (icon, color) = mark(p.state.as_deref(), c);
        let at = self.at(&p.dir, p.number, cx);
        let small = |text: String, color: Hsla| {
            div()
                .flex_none()
                .text_size(tokens::TEXT_META)
                .text_color(color)
                .child(text)
        };
        let title = if p.draft {
            format!("Draft: {}", p.title)
        } else {
            p.title.clone()
        };
        let n = p.number;
        let hover = c.background_row_hover;
        let row = div()
            .id(SharedString::from(format!("pull-{}-{n}", p.dir)))
            .debug_selector(move || format!("pull-{n}"))
            .flex()
            .items_center()
            .h(ROW_H)
            .gap(tokens::SPACE_8)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(kit::icon(icon, tokens::ICON, color).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(kit::cut(title)),
            )
            .children(
                p.why
                    .clone()
                    .map(|why| small(why, c.err).font_weight(FontWeight::MEDIUM)),
            )
            .child(
                small(p.project.clone(), c.fg_muted)
                    .pl(tokens::SPACE_8)
                    .max_w(px(140.))
                    .truncate(),
            )
            .child(small(small_age(&p.updated_at), c.fg_muted).w(AGE_W).text_right())
            .on_click(cx.listener(move |p, _, window, cx| p.read(at.clone(), window, cx)));
        div()
            .px(tokens::SPACE_8)
            .child(kit::stop(row, c, cx))
            .into_any_element()
    }

    fn group_el(&self, group: PullGroup, name: &'static str, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let rows: Vec<PullRequest> = self.shown().filter(|p| p.group == group).cloned().collect();
        if rows.is_empty() {
            return None;
        }
        let (open, count) = (!self.folded.contains(name), rows.len());
        let head = group_line(SharedString::from(format!("pulls-{name}")), name, count, open, c).on_click(cx.listener(
            move |p, _, _, cx| {
                if !p.folded.remove(name) {
                    p.folded.insert(name);
                }
                cx.notify();
            },
        ));
        let c = *c;
        let list = open.then(|| {
            let row = cx.processor(move |p: &mut Self, i: usize, _, cx| p.row_el(&rows[i], &c, cx));
            rows_in_view(count, ROW_H, row)
        });
        Some(
            div()
                .pb(tokens::SPACE_12)
                .child(div().px(tokens::SPACE_8).child(head))
                .children(list),
        )
    }

    pub(super) fn list_el(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        let count = |need: bool| self.shown().filter(|p| github::needs_you(p) == need).count();
        let waiting = self
            .shown()
            .filter(|p| !github::needs_you(p) && p.group != PullGroup::Done);
        let me = cx.weak_entity();
        let tab = |name: &'static str, n: usize| {
            let tab = Choice::new(name);
            if n > 0 { tab.count(n) } else { tab }
        };
        let tabs = [tab("Needs you", count(true)), tab("Waiting", waiting.count())];
        let tabs = Choices::pills("pulls-tabs", "Lists", tabs, usize::from(self.waits)).on_pick(move |i, _, cx| {
            let waits = *i == 1;
            let _ = me.update(cx, |p, cx| {
                p.waits = waits;
                cx.notify();
            });
        });
        let groups = if self.waits { github::WAIT } else { github::NEED };
        let groups = groups
            .into_iter()
            .filter_map(|(g, name)| self.group_el(g, name, &c, cx));
        let groups: Vec<Div> = groups.collect();
        let first = self.loading && self.all.pulls.is_empty();
        let list = div()
            .id("pulls-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .restrict_scroll_to_axis()
            .children(first.then(|| div().px(tokens::SPACE_16).child(kit::loading("pulls-loading", 4))))
            .children(groups);
        let left = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(LIST_W)
            .max_w(relative(0.6))
            .h_full()
            .border_r_1()
            .border_color(c.border)
            .text_size(tokens::TEXT_SMALL)
            .child(self.head_el(&c, cx))
            .child(bar_row().child(tabs))
            .child(list);
        keys::over_own(div().id("pulls-list"), CONTEXT, &self.scroll, &self.focus)
            .on_action(cx.listener(|_, _: &Back, _, cx| cx.propagate()))
            .flex()
            .size_full()
            .child(left)
            .child(div().flex_1().min_w_0().child(self.beside_el(&c, cx)))
    }

    // What stands beside the list while none is open: how many need you, or why there is no list.
    fn beside_el(&self, c: &Colors, cx: &Context<Self>) -> Div {
        if let Some(e) = &self.error {
            let setup = github::setup_for(e);
            let connect = setup.as_ref().and_then(|s| s.cmd).map(|cmd| {
                Button::new("gh-connect", "Connect")
                    .primary()
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(RunInTerminal { cmd: cmd.into() }), cx);
                    })
            });
            let again = Button::new("pulls-again", "Try again")
                .loading(self.loading)
                .on_click(cx.listener(|p, _, _, cx| p.load(true, cx)));
            let button = connect.unwrap_or(again).into_any_element();
            return match setup {
                Some(s) => nothing(s.title, s.text, Some(button), c),
                None if e.contains("GitHub does not answer") || github::is_away(e) => nothing(
                    "GitHub does not answer",
                    "The list could not be loaded.",
                    Some(button),
                    c,
                ),
                None => nothing("The list could not be loaded", e.clone(), Some(button), c),
            };
        }
        if self.loading && self.all.pulls.is_empty() {
            return div();
        }
        match self.shown().filter(|p| github::needs_you(p)).count() {
            0 => nothing("Nothing waits for you", "", None, c),
            1 => nothing("1 needs you", "", None, c),
            n => nothing(format!("{n} need you"), "", None, c),
        }
    }
}
