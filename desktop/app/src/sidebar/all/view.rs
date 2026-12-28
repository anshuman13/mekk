// How All sessions draws: the projects and the filter, the sessions by project or by day, the search in the place of the
// header, the bar over picked ones and the question before a delete.
use gpui_kit::component::input::Escape;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::rules::{self, Chat, Filter, Group};
use super::{AllChats, Deed, Question, Said};
use crate::hub::board::bar::{bar_row, page_head};
use crate::sidebar::parts;
use crate::theme::Colors;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, again, dialog, group_line, keys, kit, tokens};
use crate::time::now_ms;
use tilework_gpui::Choices;

const TITLE: &str = "All sessions";
// A project with more shows these first.
const FIRST: usize = 20;
const LEAD_W: Pixels = px(18.);
const ROW_H: Pixels = px(36.);

// Why nothing is listed, on the left edge of the title.
fn muted(text: &'static str, c: &Colors) -> Div {
    div()
        .line_height(tokens::LINE_READING)
        .text_color(c.fg_muted)
        .child(text)
}

// What could not be loaded or searched: a grey line with Retry.
fn failed(text: &'static str, retry: Option<Stateful<Div>>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_12)
        .min_h(tokens::ROW_H)
        .px(tokens::SPACE_12)
        .py(tokens::SPACE_8)
        .rounded(tokens::R_CARD)
        .bg(c.background_quiet)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(div().flex_1().min_w_0().child(text))
        .children(retry)
}

impl AllChats {
    // What shows and how it is grouped, and Delete all while archived sessions show.
    fn filter_el(&self, archived: bool, cx: &Context<Self>) -> impl IntoElement + use<> {
        let of = |act: fn(&mut Self, &mut Context<Self>)| {
            let page = cx.entity();
            move |_: &mut Window, cx: &mut App| page.update(cx, act)
        };
        let mut entries: Vec<Entry> = Filter::ALL
            .into_iter()
            .map(|f| {
                let page = cx.entity();
                Entry::toggle(f.label(), f == self.filter, move |_, cx| {
                    page.update(cx, |p, cx| p.narrow(f, cx));
                })
            })
            .collect();
        let first = entries.remove(0).group("Status");
        entries.insert(0, first);
        entries.push(Entry::toggle("Project", !self.by_day, of(|p, cx| p.group_by(false, cx))).group("Group by"));
        entries.push(Entry::toggle("Day", self.by_day, of(|p, cx| p.group_by(true, cx))));
        if archived && self.filter == Filter::Archived && self.busy.is_none() {
            let all = of(|p, cx| {
                let (ids, agreed) = (None, None);
                p.run(Deed::Delete { ids, agreed }, cx);
            });
            entries.push(Entry::new("Delete all archived…", "", all).danger().apart());
        }
        menu::filter_on("all-filter", self.filter != Filter::All, entries)
    }

    fn header(&self, c: &Colors, cx: &Context<Self>) -> Div {
        if self.seeking {
            let close = kit::icon_button("all-seek-end", "Close the search", "close", c)
                .tip("Close (Esc)")
                .on_click(cx.listener(|p, _, window, cx| p.end_search(window, cx)));
            return page_head(c)
                .capture_action(cx.listener(|p, _: &Escape, window, cx| {
                    cx.stop_propagation();
                    p.end_search(window, cx);
                }))
                .child(kit::search_small(&self.search, c).flex_1())
                .child(close);
        }
        page_head(c)
            .child(kit::icon("history", tokens::ICON, c.fg_muted))
            .child(div().text_color(c.fg_strong).child(TITLE))
            .child(div().flex_1())
            .child(
                kit::icon_button("all-seek", "Search", "search", c)
                    .debug_selector(|| "all-seek".into())
                    .tip("Search (⌘F)")
                    .on_click(cx.listener(|p, _, window, cx| p.seek(window, cx))),
            )
    }

