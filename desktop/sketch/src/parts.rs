// The words of a sketch and the part of Tilework each one draws. An unknown word is refused when the file is read.
use std::cell::Cell;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, AssetSource, Div, SharedString, Stateful, div, px, relative};
use serde::Deserialize;
use tilework_gpui::prelude::*;
use tilework_gpui::table::{self, Column, Row, Sort};
use tilework_gpui::{Assets, code_block, status_bar, status_item};

use crate::work::{self, Fact, Group, Lanes, On, Pill, Values};

/// Which app a sketch is for: that one draws it live, the other shows pictures of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum For {
    Desktop,
    Phone,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub app: For,
    #[serde(default)]
    side: Vec<Nav>,
    // The places of the app, as icons before the side.
    #[serde(default)]
    rail: Vec<Nav>,
    // Only the icons of the side.
    #[serde(default)]
    narrow: bool,
    // The page fills the window in place of a column in the middle, for a board or a long list.
    #[serde(default)]
    wide: bool,
    // The chat stands at the right of the page.
    #[serde(default)]
    chat: bool,
    // The pages in `side` are in a bar that floats, on the phone.
    #[serde(default)]
    #[expect(dead_code, reason = "android/sketch draws it")]
    floating: bool,
    // The line over the page: its name and its buttons.
    bar: Option<Head>,
    page: Vec<Part>,
    // The bar at the foot of the window.
    foot: Option<Foot>,
    // The same screen at other times, such as when it is empty.
    #[serde(default)]
    states: Vec<State>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    name: String,
    page: Vec<Part>,
    // Without one it has that of the screen.
    bar: Option<Head>,
    foot: Option<Foot>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Nav {
    name: String,
    icon: String,
    #[serde(default)]
    on: bool,
    #[serde(default)]
    count: usize,
    #[serde(default)]
    foot: bool,
    // The title over it and those after it with the same one.
    #[serde(default)]
    group: String,
    // The colour of its icon, a second line and a tag, for a side with a list of things in place of pages.
    #[serde(default)]
    tone: Mood,
    under: Option<String>,
    tag: Option<Label>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    text: String,
    #[serde(default)]
    tone: Mood,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Foot {
    #[serde(default)]
    left: Vec<Word>,
    #[serde(default)]
    right: Vec<Word>,
}

// A word in the foot, or only its icon.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Word {
    label: String,
    icon: Option<String>,
    #[serde(default)]
    narrow: bool,
    #[serde(default)]
    tone: Mood,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    title: String,
    under: Option<String>,
    // A button that goes back, before the title.
    #[serde(default)]
    back: bool,
    // The pages over this one, before the title.
    #[serde(default)]
    way: Vec<String>,
    #[serde(default)]
    end: Vec<Part>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    title: String,
    under: Option<String>,
    icon: Option<String>,
    // The colour of the icon.
    #[serde(default)]
    tone: Mood,
    // A tick box before the title.
    tick: Option<bool>,
    #[serde(default)]
    props: Vec<Fact>,
    end: Option<String>,
    #[serde(default, rename = "end-tone")]
    end_tone: Mood,
    // How many lines of a file were added and removed.
    lines: Option<(usize, usize)>,
    // It was read, so it steps back.
    #[serde(default)]
    read: bool,
    // A control at the end, such as a switch.
    control: Option<Box<Part>>,
    // The row opens something.
    #[serde(default)]
    opens: bool,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Look {
    #[default]
    Plain,
    Primary,
    Danger,
    Quiet,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mood {
    #[default]
    Neutral,
    Info,
    Ok,
    Warn,
    Err,
}

impl From<Mood> for Tone {
    fn from(mood: Mood) -> Tone {
        match mood {
            Mood::Neutral => Tone::Neutral,
            Mood::Info => Tone::Info,
            Mood::Ok => Tone::Ok,
            Mood::Warn => Tone::Warn,
            Mood::Err => Tone::Err,
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
enum Part {
    Title(Head),
    Text(String),
    Section {
        title: String,
        #[serde(default)]
        end: Vec<Part>,
        body: Vec<Part>,
    },
    List {
        rows: Vec<Line>,
        more: Option<String>,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Button {
        label: String,
        icon: Option<String>,
        #[serde(default)]
        look: Look,
        // It cannot be pressed now.
        #[serde(default)]
        off: bool,
    },
    IconButton {
        label: String,
        icon: String,
    },
    Switch(bool),
    Segments {
        of: Vec<String>,
        on: usize,
    },
    Tabs {
        of: Vec<String>,
        on: usize,
    },
    Tag {
        text: String,
        #[serde(default)]
        tone: Mood,
    },
    Banner {
        title: String,
        #[serde(default)]
        tone: Mood,
        button: Option<String>,
    },
    Progress {
        label: String,
        done: f32,
    },
    Empty {
        icon: String,
        title: String,
        text: String,
        button: Option<String>,
    },
    Failed(String),
    Loading(usize),
    Field {
        label: String,
        #[serde(default)]
        value: String,
        help: Option<String>,
    },
    Search(String),
    // Text in the font for code. In the language `diff` a line starts with +, - or a space.
    Code {
        text: String,
        #[serde(default)]
        lang: String,
    },
    Row(Vec<Part>),
    Card(Vec<Part>),
    Board(Lanes),
    // Rows without a box, under a line with what they have in common.
    Group(Group),
    // What is known of one thing: small, or each on a line with its name.
    Props(Vec<Fact>),
    Facts(Vec<Fact>),
    Pills {
        of: Vec<Pill>,
        on: usize,
    },
    Filters(Vec<On>),
    // The values of one thing, as they open at its button.
    Picker(Values),
    // What can be done with the rows that are ticked, over the foot of the page.
    Actions {
        count: usize,
        end: Vec<Part>,
    },
    // What the design system does not have yet: a box with its name and what it is.
    New {
        name: String,
        what: String,
    },
}

impl Screen {
    pub fn read(text: &str) -> Result<Self, String> {
        let screen: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        screen.check()?;
        Ok(screen)
    }

    // The names of its states; the first is the screen as it mostly is.
    pub fn states(&self) -> Vec<String> {
        let others = self.states.iter().map(|s| s.name.clone());
        std::iter::once("Filled".to_owned()).chain(others).collect()
    }

    // What reading the file does not see: an icon that does not exist and a table row with too few cells.
    fn check(&self) -> Result<(), String> {
        for nav in self.side.iter().chain(&self.rail) {
            icon(&nav.icon)?;
        }
        let feet = self.states.iter().filter_map(|s| s.foot.as_ref()).chain(&self.foot);
        let words = feet.flat_map(|f| f.left.iter().chain(&f.right));
        words.filter_map(|w| w.icon.as_deref()).try_for_each(icon)?;
        let bars = self.states.iter().filter_map(|s| s.bar.as_ref()).chain(&self.bar);
        let bar = bars.flat_map(|b| &b.end);
        let others = self.states.iter().flat_map(|s| &s.page);
        self.page.iter().chain(others).chain(bar).try_for_each(Part::check)
    }

    // `state` counts in the order of `states`.
    pub fn draw(&self, state: usize, cx: &App) -> Div {
        let other = state.checked_sub(1).and_then(|i| self.states.get(i));
        let shown = other.map_or(&self.page, |s| &s.page);
        let foot = other.and_then(|s| s.foot.as_ref()).or(self.foot.as_ref());
        let bar = other.and_then(|s| s.bar.as_ref()).or(self.bar.as_ref());
        let c = Theme::of(cx).c;
        let ids = Ids::default();
        let mut head = None;
        let mut floats = None;
        let mut parts = vec![];
        // A board fills what the parts over it leave, and scrolls by itself.
        let full = self.wide && shown.iter().any(|p| matches!(p, Part::Board(_)));
        for part in shown {
            match part {
                Part::Title(h) if head.is_none() && bar.is_none() => head = Some(h.draw(&ids, &c)),
                Part::Actions { .. } => floats = Some(part.draw(&ids, &c)),
                Part::Board(board) if full => parts.push(board.draw(true, &ids, &c).into_any_element()),
                part => parts.push(part.draw(&ids, &c)),
            }
        }
        let bar = bar.map(|b| b.bar(&ids, &c));
        let page = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(if self.wide {
                wide(head, parts, full)
            } else {
                column(head, parts)
            })
            .children(floats);
        let page = div().size_full().flex().flex_col().children(bar).child(page);
        let rail = (!self.rail.is_empty()).then(|| pages(&self.rail, true, "rail", &ids));
        let side = (!self.side.is_empty()).then(|| {
            if self.side.iter().any(|n| n.under.is_some() || n.tag.is_some()) {
                things(&self.side, &ids, &c)
            } else {
                pages(&self.side, self.narrow, "side", &ids)
            }
        });
        let chat = self.chat.then(|| {
            div()
                .flex_none()
                .w(relative(CHAT))
                .h_full()
                .border_l_1()
                .border_color(c.border)
                .p(tokens::SPACE_16)
                .text_color(c.fg_muted)
                .child("Chat")
        });
        let window = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .children(rail)
            .children(side)
            .child(div().flex_1().min_w_0().h_full().child(page))
            .children(chat);
        kit::root(&c)
            .flex_col()
            .child(window)
            .children(foot.map(|foot| foot.draw(&ids, &c)))
    }
}

// The part of the window the chat has.
const CHAT: f32 = 0.3;

// The pages of the app at the left. Those at the foot are a list of their own there, since a narrow one draws no foot.
fn pages(all: &[Nav], narrow: bool, name: &str, ids: &Ids) -> Div {
    let item = |nav: &Nav| {
        SideItem::new(ids.next(), nav.name.clone())
            .icon(nav.icon.clone())
            .on(nav.on)
            .count(nav.count)
    };
    let list = |id: String, foot: bool| {
        let shown: Vec<_> = all.iter().filter(|n| n.foot == foot).collect();
        shown
            .chunk_by(|a, b| a.group == b.group)
            .fold(Sidebar::new(id, "Pages").narrow(narrow), |list, part| {
                list.group(part[0].group.clone(), part.iter().map(|n| item(n)))
            })
    };
    let foot = all.iter().filter(|n| n.foot).count();
    let side = div().flex().flex_col().flex_none().h_full();
    if foot == 0 {
        return side.child(list(name.to_owned(), false));
    }
    let height = tokens::H_LIST * foot + tokens::SPACE_24;
    side.child(div().flex_1().min_h_0().child(list(name.to_owned(), false)))
        .child(div().flex_none().h(height).child(list(format!("{name}-foot"), true)))
}

// A list at the left of things to open, each with a second line and a tag, such as pull requests.
fn things(all: &[Nav], ids: &Ids, c: &Colors) -> Div {
    let row = |nav: &Nav| {
        kit::row(ids.next(), c)
            .px(tokens::SPACE_8)
            .py(tokens::SPACE_6)
            .rounded(tokens::R_CONTROL)
            .when(nav.on, |d| d.bg(c.list_selected))
            .child(kit::icon(&nav.icon, tokens::ICON_ROW, Tone::from(nav.tone).color(c)))
            .child(kit::lines(nav.name.clone(), nav.under.clone(), c))
            .children(
                nav.tag
                    .as_ref()
                    .map(|t| Tag::new(ids.next(), t.text.clone()).tone(t.tone.into())),
            )
            .children((nav.count > 0).then(|| kit::meta(nav.count.to_string(), c.fg_muted)))
    };
    let part = |part: &[Nav]| {
        let title = &part[0].group;
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_2)
            .children((!title.is_empty()).then(|| {
                div()
                    .px(tokens::SPACE_8)
                    .py(tokens::SPACE_4)
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(c.fg_muted)
                    .child(kit::cut(title.clone()))
            }))
            .children(part.iter().map(row))
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(tokens::W_LIST)
        .h_full()
        .overflow_hidden()
        .p(tokens::SPACE_8)
        .gap(tokens::SPACE_12)
        .border_r_1()
        .border_color(c.border)
        .children(all.chunk_by(|a, b| a.group == b.group).map(part))
}

// The page in a column in the middle. A layout of Tilework can take the place of this and of `wide`.
fn column(head: Option<Div>, parts: Vec<AnyElement>) -> AnyElement {
    let column = kit::column().children(parts);
    let column = match head {
        Some(head) => kit::column().child(head).child(column.p_0()),
        None => column,
    };
    kit::page("page", column).into_any_element()
}

// The page over the whole width.
fn wide(head: Option<Div>, parts: Vec<AnyElement>, full: bool) -> AnyElement {
    let page = div()
        .flex()
        .flex_col()
        .w_full()
        .p(tokens::SPACE_16)
        .gap(tokens::SPACE_16)
        .children(head)
        .children(parts);
    if full {
        page.h_full().into_any_element()
    } else {
        kit::page("page", page).into_any_element()
    }
}

impl Foot {
    fn draw(&self, ids: &Ids, c: &Colors) -> Div {
        let word = |w: &Word| {
            let item = status_item(ids.next(), w.label.clone(), w.icon.as_deref().unwrap_or_default(), c)
                .text_color(Tone::from(w.tone).color(c));
            if w.narrow { item.menu(vec![]).icon_only() } else { item }
        };
        status_bar(c)
            .children(self.left.iter().map(word))
            .child(div().flex_1())
            .children(self.right.iter().map(word))
    }
}

impl Head {
    fn draw(&self, ids: &Ids, c: &Colors) -> Div {
        kit::title_bar(self.title.clone(), self.under.clone(), c).children(self.end.iter().map(|p| p.draw(ids, c)))
    }

    fn bar(&self, ids: &Ids, c: &Colors) -> Div {
        let back = self.back.then(|| IconButton::new(ids.next(), "Back", "arrow-left"));
        kit::page_bar(c)
            .children(back)
            .child(div().flex_1().min_w_0().child(if self.way.is_empty() {
                kit::cut(self.title.clone()).into_any_element()
            } else {
                let way = Breadcrumbs::new(ids.next());
                let step = |way: Breadcrumbs, name: &String| way.step(name.clone(), |_, _| ());
                self.way
                    .iter()
                    .fold(way, step)
                    .here(self.title.clone())
                    .into_any_element()
            }))
            .children(self.end.iter().map(|p| p.draw(ids, c)))
    }
}

// Every part needs an id of its own; nobody reads them.
#[derive(Default)]
pub struct Ids(Cell<usize>);

impl Ids {
    pub fn next(&self) -> SharedString {
        self.0.set(self.0.get() + 1);
        format!("part-{}", self.0.get()).into()
    }
}

pub fn icon(name: &str) -> Result<(), String> {
    match Assets.load(&format!("codicons/{name}.svg")) {
        Ok(Some(_)) => Ok(()),
        _ => Err(format!("There is no icon \"{name}\".")),
    }
}

fn chosen(on: usize, n: usize) -> Result<(), String> {
    if on < n {
        return Ok(());
    }
    Err(format!("\"on\" is {on}, and there are {n} choices, counted from 0."))
}

impl Part {
    fn check(&self) -> Result<(), String> {
        match self {
            Part::Title(h) => h.end.iter().try_for_each(Part::check),
            Part::Section { end, body, .. } => end.iter().chain(body).try_for_each(Part::check),
            Part::List { rows, .. } => rows.iter().try_for_each(Line::check),
            Part::Board(board) => board.check(),
            Part::Group(group) => group.check(),
            Part::Props(facts) | Part::Facts(facts) => work::check_facts(facts),
            Part::Picker(picker) => picker.check(),
            Part::Actions { end, .. } => end.iter().try_for_each(Part::check),
            Part::Table { columns, rows } => match rows.iter().find(|r| r.len() != columns.len()) {
                Some(row) => Err(format!(
                    "The table has {} columns, and one row has {} cells.",
                    columns.len(),
                    row.len()
                )),
                None => Ok(()),
            },
            Part::Button { icon: Some(name), .. }
            | Part::IconButton { icon: name, .. }
            | Part::Empty { icon: name, .. } => icon(name),
            Part::Segments { of, on } | Part::Tabs { of, on } => chosen(*on, of.len()),
            Part::Pills { of, on } => chosen(*on, of.len()),
            Part::Row(parts) | Part::Card(parts) => parts.iter().try_for_each(Part::check),
            _ => Ok(()),
        }
    }

    fn draw(&self, ids: &Ids, c: &Colors) -> AnyElement {
        let id = ids.next();
        match self {
            Part::Title(h) => h.draw(ids, c).into_any_element(),
            Part::Text(text) => div().child(text.clone()).into_any_element(),
            Part::Section { title, end, body } => {
                let head = kit::section(title.clone(), c).children(end.iter().map(|p| p.draw(ids, c)));
                let body = div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_16)
                    .children(body.iter().map(|p| p.draw(ids, c)));
                kit::group(head, body).into_any_element()
            }
            Part::List { rows, more } => {
                // The words of `more` stand under the titles, which start at the edge when no row has an icon.
                let flush = rows.iter().all(Line::bare);
                let mut rows: Vec<_> = rows.iter().map(|r| r.fill(kit::row(ids.next(), c), ids, c)).collect();
                rows.extend(more.iter().map(|m| {
                    let more = kit::more_row(id.clone(), m.clone(), c);
                    let more = if flush {
                        more.pl(kit::ROW_PAD - tokens::LINE)
                    } else {
                        more
                    };
                    more.into_any_element()
                }));
                kit::list(rows, kit::ROW_PAD, c).into_any_element()
            }
            Part::Table { columns, rows } => {
                // The table takes its columns for as long as the program runs, which is one picture.
                let columns: Vec<_> = columns
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        let column = if i == 0 {
                            Column::first("", "")
                        } else {
                            Column::new("", "x", px(120.))
                        };
                        column.label(name.clone())
                    })
                    .collect();
                let (rows, c) = (rows.clone(), *c);
                table::table(
                    id,
                    Vec::leak(columns),
                    Sort::up(""),
                    |_, _, _| {},
                    rows.len(),
                    move |i, _, _| Row {
                        frame: kit::row(i, &c),
                        cells: rows[i]
                            .iter()
                            .enumerate()
                            .map(|(n, text)| match n {
                                0 => kit::cut(text.clone()).into_any_element(),
                                _ => table::number(text.clone(), c.fg, None, &c),
                            })
                            .collect(),
                    },
                )
                .into_any_element()
            }
            Part::Button { label, icon, look, off } => {
                let button = Button::new(id, label.clone()).disabled(*off);
                let button = match look {
                    Look::Plain => button,
                    Look::Primary => button.primary(),
                    Look::Danger => button.danger(),
                    Look::Quiet => button.quiet(),
                };
                match icon {
                    Some(name) => button.icon(name.clone()),
                    None => button,
                }
                .into_any_element()
            }
            Part::IconButton { label, icon } => IconButton::new(id, label.clone(), icon.clone()).into_any_element(),
            Part::Switch(on) => Switch::new(id, "", *on).into_any_element(),
            Part::Segments { of, on } => {
                Choices::segments(id, "", of.iter().cloned().map(Choice::new), *on).into_any_element()
            }
            Part::Tabs { of, on } => Choices::tabs(id, "", of.iter().cloned().map(Choice::new), *on).into_any_element(),
            Part::Tag { text, tone } => Tag::new(id, text.clone()).tone((*tone).into()).into_any_element(),
            Part::Banner { title, tone, button } => {
                let banner = Banner::new(id, (*tone).into(), title.clone());
                match button {
                    Some(label) => banner.button(Button::new(ids.next(), label.clone())),
                    None => banner,
                }
                .into_any_element()
            }
            Part::Progress { label, done } => Progress::new(id, label.clone()).done(*done).into_any_element(),
            Part::Empty {
                icon,
                title,
                text,
                button,
            } => kit::empty_state(icon, title.clone(), text.clone(), c)
                .children(button.as_ref().map(|label| {
                    let button = Button::new(ids.next(), label.clone()).primary();
                    div().pt(tokens::SPACE_8).child(button)
                }))
                .into_any_element(),
            Part::Board(board) => board.draw(false, ids, c).into_any_element(),
            Part::Group(group) => group.draw(ids, c).into_any_element(),
            Part::Props(facts) => work::props(facts, ids, c).into_any_element(),
            Part::Facts(facts) => work::facts(facts, ids, c).into_any_element(),
            Part::Pills { of, on } => work::pills(of, *on, id),
            Part::Filters(on) => work::filters(on, ids),
            Part::Picker(picker) => picker.draw(ids, c).into_any_element(),
            Part::Actions { count, end } => ActionBar::new(id, *count, |_, _, _| ())
                .children(end.iter().map(|p| p.draw(ids, c)))
                .into_any_element(),
            Part::Failed(text) => kit::failed(text.clone(), Some(kit::button(id, "Retry", c)), c).into_any_element(),
            Part::Loading(rows) => kit::loading(id, *rows).into_any_element(),
            Part::Field { label, value, help } => {
                let field = Field::new(label.clone(), kit::field(c).w_full().child(kit::cut(value.clone())));
                match help {
                    Some(text) => field.help(text.clone()),
                    None => field,
                }
                .into_any_element()
            }
            Part::Search(words) => kit::field(c)
                .w_full()
                .gap(tokens::SPACE_8)
                .text_color(c.fg_muted)
                .child(kit::icon("search", tokens::ICON_ROW, c.fg_muted))
                .child(words.clone())
                .into_any_element(),
            Part::Code { text, lang } => code_block(id, text.clone(), lang, c).into_any_element(),
            Part::Row(parts) => div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(tokens::SPACE_8)
                .children(parts.iter().map(|p| p.draw(ids, c)))
                .into_any_element(),
            Part::Card(parts) => kit::card(c)
                .p(kit::ROW_PAD)
                .gap(tokens::SPACE_12)
                .children(parts.iter().map(|p| p.draw(ids, c)))
                .into_any_element(),
            Part::New { name, what } => kit::card(c)
                .p(kit::ROW_PAD)
                .gap(tokens::SPACE_8)
                .child(
                    div()
                        .flex()
                        .child(Tag::new(id, format!("New part: {name}")).tone(Tone::Info)),
                )
                .child(what.clone())
                .into_any_element(),
        }
    }
}

impl Line {
    // Nothing stands before its title.
    pub fn bare(&self) -> bool {
        self.icon.is_none() && self.tick.is_none()
    }

    pub fn check(&self) -> Result<(), String> {
        self.icon.as_deref().map_or(Ok(()), icon)?;
        work::check_facts(&self.props)?;
        self.control.as_ref().map_or(Ok(()), |p| p.check())
    }

    // Puts what it says in the empty `row`.
    pub fn fill(&self, row: Stateful<Div>, ids: &Ids, c: &Colors) -> AnyElement {
        let title = if self.read {
            kit::Title::from(div().text_color(c.fg_muted).child(self.title.clone()))
        } else {
            self.title.clone().into()
        };
        row.children(self.tick.map(|on| Checkbox::new(ids.next(), "", on)))
            .children(
                self.icon
                    .as_ref()
                    .map(|name| kit::icon(name, tokens::ICON_ROW, Tone::from(self.tone).color(c))),
            )
            .child(kit::lines(title, self.under.clone(), c))
            .children((!self.props.is_empty()).then(|| work::props(&self.props, ids, c).flex_none()))
            .children(
                self.end
                    .as_ref()
                    .map(|text| kit::end(text.clone(), Tone::from(self.end_tone).color(c))),
            )
            .children(self.lines.map(|(added, removed)| {
                let count =
                    |sign: &str, n: usize, color| (n > 0).then(|| div().text_color(color).child(format!("{sign}{n}")));
                div()
                    .flex()
                    .flex_none()
                    .gap(tokens::SPACE_4)
                    .text_size(tokens::TEXT_SMALL)
                    .children(count("+", added, c.ok))
                    .children(count("\u{2212}", removed, c.err))
            }))
            .children(self.control.as_ref().map(|part| part.draw(ids, c)))
            .children(
                self.opens
                    .then(|| kit::icon("chevron-right", tokens::ICON_ROW, c.fg_muted)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUIDE: &str = include_str!("../../../server/src/guides/sketch.md");

    // The words of an enum or struct, from the error for one that is not there.
    fn known<T: serde::de::DeserializeOwned>(text: &str) -> Vec<String> {
        let error = serde_json::from_str::<T>(text)
            .err()
            .expect("an unknown word is refused")
            .to_string();
        error.split('`').skip(3).step_by(2).map(str::to_owned).collect()
    }

    // Agents know the parts only from the guide.
    #[test]
    fn the_guide_has_an_example_of_each_part_that_can_be_read() {
        let examples: Vec<Part> = GUIDE
            .lines()
            .filter(|l| l.starts_with("{ \""))
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l}: {e}")))
            .collect();
        examples.iter().try_for_each(Part::check).unwrap();
        let parts = known::<Part>(r#"{"nothing-like-it":1}"#);
        assert!(parts.len() > 20, "{parts:?}");
        for part in parts {
            assert!(
                GUIDE.contains(&format!("\n{{ \"{part}\":")),
                "the guide has no example of {part}"
            );
        }
    }

    #[test]
    fn what_cannot_be_drawn_is_refused() {
        let read = |part: &str| Screen::read(&format!(r#"{{"app":"desktop","page":[{part}]}}"#)).err();
        assert!(read(r#"{"hero":"Hi"}"#).unwrap().contains("hero"));
        assert!(
            read(r#"{"card":[{"icon-button":{"label":"Go","icon":"no-such"}}]}"#)
                .unwrap()
                .contains("no-such")
        );
        assert!(read(r#"{"tabs":{"of":["A"],"on":1}}"#).is_some());
        assert!(read(r#"{"board":{"lanes":[{"title":"Now","icon":"no-such"}]}}"#).is_some());
        assert!(read(r#"{"text":"Hi"}"#).is_none());
    }
}
