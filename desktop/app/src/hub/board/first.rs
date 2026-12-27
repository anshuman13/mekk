// The first page of the Board: the one thing that waits for you, the tasks in progress and the projects.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use serde::Deserialize;
use tilework_gpui::Button;

use super::projects_view::{state_el, table_head};
use super::rules::{Card, Project, column_label, first_idea, project_label};
use super::view::{status_mark, thin, titled};
use super::{Board, Shown};
use crate::hub::home::OpenElsewhere;
use crate::hub::lead::{foot, part, words};
use crate::hub::long::{LongList, card_row, in_home};
use crate::shell::away;
use crate::theme::Colors;
use crate::theme::press::press;
use crate::theme::{Rest, Theme, keys, kit, menu, tokens};

// More tasks in progress come with Show all.
const GOING: usize = 5;
const LOADING: usize = 6;

// A row of GET /api/board/waits: a build with a question, one that failed or is built, or a plan to read.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Wait {
    kind: String,
    head: String,
    text: String,
    button: String,
    chat: String,
    #[serde(default)]
    run: String,
    // The address of the Mac it is on, none for the one in use.
    from: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Waits {
    pub rows: Vec<Wait>,
}

// What the keys act on.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum At {
    Task(String),
    Project(String),
}

#[derive(Default)]
pub(super) struct First {
    // None until it was read for the first time.
    got: Option<Vec<Wait>>,
    reading: bool,
    // It changed while it was read.
    again: bool,
    rest: Rest,
    pub list: LongList,
    // Show all was pressed.
    pub all: bool,
    pub at: Option<At>,
}

enum Lead {
    Wait(Wait),
    Idea(Card),
}

impl Lead {
    fn head(&self) -> String {
        match self {
            Lead::Wait(w) => w.head.clone(),
            Lead::Idea(card) => format!("{} is a new idea", titled(card)),
        }
    }

    fn key(&self) -> String {
        match self {
            Lead::Wait(w) => format!("{}:{}", w.kind, w.chat),
            Lead::Idea(card) => format!("idea:{}", card.id),
        }
    }
}

enum Line {
    Title,
    Lead(Box<Lead>),
    Head(&'static str),
    Task(usize),
    All,
    Table,
    Project(usize),
    End,
}

// A row of a card with tasks: where it stands among them, its mark is the task's status.
pub(super) struct TaskRow<'a> {
    pub name: &'static str,
    pub card: &'a Card,
    pub under: Option<String>,
    pub end: Option<String>,
    pub on: bool,
    pub ends: (bool, bool),
}