    // A button for each project, the last used first, and the status that was chosen.
    fn bar(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let sidebar = self.sidebar.read(cx);
        let every = self.every(sidebar, cx);
        let projects = rules::projects_of(&every);
        let on = projects
            .iter()
            .position(|(_, name)| !sidebar.project.is_empty() && *name == rules::project_name(&sidebar.project));
        let homes: Vec<String> = projects.iter().map(|(home, _)| (*home).to_owned()).collect();
        let names: Vec<String> = projects.iter().map(|(_, name)| (*name).to_owned()).collect();
        let me = cx.weak_entity();
        let pills = Choices::pills("all-projects", "Projects", names, on).on_pick(move |i, _, cx| {
            let home = homes.get(*i).cloned().unwrap_or_default();
            let _ = me.update(cx, |p, cx| p.choose_project(&home, cx));
        });
        let status = (self.filter != Filter::All).then(|| {
            div()
                .id("all-status")
                .debug_selector(|| "all-status".into())
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens::SPACE_4)
                .h(tokens::H_CONTROL)
                .px(tokens::SPACE_12)
                .rounded_full()
                .bg(c.list_selected)
                .text_size(tokens::TEXT_META)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .cursor_pointer()
                .child(self.filter.label())
                .child(kit::icon("close", tokens::ICON_SMALL, c.fg_muted))
                .on_click(cx.listener(|p, _, _, cx| p.narrow(Filter::All, cx)))
        });
        let has_bin = sidebar.bin.as_ref().is_some_and(|b| !b.is_empty());
        bar_row()
            .pl(tokens::SPACE_12)
            .child(
                div()
                    .id("all-projects-row")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(tokens::SPACE_6)
                    .overflow_x_scroll()
                    .child(pills)
                    .children(status),
            )
            .child(self.filter_el(has_bin, cx))
    }

    // Its sign, and the tick in the same place: it shows while you point at the row, and on every row once one is picked.
    // A chat that works or waits for you has none, since it can't be deleted.
    fn lead(&self, chat: &Chat, c: &Colors, cx: &Context<Self>) -> Stateful<Div> {
        let sign = parts::chat_state(chat.id, chat.state, chat.at, c)
            .w(LEAD_W)
            .justify_center();
        if !chat.rests {
            return sign;
        }
        let resting = self.picked.is_empty();
        let on = self.picked.iter().any(|p| p == chat.id);
        let id = chat.id.to_owned();
        div()
            .id(SharedString::from(format!("all-pick-{id}")))
            .debug_selector(|| format!("all-pick-{id}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(LEAD_W)
            .h(parts::CHAT_LINE)
            .relative()
            .when(resting, |d| {
                d.child(sign.absolute().inset_0().group_hover(kit::ROW_GROUP, |s| s.opacity(0.)))
            })
            .child(
                div()
                    .when(resting, |d| {
                        d.opacity(0.).group_hover(kit::ROW_GROUP, |s| s.opacity(1.))
                    })
                    .child(kit::pick_mark(on, true, c).mt_0()),
            )
            .on_click(cx.listener(move |p, _, _, cx| {
                cx.stop_propagation();
                if p.busy.is_none() {
                    p.pick(&id, cx);
                }
            }))
    }

    fn row(&self, chat: &Chat, words: &[String], c: &Colors, cx: &Context<Self>) -> kit::Stop {
        let id = chat.id.to_owned();
        let rests = chat.rests;
        let on = self.picked.contains(&id);
        let hover = c.list_hover;
        let bold = HighlightStyle {
            font_weight: Some(FontWeight::MEDIUM),
            ..HighlightStyle::default()
        };
        let line = chat.line.map(|text| {
            let marks = rules::marks(text, words).into_iter().map(|r| (r, bold));
            div()
                .truncate()
                .text_size(tokens::TEXT_META)
                .line_height(tokens::LINE_SMALL)
                .text_color(c.fg_muted)
                .child(StyledText::new(text.to_owned()).with_highlights(marks))
        });
        let meta = |text: String| div().flex_none().text_color(c.fg_muted).child(text);
        let archived = (chat.archived && self.filter == Filter::All).then(|| meta("Archived".to_owned()));
        // The heading over it does not say its project.
        let apart = self.by_day || chat.line.is_some() || self.seeking && !words.is_empty();
        let project = apart && self.sidebar.read(cx).project.is_empty();
        let project = project.then(|| meta(rules::project_name(chat.project).to_owned()));
        let row = div()
            .id(SharedString::from(format!("all-{id}")))
            .debug_selector(|| format!("all-{id}"))
            .group(kit::ROW_GROUP)
            .relative()
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .text_size(tokens::TEXT_SMALL)
            .line_height(tokens::LINE_BODY)
            .text_color(c.fg_strong)
            .min_h(if chat.line.is_some() { px(52.) } else { ROW_H })
            .py(tokens::SPACE_4)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .cursor_pointer()
            .when(on, |d| d.bg(c.list_selected))
            .when(!on, |d| d.hover(move |d| d.bg(hover)))
            .child(self.lead(chat, c, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(kit::cut(rules::named(chat.title).to_owned()))
                    .children(line),
            )
            .children(archived)
            .children(project)
            .child(meta(rules::used(chat.at as i64, now_ms())).text_size(tokens::TEXT_META))
            .on_click(cx.listener(move |p, _, _, cx| {
                if p.picked.is_empty() {
                    p.open(&id, cx);
                } else if rests && p.busy.is_none() {
                    p.pick(&id, cx);
                }
            }));
        kit::stop(row, c, cx)
    }

    fn group(&self, group: &Group<Chat>, c: &Colors, cx: &Context<Self>) -> Div {
        let label = group.label.clone();
        let open = self.folds.get(&label).copied().unwrap_or(group.open);
        let strong = c.fg_strong;
        let key = label.clone();
        let id = SharedString::from(format!("all-group-{label}"));
        let head = group_line(id, label.clone(), group.rows.len(), open, c)
            .debug_selector(|| format!("all-group-{label}"))
            .relative()
            .on_click(cx.listener(move |p, _, _, cx| {
                p.folds.insert(key.clone(), !open);
                cx.notify();
            }));
        let short = !self.by_day && self.sidebar.read(cx).project.is_empty() && !self.whole.contains(&label);
        let most = if short { FIRST } else { usize::MAX };
        let left = group.rows.len().saturating_sub(most);
        let more = (open && left > 0).then(|| {
            let label = label.clone();
            div()
                .id(SharedString::from(format!("all-more-{label}")))
                .flex()
                .items_center()
                .h(ROW_H)
                .pl(tokens::SPACE_32)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .cursor_pointer()
                .hover(move |d| d.text_color(strong))
                .child(format!("Show {left} more"))
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.whole.push(label.clone());
                    cx.notify();
                }))
        });
        let rows = group
            .rows
            .iter()
            .take(most)
            .filter(|_| open)
            .map(|r| self.row(r, &[], c, cx));
        div()
            .flex()
            .flex_col()
            .mb(tokens::SPACE_12)
            .child(kit::stop(head, c, cx))
            .children(rows)
            .children(more)
    }

    // What a search found, the last used first. The names stand there before what was said is searched.
    fn results(&self, chats: &[Chat], words: &[String], c: &Colors, cx: &Context<Self>) -> Div {
        let list = div()
            .flex()
            .flex_col()
            .children(chats.iter().map(|r| self.row(r, words, c, cx)));
        match self.said {
            Said::Asking if chats.is_empty() => list.child(kit::loading_lines("all-searching", 6)),
            Said::Failed => {
                let retry = kit::button("all-search-retry", "Retry", c).on_click(cx.listener(|p, _, _, cx| p.look(cx)));
                list.child(failed("What was said could not be searched.", again(cx, retry), c))
            }
            Said::Rest if chats.is_empty() => list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_8)
                    .py(tokens::SPACE_24)
                    .child(muted("No session matches", c))
                    .child(
                        kit::button("all-clear", "Clear search", c)
                            .on_click(cx.listener(|p, _, window, cx| p.end_search(window, cx))),
                    ),
            ),
            _ => list,
        }
    }

    fn body(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let sidebar = self.sidebar.read(cx);
        let words = rules::words(&self.query(cx));
        let archived = self.filter == Filter::Archived;
        let no_saved = !archived && !sidebar.read;
        let no_bin = (archived || !words.is_empty()) && sidebar.bin.is_none();
        let chats = self.shown(sidebar, cx);
        let page = div().flex().flex_col();
        let whole = self.filter == Filter::All && sidebar.project.is_empty();
        if no_saved && sidebar.failed || no_bin && sidebar.bin_failed {
            let retry = kit::button("all-retry", "Retry", c)
                .on_click(cx.listener(|p, _, _, cx| p.sidebar.update(cx, |s, cx| s.load_saved(cx))));
            return page.child(failed("The sessions could not be loaded.", again(cx, retry), c));
        }
        if no_saved || no_bin {
            return page.child(kit::loading_lines("all-loading", 6));
        }
        if !words.is_empty() {
            return page.child(self.results(&chats, &words, c, cx));
        }
        if chats.is_empty() {
            let new = whole.then(|| {
                kit::primary("all-first", "New session", "", c)
                    .font_weight(FontWeight::NORMAL)
                    .on_click(cx.listener(|p, _, _, cx| p.sidebar.update(cx, |s, cx| s.new_here(cx))))
            });
            let nothing = muted(self.filter.nothing(), c).mb(tokens::SPACE_8).pt(tokens::SPACE_24);
            return page.child(nothing).child(div().flex().children(new));
        }
        let groups = match self.by_day {
            true => rules::groups(chats, |r| r.at, now_ms()),
            false => rules::by_project(chats),
        };
        page.children(groups.iter().map(|g| self.group(g, c, cx)))
    }

    // At the foot: what it does now, what it did or why that failed, else what can be done with the picked chats.
    fn foot(&self, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        if let Some(busy) = &self.busy {
            return Some(kit::note(busy.clone(), c.fg_muted, vec![], c));
        }
        if let Some(note) = &self.note {
            let retry = note.failed.clone().map(|deed| {
                kit::button("all-again", "Retry", c).on_click(cx.listener(move |p, _, _, cx| p.run(deed.clone(), cx)))
            });
            let close = kit::icon_button("all-note", "Close", "close", c).on_click(cx.listener(|p, _, _, cx| {
                p.note = None;
                cx.notify();
            }));
            let tone = if note.failed.is_some() { c.err } else { c.fg_strong };
            let end = retry.into_iter().chain([close]).collect();
            return Some(kit::note(note.text.clone(), tone, end, c));
        }
        if self.picked.is_empty() {
            return None;
        }
        let archive = kit::button("all-archive", "Archive", c)
            .debug_selector(|| "all-archive".into())
            .on_click(cx.listener(|p, _, _, cx| p.run(Deed::Archive(p.picked.clone()), cx)));
        let restore = kit::primary("all-restore", "Restore", "", c)
            .font_weight(FontWeight::NORMAL)
            .debug_selector(|| "all-restore".into())
            .on_click(cx.listener(|p, _, _, cx| p.run(Deed::Restore(p.picked.clone()), cx)));
        let delete = kit::button("all-delete-picked", "Delete for good", c)
            .debug_selector(|| "all-delete-picked".into())
            .text_color(c.err)
            .on_click(cx.listener(|p, _, _, cx| {
                let ids = Some(p.picked.clone());
                p.run(Deed::Delete { ids, agreed: None }, cx);
            }));
        let close = kit::icon_button("all-unpick", "Close", "close", c).on_click(cx.listener(|p, _, _, cx| {
            p.picked.clear();
            cx.notify();
        }));
        let text = format!("{} selected", self.picked.len());
        let bin = self.sidebar.read(cx).bin.as_deref().unwrap_or_default();
        let archived = |id: &String| bin.iter().any(|b| b.session_id == *id);
        let restore = self.picked.iter().all(archived).then_some(restore);
        let archive = (!self.picked.iter().any(archived)).then_some(archive);
        let end = restore.into_iter().chain(archive).chain([delete, close]).collect();
        Some(kit::note(text, c.fg_strong, end, c))
    }

    fn question_el(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let Question { ids, unmerged } = self.question.as_ref()?;
        let (title, text) = rules::question(ids.as_ref().map(Vec::len), unmerged);
        let yes = cx.listener(|p: &mut Self, _, _, cx| {
            if let Some(q) = p.question.take() {
                p.delete(q.ids, q.unmerged, cx);
            }
        });
        let no = cx.listener(|p: &mut Self, _, _, cx| {
            p.question = None;
            cx.notify();
        });
        Some(dialog::dialog("all-question", title, text, "Delete for good", yes, no).for_good())
    }
}

impl Render for AllChats {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let list = div()
            .id("all-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(tokens::SPACE_8)
            .pb(tokens::SPACE_48)
            .child(self.body(&c, cx));
        let root = div()
            .flex()
            .flex_col()
            .size_full()
            .child(self.header(&c, cx))
            .child(self.bar(&c, cx))
            .child(div().flex_1().min_h_0().child(list));
        keys::over(div().id("all-page"), "ChatLists", Some(&self.scroll))
            .track_focus(&self.focus)
            .size_full()
            .child(kit::noted(root, self.foot(&c, cx)))
            .children(self.question_el(cx))
    }
}
