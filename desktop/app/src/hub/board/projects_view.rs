// How the Projects page draws, and the page of one project with its tasks.
use std::rc::Rc;

use gpui_kit::component::input::{Enter, Input, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::find::done_row;
use super::first::TaskRow;
use super::projects::{ProjectDrag, ROW_H, done_tasks, table_tasks};
use super::rules::{Card, FIRST_COLUMN, NO_PROJECT, Progress, Project, State, column_label, project_label};
use super::task_view::plain;
use super::view::{nudge, thin};
use super::{Board, Shown};
use crate::hub::lead::foot;
use crate::hub::long::in_home;
use crate::theme::Colors;
use crate::theme::press::{Look, edged, on, press};
use crate::theme::{Theme, kit, menu, tokens};
use tilework_gpui::{Breadcrumbs, Button};

const HEAD_H: Pixels = tokens::ROW_H;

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

fn line() -> Div {
    div()
        .flex()
        .items_center()
        .h(ROW_H)
        .mx(tokens::SPACE_8)
        .px(tokens::SPACE_12)
        .rounded(tokens::R_CONTROL)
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

fn name_el(name: String, c: &Colors) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg)
        .child(name)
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
            None => self.table_el(shown, cx),
        }
    }

    fn table_el(&mut self, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let naming = self.projects.naming.is_some();
        let empty = shown.list.is_empty() && !naming;
        // The line above the page says why nothing is here, so the button stays in the header.
        let failed = self.hub.read(cx).unsynced.is_some();
        let new = (!empty || failed).then(|| {
            kit::action("projects-new", "New project", "add", &c)
                .debug_selector(|| "projects-new".into())
                .on_click(cx.listener(|b, _, window, cx| b.name_new(window, cx)))
        });
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .h(tokens::H_ROW_TWO)
            .pl(tokens::SPACE_16)
            .pr(tokens::SPACE_16)
            .child(
                div()
                    .flex_1()
                    .text_size(tokens::TEXT_BODY)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child("Projects"),
            )
            .children(new);
        let page = div().flex().flex_col().size_full().child(head);
        let hub = self.hub.read(cx);
        if empty && hub.reading() {
            return page;
        }
        if empty {
            return page.children((!failed).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .gap(tokens::SPACE_16)
                    .pt(relative(0.25))
                    .px(tokens::SPACE_24)
                    .text_center()
                    .child("Put tasks that belong together in a project")
                    .child(
                        kit::primary("projects-first", "New project", "", &c)
                            .debug_selector(|| "projects-first".into())
                            .h(tokens::H_LIST)
                            .on_click(cx.listener(|b, _, window, cx| b.name_new(window, cx))),
                    )
            }));
        }
        let field = self.projects.naming.as_ref().map(|(input, _)| {
            line().flex_none().debug_selector(|| "projects-name".into()).child(
                div()
                    .flex_1()
                    .ml(-tokens::SPACE_8)
                    .child(Input::new(input).appearance(false)),
            )
        });
        let n = shown.list.len();
        let rows = shown
            .list
            .iter()
            .map(|p| (format!("project:{}", p.name), None))
            .collect();
        let at = shown
            .list
            .iter()
            .position(|p| self.projects.cursor.as_ref() == Some(&p.name));
        self.projects.list.set(rows, at);
        let all = shown.clone();
        let list = self
            .projects
            .list
            .view(cx.processor(move |b: &mut Self, at: usize, _, cx| b.project_line(&all.list[at], at, cx)));
        page.child(table_head(tokens::SPACE_8 + tokens::SPACE_12, &c).flex_none())
            .children(field)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    // Before the rows see the move, so the place is the end while the pointer is under them all.
                    .on_drag_move(cx.listener(move |b, e: &DragMoveEvent<ProjectDrag>, _, cx| {
                        let p = e.event.position;
                        b.projects.over = e.bounds.contains(&p).then_some(n);
                        if b.projects.over.is_some() {
                            b.projects.list.scroll_by(nudge(p.y, e.bounds.top(), e.bounds.bottom()));
                        }
                        cx.notify();
                    }))
                    .on_drop(cx.listener(|b, d: &ProjectDrag, _, cx| b.drop_project(d, cx)))
                    .child(list)
                    .child(thin("projects-bar", self.projects.list.bar(), &c)),
            )
            .children(self.fixes_el(&c, cx))
    }

    fn fixes_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let on = self.fixes?;
        let toggle = kit::toggle("projects-fixes", "Fix my failing checks", on, c)
            .on_click(cx.listener(move |b, _, _, cx| b.set_fixes(!on, cx)));
        let words = kit::lines(
            "Fix my failing checks",
            Some("A chat starts for each check that fails".into()),
            c,
        );
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens::SPACE_12)
                .px(tokens::SPACE_8 + tokens::SPACE_12)
                .py(tokens::SPACE_12)
                .border_t_1()
                .border_color(c.border)
                .child(div().flex_1().min_w_0().child(words))
                .child(toggle),
        )
    }

    fn project_line(&self, p: &Project, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let on = self.projects.cursor.as_ref() == Some(&p.name);
        let (hover, name) = (c.list_hover, p.name.clone());
        let row = line()
            .id(SharedString::from(format!("project-{name}")))
            .debug_selector(|| format!("project-{name}"))
            .cursor_pointer()
            .when(on, |d| kit::picked(d, false, &c))
            .when(!on, |d| d.hover(move |d| d.bg(hover)))
            .child(name_el(p.name.clone(), &c))
            .child(state_el(&p.progress, &c))
            .on_drag(ProjectDrag(name.clone()), |d, _, _, cx| {
                let name = d.0.clone();
                cx.new(|_| kit::Dragged::new(name))
            })
            .on_click(cx.listener(move |b, _, window, cx| b.open_project(name.clone(), window, cx)));
        let row = menu::on_right_click(&p.name, row, Rc::new(self.project_menu(&p.name, cx)));
        let over = cx.has_active_drag().then_some(self.projects.over).flatten();
        let last = at + 1 == self.shown(cx).list.len();
        let edge = |on: bool| {
            on.then(|| {
                let line = div().absolute().h(tokens::SPACE_2).bg(c.accent);
                line.left(tokens::SPACE_8).right(tokens::SPACE_8)
            })
        };
        div()
            .relative()
            .child(row)
            .children(edge(over == Some(at)).map(|d| d.top_0()))
            .children(edge(last && over == Some(at + 1)).map(|d| d.bottom_0()))
            .on_drag_move(cx.listener(move |b, e: &DragMoveEvent<ProjectDrag>, _, _| {
                let p = e.event.position;
                if b.projects.over.is_some() && e.bounds.contains(&p) {
                    b.projects.over = Some(at + usize::from(p.y > e.bounds.center().y));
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
