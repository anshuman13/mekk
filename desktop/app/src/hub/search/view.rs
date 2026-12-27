// How the Search page draws: the field as its header, the tabs of the kinds, then the last searches or the hits by kind.
use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Escape, Input};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Choice, Choices, Filter, FilterBar};

use super::rules::{Hit, SCOPE_PAGE, SCOPES, hit_meta, names_profile};
use super::{CONTEXT, HubSearch, Pick, ScopeGroup};
use crate::hub::tasks::search::{TASK_CHIPS, has_token, toggle_token};
use crate::sidebar::RowState;
use crate::sidebar::parts::sign;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, group_line, kit, nothing, tokens};

const ROW_H: Pixels = px(36.);

fn icon_of(group: &str) -> &'static str {
    match group {
        "tasks" => "mark-empty",
        "meetings" => "calendar",
        "decisions" => "check",
        "transcripts" => "mic",
        "wiki" => "book",
        "jobs" => "sync",
        _ => "comment",
    }
}

// The text with the found letters bold.
fn marked(text: &str, hits: &[usize]) -> StyledText {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    let at = text.char_indices().enumerate().filter(|(i, _)| hits.contains(i));
    let ranges: Vec<_> = at.map(|(_, (b, ch))| (b..b + ch.len_utf8(), bold)).collect();
    StyledText::new(text.to_owned()).with_highlights(ranges)
}

fn row(id: impl Into<ElementId>, c: &Colors) -> Stateful<Div> {
    let hover = c.list_hover;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .h(ROW_H)
        .px(tokens::SPACE_8)
        .rounded(tokens::R_CONTROL)
        .text_size(tokens::TEXT_SMALL)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
}

impl HubSearch {
    fn row_el(&self, i: usize, p: Pick, named: bool, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let mut el = row(("hit", i), &c);
        if self.cursor == Some(i) {
            el = self.reveal.mark(kit::at(el, Some(&self.focus), &c));
        }
        let title = |t: StyledText| {
            div()
                .flex_none()
                .max_w(relative(0.7))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(t)
        };
        let el = match &p {
            Pick::Query(q) => el
                .child(kit::icon("search", tokens::ICON, c.fg_muted))
                .child(title(StyledText::new(q.clone()))),
            Pick::Hit(group, h) => {
                let icon = match h.doing {
                    Some(state) if state != RowState::Later => sign(state, &c),
                    _ if h.done => kit::icon("mark-done", tokens::ICON, c.fg_muted),
                    _ => kit::icon(icon_of(group), tokens::ICON, c.fg_muted),
                };
                el.when(h.done, |d| d.opacity(tokens::OFF))
                    .child(icon)
                    .child(title(marked(&h.title, &h.title_hits)))
                    .child(self.beside(h, named, &c))
            }
        };
        el.on_click(cx.listener(move |s, _, window, cx| s.pick(p.clone(), window, cx)))
            .into_any_element()
    }

    // The line of text the words stand in, then where it belongs and when it was.
    fn beside(&self, h: &Hit, named: bool, c: &Colors) -> Div {
        let quiet = || div().flex_none().text_size(tokens::TEXT_META).text_color(c.fg_muted);
        let meta = hit_meta(h, named);
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(tokens::SPACE_12)
            .child(
                quiet()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(marked(&h.snippet, &h.snippet_hits)),
            )
            .children((!meta.is_empty()).then(|| quiet().child(meta)))
            .children(h.when.clone().map(|when| quiet().child(when)))
    }

    fn token_entries(&self, cx: &mut Context<Self>) -> Vec<Entry> {
        let (q, me) = (self.query(cx), cx.entity());
        let entry = |&(token, label): &(&'static str, &'static str)| {
            let me = me.clone();
            Entry::toggle(label, has_token(&q, token), move |window, cx| {
                me.update(cx, |s, cx| s.toggle(token, window, cx));
            })
        };
        TASK_CHIPS.iter().map(entry).collect()
    }

    fn toggle(&mut self, token: &str, window: &mut Window, cx: &mut Context<Self>) {
        let next = toggle_token(&self.query(cx), token);
        self.set_query(next, window, cx);
    }

    // What narrows the tasks now, each with a cross.
    fn chips_el(&self, cx: &mut Context<Self>) -> Option<Div> {
        let q = self.query(cx);
        let on: Vec<_> = TASK_CHIPS.iter().filter(|(token, _)| has_token(&q, token)).collect();
        if on.is_empty() {
            return None;
        }
        let mut bar = FilterBar::new("sr-chips", "Filters");
        for &&(token, label) in &on {
            let remove = cx.listener(move |s, _: &ClickEvent, window, cx| s.toggle(token, window, cx));
            let chip = Filter::new(token, "Task").values(label, self.token_entries(cx));
            bar = bar.filter(chip.on_remove(remove));
        }
        let clear = cx.listener(|s, _: &ClickEvent, window, cx| {
            let left = TASK_CHIPS.iter().fold(s.query(cx), |q, (token, _)| {
                if has_token(&q, token) {
                    toggle_token(&q, token)
                } else {
                    q
                }
            });
            s.set_query(left, window, cx);
        });
        Some(div().px(tokens::SPACE_8).child(bar.on_clear(clear)))
    }

