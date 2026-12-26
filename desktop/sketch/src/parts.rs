// The words of a sketch and the part of Tilework each one draws. An unknown word is refused when the file is read.
use std::cell::Cell;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, AssetSource, Div, SharedString, div, px};
use serde::Deserialize;
use tilework_gpui::prelude::*;
use tilework_gpui::table::{self, Column, Row, Sort};
use tilework_gpui::{Assets, code_block, status_bar, status_item};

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
    // Only the icons of the side.
    #[serde(default)]
    narrow: bool,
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
    #[serde(default)]
    end: Vec<Part>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    title: String,
    under: Option<String>,
    icon: Option<String>,
    // A tick box before the title.
    tick: Option<bool>,
    end: Option<String>,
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
enum Mood {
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
        for nav in &self.side {
            icon(&nav.icon)?;
        }
        let feet = self.states.iter().filter_map(|s| s.foot.as_ref()).chain(&self.foot);
        let words = feet.flat_map(|f| f.left.iter().chain(&f.right));
        words.filter_map(|w| w.icon.as_deref()).try_for_each(icon)?;
        let bar = self.bar.iter().flat_map(|b| &b.end);
        let others = self.states.iter().flat_map(|s| &s.page);
        self.page.iter().chain(others).chain(bar).try_for_each(Part::check)
    }

    // `state` counts in the order of `states`.
    pub fn draw(&self, state: usize, cx: &App) -> Div {
        let other = state.checked_sub(1).and_then(|i| self.states.get(i));
        let shown = other.map_or(&self.page, |s| &s.page);
        let foot = other.and_then(|s| s.foot.as_ref()).or(self.foot.as_ref());
        let c = Theme::of(cx).c;
        let ids = Ids::default();
        let mut head = None;
        let mut column = kit::column();
        for part in shown {
            match part {
                Part::Title(h) if head.is_none() && self.bar.is_none() => head = Some(h.draw(&ids, &c)),
                part => column = column.child(part.draw(&ids, &c)),
            }
        }
        if let Some(b) = &self.bar {
            let end = b.end.iter().map(|p| p.draw(&ids, &c));
            let back = b.back.then(|| IconButton::new(ids.next(), "Back", "arrow-left"));
            head = Some(
                kit::page_bar(&c)
                    .children(back)
                    .child(div().flex_1().child(b.title.clone()))
                    .children(end),
            );
        }
        let page = match head {
            Some(head) if self.bar.is_some() => div()
                .size_full()
                .flex()
                .flex_col()
                .child(head)
                .child(div().flex_1().min_h_0().child(kit::page("page", column))),
            Some(head) => div()
                .size_full()
                .child(kit::page("page", kit::column().child(head).child(column.p_0()))),
            None => div().size_full().child(kit::page("page", column)),
        };
        let side = (!self.side.is_empty()).then(|| {
            let item = |nav: &Nav| {
                SideItem::new(ids.next(), nav.name.clone())
                    .icon(nav.icon.clone())
                    .on(nav.on)
                    .count(nav.count)
            };
            let side = Sidebar::new("side", "Pages")
                .narrow(self.narrow)
                .group("", self.side.iter().filter(|n| !n.foot).map(item));
            self.side
                .iter()
                .filter(|n| n.foot)
                .fold(side, |side, nav| side.foot(item(nav)))
        });
        let window = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .children(side)
            .child(div().flex_1().min_w_0().h_full().child(page));
        kit::root(&c)
            .flex_col()
            .child(window)
            .children(foot.map(|foot| foot.draw(&ids, &c)))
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
}

// Every part needs an id of its own; nobody reads them.
#[derive(Default)]
struct Ids(Cell<usize>);

impl Ids {
    fn next(&self) -> SharedString {
        self.0.set(self.0.get() + 1);
        format!("part-{}", self.0.get()).into()
    }
}

fn icon(name: &str) -> Result<(), String> {
    match Assets.load(&format!("codicons/{name}.svg")) {
        Ok(Some(_)) => Ok(()),
        _ => Err(format!("There is no icon \"{name}\".")),
    }
}

impl Part {
    fn check(&self) -> Result<(), String> {
        match self {
            Part::Title(h) => h.end.iter().try_for_each(Part::check),
            Part::Section { end, body, .. } => end.iter().chain(body).try_for_each(Part::check),
            Part::List { rows, .. } => rows.iter().try_for_each(|r| {
                r.icon.as_deref().map_or(Ok(()), icon)?;
                r.control.as_ref().map_or(Ok(()), |p| p.check())
            }),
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
            Part::Segments { of, on } | Part::Tabs { of, on } if *on >= of.len() => Err(format!(
                "\"on\" is {on}, and there are {} choices, counted from 0.",
                of.len()
            )),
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
                let mut rows: Vec<_> = rows.iter().map(|r| r.draw(ids, c)).collect();
                rows.extend(
                    more.iter()
                        .map(|m| kit::more_row(id.clone(), m.clone(), c).into_any_element()),
                );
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
            Part::Empty { icon, title, text } => {
                kit::empty_state(icon, title.clone(), text.clone(), c).into_any_element()
            }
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
    fn draw(&self, ids: &Ids, c: &Colors) -> AnyElement {
        kit::row(ids.next(), c)
            .children(self.tick.map(|on| Checkbox::new(ids.next(), "", on)))
            .children(
                self.icon
                    .as_ref()
                    .map(|name| kit::icon(name, tokens::ICON_ROW, c.fg_muted)),
            )
            .child(kit::lines(self.title.clone(), self.under.clone(), c))
            .children(self.end.as_ref().map(|text| kit::end(text.clone(), c.fg_muted)))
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
        assert!(read(r#"{"text":"Hi"}"#).is_none());
    }
}
