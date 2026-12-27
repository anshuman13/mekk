// How the Projects page draws, and the page of one project: what is written about it, or its tasks, with its properties at
// the side.
use std::rc::Rc;

use gpui_kit::component::input::{Enter, Input, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Breadcrumbs, Button, Choices, GroupHeader, IconButton};

use super::bar::{bar_row, page, page_head};
use super::display::display_projects;
use super::looks::{ProjectLine, state_key};
use super::projects::{ProjectDrag, ROW_H};
use super::rules::{Card, FIRST_COLUMN, Progress, Project, State, project_label};
use super::task_view::plain;
use super::view::{nudge, thin};
use super::{Board, Shown};
use crate::hub::lead::foot;
use crate::theme::Colors;
use crate::theme::press::on;
use crate::theme::{Theme, kit, menu, tokens};

const TASKS_W: Pixels = px(70.);
const STATUS_W: Pixels = px(86.);
const SIDE_W: Pixels = px(396.);
const SIDE_NARROW_W: Pixels = px(300.);
const NARROW: Pixels = px(1050.);
// What is written about a project: its width, and the room at its left.
const TEXT_W: Pixels = px(745.);
const TILE: Pixels = px(36.);
const LABEL_W: Pixels = px(95.);
const PROPERTY_H: Pixels = px(36.);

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
        State::Going => c.mark_going,
        State::Done => c.mark_done,
    };
    kit::icon(name, tokens::ICON_ROW, color)
}

