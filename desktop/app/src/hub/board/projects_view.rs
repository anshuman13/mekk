// How the Projects page draws, and the page of one project with its tasks.
use std::rc::Rc;

use gpui_kit::component::input::{Enter, Input, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::find::done_row;
use super::first::TaskRow;
use super::projects::{ProjectDrag, done_tasks, table_tasks};
use super::rules::{
    Card, FIRST_COLUMN, NO_PROJECT, Progress, Project, ProjectLine, State, column_label, project_label,
};
use super::task_view::plain;
use super::view::{nudge, thin};
use super::{Board, Shown};
use crate::hub::lead::foot;
use crate::hub::long::in_home;
use crate::theme::Colors;
use crate::theme::press::{Look, edged, on, press};
use crate::theme::{Theme, kit, menu, tokens};
use hubstore::sync::text;
use tilework_gpui::{Breadcrumbs, Button, GroupHeader, PageLayout};

const HEAD_H: Pixels = tokens::ROW_H;

// The same without a colour for work that goes as it should.
fn quiet_mark(p: &Progress, c: &Colors) -> Svg {
    let color = if p.state == State::Done { c.ok } else { c.fg_muted };
    project_mark(p, c).text_color(color)
}

fn new_project(id: &'static str, cx: &Context<Board>) -> Button {
    let act = on(cx, |b, window, cx| b.name_new(window, cx));
    Button::new(id, "New project").on_click(move |_, window, cx| act(window, cx))
}

// The hexagon of a project, which fills as its tasks get done.
fn project_mark(p: &Progress, c: &Colors) -> Svg {
    let name = match (p.state, p.percent()) {
        (State::Done, _) => "hexagon-done",
        (_, 0) => "hexagon",
        (_, 1..=37) => "hexagon-quarter",
        (_, 38..=62) => "hexagon-half",
        _ => "hexagon-most",
    };
    let color = match p.state {
        State::Todo => c.fg_muted,
        State::Going => c.modified,
        State::Done => c.ok,
    };
    kit::icon(name, tokens::ICON_ROW, color)
}

// The status of a project: its mark and the word.
pub(super) fn state_el(p: &Progress, c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .text_color(c.fg)
        .child(project_mark(p, c))
        .child(p.state.label())
}

// The heads of a table of projects, whose rows have `side` at both ends.
pub(super) fn table_head(side: Pixels, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .h(HEAD_H)
        .px(side)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(div().flex_1().child("Name"))
        .child("Status")
}

// A row of a project's page. A task and the row over the done ones know whether they are the first and the last.
enum Line {
    Top,
    Task(Box<Card>, bool, bool),
    Done(bool, bool, bool),
    Empty,
    End,
}

impl Board {
    pub(super) fn projects_el(&mut self, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        match self.projects.open.clone() {
            Some(name) => self.project_el(&name, shown, cx),
            None => self.list_el(shown, cx),
        }
    }

    fn list_el(&mut self, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let naming = self.projects.naming.is_some();
        let empty = shown.list.is_empty() && !naming;
        let hub = self.hub.read(cx);
        // The line above the page says why nothing is here, so the button stays in the header.
        let (failed, reading) = (hub.unsynced.is_some(), hub.reading());
        // The board's shape and not the list's: the rows scroll by themselves, so that only those in view are drawn and a
        // drag can scroll them.
        let mut page = PageLayout::board("projects", "Projects");
        if !empty || failed {
            page = page.action(new_project("projects-new", cx).icon("add"));
        }
        if empty {
            let first = (!failed && !reading).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(tokens::SPACE_16)
                    .pt(relative(0.25))
                    .px(tokens::SPACE_24)
                    .text_center()
                    .child("Put tasks that belong together in a project")
                    .child(new_project("projects-first", cx).primary())
            });
            return div().size_full().child(page.children(first));
        }
        let field = self.projects.naming.as_ref().map(|(input, _)| {
            div()
                .flex_none()
                .pb(tokens::SPACE_8)
                .debug_selector(|| "projects-name".into())
                .child(Input::new(input))
        });
        let lines = self.lines(shown);
        let heads = matches!(lines.first(), Some(ProjectLine::Head(..)));
        let key = |line: &ProjectLine| match line {
            ProjectLine::Head(state, _) => format!("head:{}", state.label()),
            ProjectLine::Project(at) => format!("project:{}", shown.list[*at].name),
        };
        let rows = lines.iter().map(|line| (key(line), None)).collect();
        let cursor = self.projects.cursor.as_ref();
        let at = lines
            .iter()
            .position(|l| matches!(l, ProjectLine::Project(at) if cursor == Some(&shown.list[*at].name)));
        self.projects.list.set(rows, at);
        let last = lines.iter().rev().find_map(|line| match line {
            ProjectLine::Project(at) => Some(shown.list[*at].clone()),
            ProjectLine::Head(..) => None,
        });
        let all = shown.clone();
        let list = self
            .projects
            .list
            .view(cx.processor(move |b: &mut Self, at: usize, _, cx| match lines[at] {
                ProjectLine::Head(state, n) => b.head_line(state, n, at == 0, cx),
                ProjectLine::Project(i) => b.project_line(&all.list[i], heads, cx),
            }));
        let rows = div()
            .relative()
            .flex_1()
            .min_h_0()
            // Before the rows see the move, so the place is after the last one while the pointer is under them all.
            .on_drag_move(cx.listener(move |b, e: &DragMoveEvent<ProjectDrag>, _, cx| {
                let p = e.event.position;
                b.projects.dragging = e.bounds.contains(&p);
                b.projects.over = None;
                if b.projects.dragging {
                    let state = b.state_of(&e.drag(cx).0, cx);
                    let last = last.as_ref().filter(|l| Some(l.progress.state) == state);
                    b.projects.over = last.map(|l| (l.name.clone(), true));
                    b.projects.list.scroll_by(nudge(p.y, e.bounds.top(), e.bounds.bottom()));
                }
                cx.notify();
            }))
            .on_drop(cx.listener(|b, d: &ProjectDrag, _, cx| b.drop_project(d, cx)))
            .child(list)
            .child(thin("projects-bar", self.projects.list.bar(), &c));
        let body = div().flex().flex_col().size_full().children(field).child(rows);
        div().size_full().child(page.child(body))
    }

    fn head_line(&self, state: State, n: usize, first: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut head = GroupHeader::new(format!("projects-{}", state.label()), state.label());
        if state == State::Done {
            let open = self.finished_show(&self.shown(cx));
            head = head.count(n).on_fold(
                open,
                cx.listener(move |b, _, _, cx| {
                    b.projects.finished = Some(!open);
                    cx.notify();
                }),
            );
        }
        div()
            .when(!first, |d| d.pt(tokens::SPACE_16))
            .pb(tokens::SPACE_2)
            .child(head)
            .on_drag_move(cx.listener(|b, e: &DragMoveEvent<ProjectDrag>, _, _| {
                if e.bounds.contains(&e.event.position) {
                    b.projects.over = None;
                }
            }))
            .into_any_element()
    }

    fn project_line(&self, p: &Project, headed: bool, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let on = self.projects.cursor.as_ref() == Some(&p.name);
        let (name, state) = (p.name.clone(), p.progress.state);
        let about = p.row.as_ref().map_or("", |r| text(r, "text"));
        let about = about.lines().next().unwrap_or_default().to_owned();
        let end = if headed {
            p.progress.count()
        } else {
            state.label().to_owned()
        };
        let words = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(tokens::SPACE_12)
            .child(
                div()
                    .min_w_0()
                    // What it is for gives way first.
                    .when(!about.is_empty(), |d| d.flex_none().max_w(relative(0.7)))
                    .text_color(c.fg_strong)
                    .child(kit::cut(p.name.clone())),
            )
            .children(
                (!about.is_empty()).then(|| div().flex_1().min_w_0().text_color(c.fg_muted).child(kit::cut(about))),
            );
        let row = kit::row(SharedString::from(format!("project-{name}")), &c)
            .debug_selector(|| format!("project-{name}"))
            .aria_label(name.clone())
            .min_h(tokens::H_LIST)
            .py(tokens::SPACE_4)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .when(on, |d| kit::picked(d, false, &c))
            .child(quiet_mark(&p.progress, &c))
            .child(words)
            .child(kit::end(end, c.fg_muted))
            .on_drag(ProjectDrag(name.clone()), |d, _, _, cx| {
                let name = d.0.clone();
                cx.new(|_| kit::Dragged::new(name))
            })
            .on_click(cx.listener({
                let name = name.clone();
                move |b, _, window, cx| b.open_project(name.clone(), window, cx)
            }));
        let row = menu::on_right_click(&p.name, row, Rc::new(self.project_menu(&p.name, cx)));
        let over = cx.has_active_drag().then_some(self.projects.over.as_ref()).flatten();
        let after = over.filter(|(at, _)| *at == p.name).map(|(_, after)| *after);
        let edge = after.map(|after| {
            let line = div().absolute().left_0().right_0().h(tokens::SPACE_2).bg(c.accent);
            if after { line.bottom_0() } else { line.top_0() }
        });
        div()
            .relative()
            .pb(tokens::SPACE_2)
            .child(row)
            .children(edge)
            .on_drag_move(cx.listener(move |b, e: &DragMoveEvent<ProjectDrag>, _, cx| {
                let p = e.event.position;
                if b.projects.dragging && e.bounds.contains(&p) {
                    // A status comes from the tasks, so a project only moves among those with its own.
                    let same = b.state_of(&e.drag(cx).0, cx) == Some(state);
                    b.projects.over = same.then(|| (name.clone(), p.y > e.bounds.center().y));
                }
            }))
            .into_any_element()
    }

    fn project_el(&mut self, name: &str, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let root = if self.projects.on { "Projects" } else { "Board" };
        let path = Breadcrumbs::new("project-path")
            .step(root, on(cx, |b, window, cx| b.close_project(window, cx)))
            .here(project_label(name).to_owned());
        let named = !name.is_empty();
        let more = named.then(|| menu::more("project-more", self.project_menu(name, cx)));
        let head = kit::page_bar(&c).child(div().min_w_0().child(path)).children(more);
        let open: Vec<Card> = table_tasks(shown).cloned().collect();
        let done = done_tasks(shown);
        let shows = self.done_shows(shown);
        let n = open.len();
        let mut lines: Vec<Line> = vec![Line::Top];
        let last = n + if done.is_empty() {
            0
        } else {
            1 + if shows { done.len() } else { 0 }
        };
        let task = |i: usize, card: &Card| Line::Task(Box::new(card.clone()), i == 0, i + 1 == last);
        lines.extend(open.iter().enumerate().map(|(i, card)| task(i, card)));
        if !done.is_empty() {
            lines.push(Line::Done(shows, n == 0, n + 1 == last));
            let rows = done.iter().filter(|_| shows).enumerate();
            lines.extend(rows.map(|(i, card)| task(n + 1 + i, card)));
        }
        if last == 0 {
            lines.push(Line::Empty);
        }
        lines.push(Line::End);
        let title = self.projects.title.input.focus_handle(cx);
        let rows = lines.iter().map(|l| match l {
            Line::Top => ("head".to_owned(), named.then(|| title.clone())),
            Line::Task(card, ..) => (format!("task:{}", card.id), None),
            Line::Done(..) => ("done".to_owned(), None),
            Line::Empty => ("empty".to_owned(), None),
            Line::End => ("end".to_owned(), None),
        });
        let at = lines
            .iter()
            .position(|l| matches!(l, Line::Task(card, ..) if self.cursor.as_ref() == Some(&card.id)));
        self.projects.tasks.set(rows.collect(), at);
        let (lines, build) = (Rc::new(lines), named && n > 0);
        let list = self
            .projects
            .tasks
            .view(cx.processor(move |b: &mut Self, at: usize, _, cx| {
                b.project_row(&lines[at], named, build, last > 0, cx).into_any_element()
            }));
        div().flex().flex_col().size_full().child(head).child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(list)
                .child(thin("project-bar", self.projects.tasks.bar(), &c)),
        )
    }

    fn project_row(&self, line: &Line, named: bool, build: bool, any: bool, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let row = match line {
            Line::Top => self.project_top(named, build, any, cx),
            Line::Task(card, first, last) => {
                let row = TaskRow {
                    name: "project-task",
                    card,
                    under: None,
                    end: Some(column_label(card.column).to_owned()),
                    on: self.cursor.as_ref() == Some(&card.id),
                    ends: (*first, *last),
                };
                self.task_row(row, &c, cx)
            }
            Line::Done(open, first, last) => {
                let open = *open;
                done_row("project-done", open, (*first, *last), &c, cx, move |b, _, cx| {
                    b.projects.done = Some(!open);
                    cx.notify();
                })
            }
            Line::Empty => {
                let new = self.new_in_project(Button::primary, cx);
                div()
                    .child(kit::empty_state(
                        "project",
                        "No tasks in this project",
                        "A task here is something you want built.",
                        &c,
                    ))
                    .child(foot([new]))
            }
            Line::End => div().h(tokens::SPACE_48),
        };
        in_home(row, px(0.))
    }

    fn new_in_project(&self, look: Look, cx: &mut Context<Self>) -> AnyElement {
        press("project-new-task", "New task", look, false, cx, |b, window, cx| {
            b.new_task(FIRST_COLUMN, window, cx);
        })
    }

    // The name, what the project is for and what can be done with it.
    fn project_top(&self, named: bool, build: bool, any: bool, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let field = |id: &'static str, field: Textarea, cx: &mut Context<Self>| {
            div()
                .debug_selector(|| id.into())
                // Enter saves the field and leaves it.
                .capture_action(cx.listener(|b, _: &Enter, window, cx| {
                    cx.stop_propagation();
                    b.left_field(window, cx);
                    b.focus.focus(window, cx);
                }))
                .child(plain(field))
        };
        let words = if named {
            let title = Textarea::new(&self.projects.title.input)
                .text_size(tokens::TEXT_PAGE_TITLE)
                .line_height(tokens::LINE_TITLE)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong);
            let summary = Textarea::new(&self.projects.summary.input).text_color(c.fg_muted);
            div()
                .child(field("project-title", title, cx))
                .child(field("project-summary", summary, cx).mt(tokens::SPACE_6))
        } else {
            div().child(kit::item_title(NO_PROJECT, &c))
        };
        let build = build.then(|| press("project-build", "Build", edged, false, cx, |b, _, cx| b.build(cx)));
        // Without tasks the button stands under what says so.
        let new = any.then(|| self.new_in_project(edged, cx));
        div()
            .pt(tokens::SPACE_32)
            .pb(tokens::SPACE_24)
            .child(words)
            .children(any.then(|| foot(build.into_iter().chain(new))))
    }
}