impl Board {
    pub(super) fn read_waits(&mut self, cx: &mut Context<Self>) {
        if self.first.reading {
            self.first.again = true;
            return;
        }
        self.first.reading = true;
        let api = self.store.read(cx).api().clone();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.board_waits() }).await;
            // With another Mac in use this Board is gone, and so is what that one said.
            let _ = this.update(cx, |b, cx| {
                b.first.reading = false;
                // Without an answer what was read before stays.
                let next = got.ok().or_else(|| b.first.got.clone()).unwrap_or_default();
                if b.first.got.as_ref() != Some(&next) {
                    b.first.got = Some(next);
                    cx.notify();
                }
                if std::mem::take(&mut b.first.again) {
                    b.read_waits(cx);
                }
            });
        })
        .detach();
    }

    // Its button could not open anything while the Mac does not answer.
    fn lead(&self, shown: &Shown, cx: &App) -> Option<Lead> {
        if away::is(cx) || !self.store.read(cx).linked {
            return None;
        }
        let rows = self.first.got.as_ref()?;
        let first = rows.first().cloned().map(Lead::Wait);
        first.or_else(|| first_idea(&shown.cards).cloned().map(Lead::Idea))
    }

    pub(super) fn lead_head(&self, shown: &Shown, cx: &App) -> Option<String> {
        self.lead(shown, cx).map(|l| l.head())
    }

    fn follow_lead(&mut self, lead: &Lead, window: &mut Window, cx: &mut Context<Self>) {
        match lead {
            Lead::Wait(w) => cx.emit(OpenElsewhere {
                mac: w
                    .from
                    .clone()
                    .unwrap_or_else(|| self.store.read(cx).api().base().to_owned()),
                chat: w.chat.clone(),
                run: w.run.clone(),
            }),
            Lead::Idea(card) => self.open(&card.id, window, cx),
        }
    }

    fn lead_el(&self, lead: &Rc<Lead>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (line, label) = match &**lead {
            Lead::Wait(w) => (w.text.clone(), w.button.clone()),
            Lead::Idea(card) => {
                let line = match &card.project {
                    Some(project) => format!("Mekk found it while it built {project}."),
                    None => "Mekk found it during a build.".to_owned(),
                };
                (line, "Read it".to_owned())
            }
        };
        let rests = self.first.rest.of(&lead.key(), cx);
        let opens = lead.clone();
        let button = press("board-lead", label, Button::primary, rests, cx, move |b, window, cx| {
            b.follow_lead(&opens, window, cx);
        });
        words(lead.head(), line, c).child(foot([button]))
    }

    fn going<'a>(&self, shown: &'a Shown) -> &'a [Card] {
        let n = if self.first.all { shown.going.len() } else { GOING };
        &shown.going[..n.min(shown.going.len())]
    }

    pub(super) fn first_el(&self, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let page = div().relative().size_full();
        let reading = self.hub.read(cx).reading();
        if reading || (shown.cards.is_empty() && shown.list.is_empty()) {
            let body = if reading {
                kit::loading_lines("board-loading", LOADING)
            } else {
                self.empty_el(cx)
            };
            let title = in_home(self.title_el(&c, cx), tokens::SPACE_24);
            return page.child(title).child(in_home(body, tokens::SPACE_24));
        }
        let mut lines = vec![("title".to_owned(), Line::Title)];
        if let Some(lead) = self.lead(shown, cx) {
            lines.push((format!("lead:{}", lead.key()), Line::Lead(Box::new(lead))));
        }
        let going = self.going(shown);
        if !going.is_empty() {
            lines.push(("going".to_owned(), Line::Head("In progress")));
            let rows = going.iter().enumerate();
            lines.extend(rows.map(|(i, card)| (format!("task:{}", card.id), Line::Task(i))));
            if going.len() < shown.going.len() {
                lines.push(("all".to_owned(), Line::All));
            }
        }
        if !shown.first.is_empty() {
            lines.push(("projects".to_owned(), Line::Head("Projects")));
            lines.push(("table".to_owned(), Line::Table));
            let rows = shown.first.iter().enumerate();
            lines.extend(rows.map(|(i, p)| (format!("project:{}", p.name), Line::Project(i))));
        }
        lines.push(("end".to_owned(), Line::End));
        let at = self.first.at.as_ref().and_then(|at| {
            let is_at = |l: &Line| match (l, at) {
                (Line::Task(i), At::Task(id)) => shown.going[*i].id == *id,
                (Line::Project(i), At::Project(name)) => shown.first[*i].name == *name,
                _ => false,
            };
            lines.iter().position(|(_, l)| is_at(l))
        });
        let (names, lines): (Vec<_>, Vec<_>) = lines.into_iter().map(|(key, line)| ((key, None), line)).unzip();
        self.first.list.set(names, at);
        let lines: Vec<Rc<Line>> = lines.into_iter().map(Rc::new).collect();
        let shown = shown.clone();
        let list =
            self.first
                .list
                .view(cx.processor(move |b: &mut Self, at: usize, _, cx| {
                    b.first_line(&lines[at], &shown, cx).into_any_element()
                }));
        page.child(list)
            .child(thin("board-first-bar", self.first.list.bar(), &c))
    }

    fn first_line(&self, line: &Line, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let none = px(0.);
        match line {
            Line::Title => in_home(self.title_el(&c, cx), tokens::SPACE_24),
            Line::Lead(lead) => {
                let lead = Rc::new(match &**lead {
                    Lead::Wait(w) => Lead::Wait(w.clone()),
                    Lead::Idea(card) => Lead::Idea(card.clone()),
                });
                in_home(self.lead_el(&lead, &c, cx), tokens::SPACE_24)
            }
            Line::Head(label) => in_home(part(*label, &c).pb(tokens::SPACE_8), none),
            Line::Task(i) => {
                let (going, card) = (self.going(shown).len(), &shown.going[*i]);
                let last = *i + 1 == going && going == shown.going.len();
                let row = TaskRow {
                    name: "board-going",
                    card,
                    under: None,
                    end: card.project.clone(),
                    on: self.first.at == Some(At::Task(card.id.clone())),
                    ends: (*i == 0, last),
                };
                in_home(self.task_row(row, &c, cx), none)
            }
            Line::All => {
                let row = keys::stop(kit::row("board-all", &c), &c, cx)
                    .debug_selector(|| "board-all".into())
                    .text_color(c.fg_muted)
                    .child("Show all")
                    .on_click(cx.listener(|b, _, _, cx| {
                        b.first.all = true;
                        cx.notify();
                    }));
                let row = kit::round_ends(row, false, true).into_any_element();
                in_home(card_row(row, false, true, Some(kit::ROW_PAD), &c), none)
            }
            Line::Table => in_home(table_head(kit::ROW_PAD, &c), none),
            Line::Project(i) => {
                let ends = (*i == 0, *i + 1 == shown.first.len());
                in_home(self.first_project(&shown.first[*i], ends, &c, cx), none)
            }
            Line::End => div().h(tokens::SPACE_48),
        }
    }

    // The title of the page with what can be done on it.
    fn title_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        kit::title_bar("Board", None, c).children(self.acts_el(c, cx))
    }

    pub(super) fn task_row(&self, row: TaskRow, c: &Colors, cx: &mut Context<Self>) -> Div {
        let TaskRow {
            name,
            card,
            under,
            end,
            on,
            ends: (first, last),
        } = row;
        let (id, title) = (card.id.clone(), titled(card));
        let named = title.clone();
        let el = kit::row(SharedString::from(format!("{name}-{id}")), c)
            .debug_selector(|| format!("{name}-{named}"))
            .when(on, |d| kit::picked(d, false, c))
            .child(status_mark(card.column, c).flex_none())
            .child(kit::lines(title, under, c))
            .children(end.map(|end| kit::meta(end, c.fg_muted)))
            .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted).flex_none())
            .on_click(cx.listener(move |b, _, window, cx| b.open(&id, window, cx)));
        let el = kit::round_ends(el, first, last);
        let el = menu::on_right_click(&card.id, el, Rc::new(self.card_menu(card, c, cx)));
        card_row(el, first, last, Some(kit::ROW_PAD), c)
    }

    fn first_project(&self, p: &Project, ends: (bool, bool), c: &Colors, cx: &mut Context<Self>) -> Div {
        let (first, last) = ends;
        let on = self.first.at == Some(At::Project(p.name.clone()));
        let (name, label) = (p.name.clone(), p.label().to_owned());
        let named = label.clone();
        let row = kit::row(SharedString::from(format!("board-project-{name}")), c)
            .debug_selector(|| format!("board-project-{named}"))
            .when(on, |d| kit::picked(d, false, c))
            .child(kit::lines(label, None, c))
            .child(state_el(&p.progress, c))
            .on_click(cx.listener(move |b, _, window, cx| b.open_project(name.clone(), window, cx)));
        let mut row = kit::round_ends(row, first, last).into_any_element();
        if !p.name.is_empty() {
            row = menu::on_right_click(&p.name, row, Rc::new(self.project_menu(&p.name, cx)));
        }
        card_row(row, first, last, Some(kit::ROW_PAD), c)
    }

    fn stops(&self, shown: &Shown) -> Vec<At> {
        let tasks = self.going(shown).iter().map(|c| At::Task(c.id.clone()));
        tasks
            .chain(shown.first.iter().map(|p| At::Project(p.name.clone())))
            .collect()
    }

    pub(super) fn step_first(&mut self, dy: i32, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        let stops = self.stops(&shown);
        let at = self.first.at.as_ref().and_then(|at| stops.iter().position(|s| s == at));
        let to = match at {
            Some(i) => i.checked_add_signed(dy as isize),
            None => Some(0),
        };
        if let Some(next) = to.and_then(|to| stops.get(to)) {
            self.first.at = Some(next.clone());
        }
        self.first.list.ask();
        cx.notify();
    }

    pub(super) fn enter_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        match self.first.at.clone().filter(|at| self.stops(&shown).contains(at)) {
            Some(At::Task(id)) => self.open(&id, window, cx),
            Some(At::Project(name)) => self.open_project(name, window, cx),
            None => {}
        }
    }

    // What a chat reads of the list.
    pub(super) fn first_text(&self, shown: &Shown, cx: &App) -> crate::page_text::PageText {
        let mut page = crate::page_text::PageText::new("Board");
        if let Some(head) = self.lead_head(shown, cx) {
            page = page.fact("Waits for you", head);
        }
        let task = |c: &Card| {
            let project = project_label(c.project.as_deref().unwrap_or_default());
            format!("{} (id {}, {project})", c.title, c.id)
        };
        let project = |p: &Project| format!("{}: {}", p.label(), p.progress.state.label());
        page.list(column_label("building"), self.going(shown).iter().map(task))
            .list("Projects", shown.first.iter().map(project))
    }
}