// The status of a project: its mark and the word.
fn state_el(p: &Progress, c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_strong)
        .child(project_mark(p, c))
        .child(p.state.label())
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
        let new = (!empty || failed).then(|| new_project("projects-new", cx).icon("add").quiet().round());
        let head = page_head(&c)
            .child(kit::icon("cube", tokens::ICON, c.fg_muted))
            .child("Projects")
            .child(div().flex_1())
            .children(new);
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
            return page().child(head).children(first);
        }
        let views = Choices::pills("projects-views", "Views", ["All projects"], Some(0));
        let bar = bar_row()
            .child(views)
            .child(div().flex_1())
            .child(self.display_el(display_projects, cx));
        let field = self.projects.naming.as_ref().map(|(input, _)| {
            div()
                .flex_none()
                .px(tokens::SPACE_8)
                .pb(tokens::SPACE_8)
                .debug_selector(|| "projects-name".into())
                .child(Input::new(input))
        });
        let listing = &self.look.listing;
        let names = div()
            .flex()
            .flex_none()
            .items_center()
            .h(tokens::H_LIST)
            .pl(px(46.))
            .pr(px(38.))
            .text_size(tokens::TEXT_SMALL)
            .text_color(c.fg_muted)
            .child(div().flex_1().child("Name"))
            .children(listing.tasks.then(|| div().w(TASKS_W).text_right().child("Tasks")))
            .children(
                listing
                    .status
                    .then(|| div().w(STATUS_W).ml(tokens::SPACE_16).child("Status")),
            );
        let lines = self.lines(shown);
        let key = |line: &ProjectLine| match line {
            ProjectLine::Head(state, _) => state_key(*state),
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
                ProjectLine::Head(state, n) => b.head_line(state, n, cx),
                ProjectLine::Project(i) => b.project_line(&all.list[i], cx),
            }));
        let rows = div()
            .relative()
            .flex_1()
            .min_h_0()
            // Before the rows see the move, so the place is after the last one while the pointer is under them all.
            .on_drag_move(cx.listener(move |b, e: &DragMoveEvent<ProjectDrag>, _, cx| {
                let p = e.event.position;
                b.projects.dragging = e.bounds.contains(&p) && !b.look.listing.by_name;
                b.projects.over = None;
                if b.projects.dragging {
                    let state = b.state_of(&e.drag(cx).0, cx);
                    let last = last.as_ref().filter(|l| state.is_some_and(|s| b.is_among(l, s)));
                    b.projects.over = last.map(|l| (l.name.clone(), true));
                    b.projects.list.scroll_by(nudge(p.y, e.bounds.top(), e.bounds.bottom()));
                }
                cx.notify();
            }))
            .on_drop(cx.listener(|b, d: &ProjectDrag, _, cx| b.drop_project(d, cx)))
            .child(list)
            .child(thin("projects-bar", self.projects.list.bar(), &c));
        page().child(head).child(bar).children(field).child(names).child(rows)
    }

    fn head_line(&self, state: State, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let key = state_key(state);
        let open = !self.look.folded.contains(&key);
        let fold = on(cx, move |b, _, cx| {
            b.relook(
                |look| match look.folded.iter().position(|k| *k == key) {
                    Some(at) => {
                        look.folded.remove(at);
                    }
                    None => look.folded.push(key.clone()),
                },
                cx,
            );
        });
        let head = GroupHeader::new(format!("projects-{}", state.label()), state.label())
            .count(n)
            .on_fold(open, move |_, window, cx| fold(window, cx));
        div()
            .px(tokens::SPACE_8)
            .pb(tokens::SPACE_2)
            .child(head)
            .on_drag_move(cx.listener(|b, e: &DragMoveEvent<ProjectDrag>, _, _| {
                if e.bounds.contains(&e.event.position) {
                    b.projects.over = None;
                }
            }))
            .into_any_element()
    }

    fn project_line(&self, p: &Project, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let here = self.projects.cursor.as_ref() == Some(&p.name);
        let (name, listing, hover) = (p.name.clone(), &self.look.listing, c.background_row_hover);
        let tasks = listing.tasks.then(|| {
            div()
                .w(TASKS_W)
                .text_right()
                .text_color(c.fg_muted)
                .child(p.progress.total.to_string())
        });
        let status = listing.status.then(|| {
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_8)
                .w(STATUS_W)
                .ml(tokens::SPACE_16)
                .child(project_mark(&p.progress, &c))
                .child(format!("{}%", p.progress.percent()))
        });
        let row = div()
            .id(SharedString::from(format!("project-{name}")))
            .debug_selector(|| format!("project-{name}"))
            .role(Role::ListItem)
            .aria_label(name.clone())
            .flex()
            .items_center()
            .h(ROW_H)
            .pl(px(38.))
            .pr(px(30.))
            .rounded(tokens::R_CONTROL)
            .text_size(tokens::TEXT_SMALL)
            .when(here, |d| d.bg(hover))
            .hover(move |d| d.bg(hover))
            .child(kit::icon("cube", tokens::ICON_ROW, c.fg_muted).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(tokens::SPACE_12)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(kit::cut(p.name.clone())),
            )
            .children(tasks)
            .children(status)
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
            let line = div()
                .absolute()
                .left(tokens::SPACE_8)
                .right(tokens::SPACE_8)
                .h(tokens::SPACE_2)
                .bg(c.primary);
            if after { line.bottom_0() } else { line.top_0() }
        });
        let me = p.clone();
        div()
            .relative()
            .px(tokens::SPACE_8)
            .child(row)
            .children(edge)
            .on_drag_move(cx.listener(move |b, e: &DragMoveEvent<ProjectDrag>, _, cx| {
                let p = e.event.position;
                if b.projects.dragging && e.bounds.contains(&p) {
                    let state = b.state_of(&e.drag(cx).0, cx);
                    let here = state.is_some_and(|s| b.is_among(&me, s));
                    b.projects.over = here.then(|| (me.name.clone(), p.y > e.bounds.center().y));
                }
            }))
            .into_any_element()
    }

    fn project_el(&mut self, name: &str, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let (root, named) = (if self.projects.on { "Projects" } else { "Board" }, !name.is_empty());
        let path = Breadcrumbs::new("project-path")
            .step(root, on(cx, |b, window, cx| b.close_project(window, cx)))
            .here(project_label(name).to_owned());
        let more = named.then(|| menu::more("project-more", self.project_menu(name, cx)));
        let head = page_head(&c).child(div().min_w_0().child(path)).children(more);
        let (on_tasks, side) = (self.projects.on_tasks, self.projects.side && named);
        let me = cx.weak_entity();
        let tabs = Choices::pills("project-tabs", "Parts", ["Overview", "Tasks"], usize::from(on_tasks)).on_pick(
            move |i, _, cx| {
                let on_tasks = *i == 1;
                let _ = me.update(cx, |b, cx| {
                    b.save_project(cx);
                    b.projects.on_tasks = on_tasks;
                    cx.notify();
                });
            },
        );
        let turn = on(cx, |b, _, cx| {
            b.projects.side = !b.projects.side;
            cx.notify();
        });
        let bar = named.then(|| {
            bar_row().child(tabs).child(div().flex_1()).child(
                IconButton::new("project-side", "Properties", "layout-sidebar-right")
                    .round()
                    .on(side)
                    .on_click(move |_, window, cx| turn(window, cx)),
            )
        });
        let body = if !on_tasks {
            self.overview_el(shown, &c, cx)
        } else if shown.groups.is_empty() {
            let new = on(cx, |b, window, cx| b.new_task(FIRST_COLUMN, window, cx));
            let new = Button::new("project-new-task", "New task")
                .primary()
                .on_click(move |_, window, cx| new(window, cx));
            div()
                .flex_1()
                .px(tokens::SPACE_16)
                .child(kit::empty_state(
                    "cube",
                    "No tasks in this project",
                    "A task here is something you want built.",
                    &c,
                ))
                .child(foot([new.into_any_element()]))
        } else {
            let look = self.projects.look.clone();
            self.groups_el(&shown.groups, &self.projects.tasks, &look, 0, cx)
        };
        let side = side.then(|| self.side_el(name, shown, &c, cx));
        let two = div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(div().flex().flex_col().flex_1().min_w_0().child(body))
            .children(side);
        page().child(head).children(bar).child(two).child(self.picked_bar(cx))
    }

    // The name, what the project is for, its status and the description.
    fn overview_el(&self, shown: &Shown, c: &Colors, cx: &mut Context<Self>) -> Div {
        // Enter saves a field of one thought and leaves it.
        let field = |id: &'static str, field: Textarea, cx: &mut Context<Self>| {
            div()
                .debug_selector(|| id.into())
                .capture_action(cx.listener(|b, _: &Enter, window, cx| {
                    cx.stop_propagation();
                    b.left_field(window, cx);
                    b.focus.focus(window, cx);
                }))
                .child(plain(field))
        };
        let p = &self.projects;
        let title = Textarea::new(&p.title.input)
            .text_size(tokens::TEXT_PAGE_TITLE)
            .line_height(tokens::LINE_TITLE)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c.fg_strong);
        let words = |input: &Entity<_>| {
            Textarea::new(input)
                .text_size(tokens::TEXT_READING)
                .line_height(tokens::LINE_READING)
        };
        let (summary, about) = (words(&p.summary.input), words(&p.about.input));
        let name = p.open.as_deref().unwrap_or_default();
        let project = shown.list.iter().find(|p| p.name == name);
        let status = project.map(|p| {
            div().flex().mt(tokens::SPACE_16).child(
                state_el(&p.progress, c)
                    .h(tokens::H_CONTROL)
                    .pl(tokens::SPACE_8)
                    .pr(tokens::SPACE_12)
                    .rounded_full()
                    .border_1()
                    .border_color(c.border_card)
                    .bg(c.field),
            )
        });
        let tile = div()
            .flex()
            .items_center()
            .justify_center()
            .size(TILE)
            .mb(tokens::SPACE_12)
            .rounded(tokens::R_CONTROL)
            .bg(c.background_hover)
            .child(kit::icon("cube", px(22.), c.fg_muted));
        let column = div()
            .flex_1()
            .min_w_0()
            .max_w(TEXT_W)
            .child(tile)
            .child(field("project-title", title, cx))
            .child(field("project-summary", summary, cx).mt(tokens::SPACE_4))
            .children(status)
            .child(
                div()
                    .mt(px(36.))
                    .mb(tokens::SPACE_12)
                    .text_size(tokens::TEXT_SMALL)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_muted)
                    .child("Description"),
            )
            .child(div().debug_selector(|| "project-about".into()).child(plain(about)));
        let left = if self.room < NARROW { px(60.) } else { px(135.) };
        div().flex_1().min_h_0().child(
            div()
                .id("project-overview")
                .size_full()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .child(div().flex().pl(left).pr(px(60.)).pt(px(64.)).pb(px(40.)).child(column)),
        )
    }

    // The properties of a project, and how far it is.
    fn side_el(&self, name: &str, shown: &Shown, c: &Colors, cx: &mut Context<Self>) -> Div {
        let Some(project) = shown.list.iter().find(|p| p.name == name) else {
            return div();
        };
        let own = |card: &&Card| card.parent.is_none() && card.project.as_deref() == Some(name);
        let started = shown
            .cards
            .iter()
            .filter(own)
            .filter(|card| card.column == "building")
            .count();
        let row = |label: &'static str, value: AnyElement| {
            div()
                .flex()
                .items_center()
                .h(PROPERTY_H)
                .child(div().w(LABEL_W).text_color(c.fg_muted).child(label))
                .child(value)
        };
        let count = |label: &'static str, n: usize| {
            let n = div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(n.to_string());
            row(label, n.into_any_element())
        };
        let progress = &project.progress;
        let status = row("Status", state_el(progress, c).into_any_element());
        let counts = [
            count("Scope", progress.total),
            count("Started", started),
            count("Completed", progress.done),
        ];
        let width = if self.room < NARROW { SIDE_NARROW_W } else { SIDE_W };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(tokens::SPACE_8)
            .w(width)
            .pr(tokens::SPACE_8)
            .text_size(tokens::TEXT_SMALL)
            .child(self.side_card(0, "Properties", vec![status], c, cx))
            .child(self.side_card(1, "Progress", counts.into(), c, cx))
    }

    fn side_card(&self, at: usize, label: &'static str, rows: Vec<Div>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let folded = self.projects.folded[at];
        let arrow = if folded { "triangle-right" } else { "triangle-down" };
        let head = div()
            .id(label)
            .flex()
            .items_center()
            .gap(tokens::SPACE_6)
            .h(tokens::H_LIST)
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.fg_muted)
            .cursor_pointer()
            .child(label)
            .child(kit::icon(arrow, tokens::ICON_SMALL, c.fg_muted))
            .on_click(cx.listener(move |b, _, _, cx| {
                b.projects.folded[at] = !folded;
                cx.notify();
            }));
        div()
            .px(tokens::SPACE_12)
            .py(tokens::SPACE_6)
            .rounded(tokens::R_CONTROL)
            .border_1()
            .border_color(c.border)
            .bg(c.background_lane_card)
            .child(head)
            .children((!folded).then_some(rows).into_iter().flatten())
    }
}