    fn tabs_el(&self, groups: &[ScopeGroup], scope: &str, c: &Colors, cx: &mut Context<Self>) -> Div {
        let total = |k: &str| -> usize {
            let of = groups.iter().filter(|g| k == "all" || g.key == k);
            of.map(|g| if k == "all" { g.group.on_all() } else { g.group.total })
                .sum()
        };
        let tabs = SCOPES.iter().map(|(k, label)| match total(k) {
            0 => Choice::new(*label),
            n => Choice::new(*label).count(n),
        });
        let at = SCOPES.iter().position(|(k, _)| *k == scope);
        let pick = cx.listener(|s, at: &usize, _, cx| s.set_scope(SCOPES[*at].0, cx));
        let tabs: Vec<Choice> = tabs.collect();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_8)
            .px(tokens::SPACE_12)
            .py(tokens::SPACE_8)
            .text_color(c.fg_muted)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Choices::pills("sr-scope", "Kind", tabs, at).on_pick(pick)),
            )
            .child(menu::filter("sr-filter", self.token_entries(cx)))
    }

    fn start_el(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let picks = self.picks(cx);
        if picks.is_empty() {
            return Vec::new();
        }
        let head = group_line("sr-last", "Last searches", picks.len(), true, c).cursor_default();
        let rows = picks.into_iter().enumerate().map(|(i, p)| self.row_el(i, p, false, cx));
        let mut els: Vec<AnyElement> = std::iter::once(head.into_any_element()).chain(rows).collect();
        let clear = row("sr-clear", c)
            .text_color(c.fg_muted)
            .child("Clear")
            .on_click(cx.listener(|s, _, _, cx| s.clear_recent(cx)));
        els.push(clear.into_any_element());
        els
    }

    fn results_el(&self, groups: Vec<ScopeGroup>, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let scope = self.shown_scope(&groups);
        let all = scope == "all";
        let named = names_profile(groups.iter().flat_map(|g| &g.group.hits));
        let mut els = Vec::new();
        let mut i = 0;
        for g in groups.into_iter().filter(|g| all || g.key == scope) {
            let here = if all { g.group.on_all() } else { g.group.total };
            if here == 0 {
                continue;
            }
            let key = g.key;
            let open = !all || !self.folded.contains(&key);
            if all {
                let id = SharedString::from(format!("sr-group-{key}"));
                let head = group_line(id, g.label, here, open, c)
                    .mt(tokens::SPACE_12)
                    .on_click(cx.listener(move |s, _, _, cx| s.fold(key, cx)));
                els.push(head.into_any_element());
            }
            if !open {
                continue;
            }
            let left = here - g.group.hits.len();
            for h in g.group.hits {
                els.push(self.row_el(i, Pick::Hit(key, Box::new(h)), named, cx));
                i += 1;
            }
            if left > 0 {
                let n = if all { left } else { left.min(SCOPE_PAGE) };
                let more = row(SharedString::from(format!("sr-more-{key}")), c)
                    .text_color(c.fg_muted)
                    .child(format!("Show {n} more"))
                    .on_click(cx.listener(move |s, _, _, cx| if all { s.widen(key, cx) } else { s.more(cx) }));
                els.push(more.into_any_element());
            }
        }
        els
    }

    // Its transcripts are asked of the hub; the rest is found in the copy on this Mac.
    fn away_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        self.heard.read(cx).failed.as_ref()?;
        let retry = Button::new("sr-retry", "Retry")
            .quiet()
            .on_click(cx.listener(|s, _, _, cx| s.ask_again(cx)));
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens::SPACE_8)
                .h(ROW_H)
                .px(tokens::SPACE_16)
                .border_b_1()
                .border_color(c.border)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .child(kit::icon("warning", tokens::ICON, c.err))
                .child(
                    div()
                        .flex_1()
                        .child("Mordin does not answer. Transcripts are not searched."),
                )
                .child(retry),
        )
    }
}

impl Render for HubSearch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let query = self.query(cx).trim().to_owned();
        let blank = query.is_empty();
        let groups = if blank { Vec::new() } else { self.groups(cx) };
        let scope = if blank { "all" } else { self.shown_scope(&groups) };
        let tabs = self.tabs_el(&groups, scope, &c, cx);
        let els = if blank {
            self.start_el(&c, cx)
        } else {
            self.results_el(groups, &c, cx)
        };
        let clear = (!self.query(cx).is_empty()).then(|| {
            kit::icon_button("sr-field-clear", "Clear", "close", &c)
                .on_click(cx.listener(|s, _, window, cx| s.set_query(String::new(), window, cx)))
        });
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_4)
            .h(px(44.))
            .pl(tokens::SPACE_16)
            .pr(tokens::SPACE_8)
            .border_b_1()
            .border_color(c.border)
            .child(kit::icon("search", tokens::ICON, c.fg_muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.field).appearance(false).small()),
            )
            .children(clear);
        let away = (!blank).then(|| self.away_el(&c, cx)).flatten();
        let body = if !els.is_empty() {
            let column = div()
                .flex()
                .flex_col()
                .w_full()
                .px(tokens::SPACE_8)
                .pb(tokens::SPACE_24)
                .children(els);
            kit::page("hub-search-list", column)
                .track_scroll(&self.reveal.scroll)
                .into_any_element()
        } else if blank {
            nothing("Search", "Find sessions, tasks, meetings and pages", None, &c).into_any_element()
        } else if self.hub.read(cx).unread() {
            div().into_any_element()
        } else {
            nothing(format!("Nothing found for \u{201c}{query}\u{201d}"), "", None, &c).into_any_element()
        };
        div()
            .id("hub-search")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .size_full()
            .on_action(cx.listener(|s, _: &Escape, window, cx| {
                if !s.query(cx).is_empty() {
                    s.set_query(String::new(), window, cx);
                }
            }))
            .on_action(cx.listener(Self::next_key))
            .on_action(cx.listener(Self::prev_key))
            .on_action(cx.listener(Self::open_key))
            .on_action(cx.listener(Self::field_key))
            .child(head)
            .children(away)
            .child(tabs)
            .children(self.chips_el(cx))
            .child(div().flex_1().min_h_0().child(body))
    }
}
