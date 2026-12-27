// The parts of a page about work: a board, groups of rows, what is known of a thing, filters and what can be picked.
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Div, SharedString, div, px};
use serde::Deserialize;
use tilework_gpui::menu::Entry;
use tilework_gpui::prelude::*;

use crate::parts::{Ids, Line, Mood, icon};

// How high a board is on a page that has more under it.
const BOARD_H: f32 = 420.;
const PICKER_W: f32 = 280.;
const FACT_W: f32 = 96.;

/// One thing known of a row, card or page.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    // What it is, for one of the facts of a page.
    #[serde(default)]
    name: String,
    text: String,
    icon: Option<String>,
    #[serde(default)]
    tone: Mood,
    // A ring in place of the icon, filled as far as this part of 1.
    done: Option<f32>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    title: String,
    icon: Option<String>,
    #[serde(default)]
    tone: Mood,
    count: Option<usize>,
    #[serde(default)]
    tinted: bool,
    rows: Vec<Line>,
    // What the last line says when there are more.
    more: Option<String>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lanes {
    lanes: Vec<Column>,
    // The one the phone shows, which has no room for them beside each other.
    #[serde(default)]
    on: usize,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Column {
    title: String,
    icon: Option<String>,
    #[serde(default)]
    tone: Mood,
    count: Option<usize>,
    #[serde(default)]
    cards: Vec<Card>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Card {
    title: String,
    meta: Option<String>,
    #[serde(default)]
    props: Vec<Fact>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct On {
    name: String,
    is: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pill {
    name: String,
    count: Option<usize>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Values {
    title: String,
    // The words in its search field, for a long list.
    search: Option<String>,
    values: Vec<Value>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Value {
    name: String,
    icon: Option<String>,
    #[serde(default)]
    tone: Mood,
    #[serde(default)]
    on: bool,
}

fn icons<'a>(names: impl IntoIterator<Item = &'a Option<String>>) -> Result<(), String> {
    names.into_iter().flatten().try_for_each(|name| icon(name))
}

pub fn check_facts(facts: &[Fact]) -> Result<(), String> {
    icons(facts.iter().map(|f| &f.icon))
}

impl Fact {
    pub fn draw(&self, ids: &Ids, c: &Colors) -> Prop {
        let prop = Prop::new(ids.next(), self.text.clone());
        match (&self.done, &self.icon) {
            (Some(done), _) => prop.done(*done),
            (None, Some(name)) => prop.mark(name.clone(), Tone::from(self.tone).color(c)),
            (None, None) => prop,
        }
    }
}

pub fn props(facts: &[Fact], ids: &Ids, c: &Colors) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(tokens::SPACE_4)
        .children(facts.iter().map(|f| f.draw(ids, c)))
}

pub fn facts(facts: &[Fact], ids: &Ids, c: &Colors) -> Div {
    let line = |f: &Fact| {
        let name = div()
            .flex_none()
            .w(px(FACT_W))
            .text_color(c.fg_muted)
            .child(f.name.clone());
        div()
            .flex()
            .items_center()
            .min_h(tokens::H_LIST)
            .child(name)
            .child(f.draw(ids, c).on_click(|_, _, _| ()))
    };
    div()
        .flex()
        .flex_col()
        .text_size(tokens::TEXT_SMALL)
        .children(facts.iter().map(line))
}

impl Group {
    pub fn check(&self) -> Result<(), String> {
        icons([&self.icon])?;
        self.rows.iter().try_for_each(Line::check)
    }

    pub fn draw(&self, ids: &Ids, c: &Colors) -> Div {
        let head = GroupHeader::new(ids.next(), self.title.clone());
        let head = match &self.icon {
            Some(name) => head.mark(name.clone(), Tone::from(self.tone).color(c)),
            None => head,
        };
        let head = self.count.into_iter().fold(head, GroupHeader::count);
        let head = if self.tinted { head.tinted() } else { head };
        let row = |line: &Line| {
            let row = kit::row(ids.next(), c)
                .min_h(tokens::H_LIST)
                .py(tokens::SPACE_4)
                .px(tokens::SPACE_8)
                .rounded(tokens::R_CONTROL);
            line.fill(row, ids, c)
        };
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_2)
            .child(head)
            .children(self.rows.iter().map(row))
            .children(self.more.as_ref().map(|words| {
                let flush = self.rows.iter().all(Line::bare);
                let left = if flush {
                    tokens::SPACE_8
                } else {
                    tokens::SPACE_8 + kit::ROW_PAD + tokens::ICON_ROW
                };
                kit::more_row(ids.next(), words.clone(), c).pl(left)
            }))
    }
}

impl Lanes {
    pub fn check(&self) -> Result<(), String> {
        if self.on >= self.lanes.len() {
            let n = self.lanes.len();
            return Err(format!(
                "\"on\" is {}, and there are {n} lanes, counted from 0.",
                self.on
            ));
        }
        icons(self.lanes.iter().map(|l| &l.icon))?;
        let mut cards = self.lanes.iter().flat_map(|l| &l.cards);
        cards.try_for_each(|card| check_facts(&card.props))
    }

    // `full` when it has the rest of the page to itself.
    pub fn draw(&self, full: bool, ids: &Ids, c: &Colors) -> Div {
        let card = |card: &Card| {
            let drawn = BoardCard::new(ids.next(), card.title.clone()).on_click(|_, _, _| ());
            let drawn = card.meta.iter().cloned().fold(drawn, BoardCard::meta);
            card.props.iter().map(|f| f.draw(ids, c)).fold(drawn, BoardCard::prop)
        };
        let lane = |l: &Column| {
            let lane = Lane::new(ids.next(), l.title.clone()).cards(l.cards.iter().map(card));
            let lane = match &l.icon {
                Some(name) => lane.mark(name.clone(), Tone::from(l.tone).color(c)),
                None => lane,
            };
            l.count.into_iter().fold(lane, Lane::count).on_add("Add", |_, _, _| ())
        };
        let board = self
            .lanes
            .iter()
            .map(lane)
            .fold(Board::new(ids.next(), "Board"), Board::lane);
        let room = if full {
            div().flex_1().min_h_0()
        } else {
            div().h(px(BOARD_H))
        };
        room.w_full().child(board)
    }
}

pub fn filters(on: &[On], ids: &Ids) -> AnyElement {
    let bar = FilterBar::new(ids.next(), "Filters")
        .offer(vec![Entry::new("Another", "", |_, _| ())])
        .on_clear(|_, _, _| ());
    on.iter()
        .map(|f| {
            Filter::new(ids.next(), f.name.clone())
                .how("is", vec![])
                .values(f.is.clone(), vec![])
                .on_remove(|_, _, _| ())
        })
        .fold(bar, FilterBar::filter)
        .into_any_element()
}

pub fn pills(of: &[Pill], on: usize, id: SharedString) -> AnyElement {
    let pill = |p: &Pill| p.count.into_iter().fold(Choice::new(p.name.clone()), Choice::count);
    Choices::pills(id, "", of.iter().map(pill), on).into_any_element()
}

impl Values {
    pub fn check(&self) -> Result<(), String> {
        icons(self.values.iter().map(|v| &v.icon))
    }

    pub fn draw(&self, ids: &Ids, c: &Colors) -> Div {
        let search = self.search.as_ref().map(|words| {
            div()
                .px(tokens::SPACE_8)
                .py(tokens::SPACE_6)
                .border_b_1()
                .border_color(c.border)
                .text_color(c.fg_muted)
                .child(words.clone())
        });
        let value = |v: &Value| {
            kit::row(ids.next(), c)
                .min_h(tokens::H_LIST)
                .py_0()
                .px(tokens::SPACE_8)
                .rounded(tokens::R_CONTROL)
                .children(
                    v.icon
                        .as_ref()
                        .map(|name| kit::icon(name, tokens::ICON_ROW, Tone::from(v.tone).color(c))),
                )
                .child(kit::lines(v.name.clone(), None, c))
                .children(v.on.then(|| kit::icon("check", tokens::ICON_ROW, c.fg)))
        };
        let card = div()
            .w(px(PICKER_W))
            .max_w_full()
            .rounded(tokens::R_CARD)
            .border_1()
            .border_color(c.border_strong)
            .bg(c.surf_overlay)
            .text_size(tokens::TEXT_SMALL)
            .children(search)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .p(tokens::SPACE_4)
                    .children(self.values.iter().map(value)),
            );
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(kit::section(self.title.clone(), c))
            .child(card)
    }
}
