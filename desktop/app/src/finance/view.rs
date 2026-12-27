// The pieces every Finance page draws with: Norwegian number text, the big number, headings, flat rows, the card of a
// chart and its choices. `frame.rs` has the page around them.
use crate::format::jround;
use crate::theme::kit::Tip as _;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Choices};

use super::Finance;
use super::market::period_from;
use crate::theme::{Colors, kit, tokens};
use crate::time::{day_text, local, now_ms, stamp};

// A number as nb-NO prints it: a no-break space between thousands and a decimal comma.
pub fn nb(n: f64, min: usize, max: usize) -> String {
    let fixed = format!("{:.*}", max, n.abs());
    let (int, frac) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let mut frac = frac.trim_end_matches('0').to_string();
    while frac.len() < min {
        frac.push('0');
    }
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(ch);
    }
    let zero = int.chars().all(|c| c == '0') && frac.chars().all(|c| c == '0');
    let sign = if n < 0.0 && !zero { "−" } else { "" };
    if frac.is_empty() {
        format!("{sign}{out}")
    } else {
        format!("{sign}{out},{frac}")
    }
}

pub fn nok(n: Option<f64>) -> String {
    n.map_or("-".into(), |n| format!("{} kr", nb(jround(n), 0, 0)))
}

pub fn signed_nok(n: Option<f64>) -> String {
    match n {
        Some(n) if n > 0.0 => format!("+{}", nok(Some(n))),
        n => nok(n),
    }
}

// "+20,2%", for every change in percent.
pub fn pct1(n: f64) -> String {
    let n = (n * 10.0).round() / 10.0;
    format!("{}{}%", if n > 0.0 { "+" } else { "" }, nb(n, 1, 1))
}

// The words after a period's change: "in the past year", or "since 3 Mar" when the values start later than the period does.
pub fn period_words(period: &str, first: Option<&str>) -> String {
    let today = local(now_ms()).date().to_string();
    let from = period_from(period, &today);
    match first {
        Some(day) if from.as_deref().is_none_or(|from| day > from) => format!("since {}", day_text(day, now_ms())),
        _ => period_name(period).into(),
    }
}

fn period_name(period: &str) -> &'static str {
    match period {
        "1M" => "in the past month",
        "3M" => "in the past 3 months",
        "6M" => "in the past 6 months",
        "YTD" => "this year",
        "1Y" => "in the past year",
        "5Y" => "in the past 5 years",
        "10Y" => "in the past 10 years",
        _ => "in all years",
    }
}

pub fn share(n: Option<f64>) -> String {
    n.map_or("-".into(), |n| format!("{}%", jround(n * 100.0)))
}

// Prices under 10 get four decimals, as web's Markets.
pub fn price(n: Option<f64>) -> String {
    n.map_or("-".into(), |n| {
        let d = if n.abs() < 10.0 { 4 } else { 2 };
        nb(n, d, d)
    })
}

pub fn qty(n: f64) -> String {
    nb(n, 0, 4)
}

pub fn tone(n: Option<f64>, c: &Colors) -> Hsla {
    match n {
        Some(n) if n > 0.0 => c.gain,
        Some(n) if n < 0.0 => c.loss,
        _ => c.fg_muted,
    }
}

pub fn when(at: i64) -> String {
    stamp(at, now_ms())
}

pub fn today() -> String {
    crate::time::local(now_ms()).date().to_string()
}

pub fn whole(n: f64) -> String {
    nb(jround(n), 0, 0)
}

pub fn signed(n: f64) -> String {
    format!("{}{}", if jround(n) > 0.0 { "+" } else { "" }, whole(n))
}

// How far a row reaches past the text over it, so that its hover has room.
const REACH: Pixels = tokens::SPACE_8;
pub const LINE_H: Pixels = px(44.);

// One part of the line under the big number.
pub struct Word {
    text: String,
    color: Option<Hsla>,
}

pub fn word(text: impl Into<String>) -> Word {
    Word {
        text: text.into(),
        color: None,
    }
}

pub fn colored(text: impl Into<String>, color: Hsla) -> Word {
    Word {
        text: text.into(),
        color: Some(color),
    }
}

// The top of a page: its number or its name, and the words that go with it.
pub fn title(value: impl Into<SharedString>, words: impl IntoIterator<Item = Word>, c: &Colors) -> Div {
    let words = words.into_iter().filter(|w| !w.text.is_empty()).map(|w| {
        let el = div().child(w.text);
        match w.color {
            Some(color) => el.font_weight(FontWeight::MEDIUM).text_color(color),
            None => el,
        }
    });
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_2)
        .min_w_0()
        .font_features(tokens::even_digits())
        .child(
            div()
                .text_size(tokens::TEXT_PAGE_TITLE)
                .line_height(tokens::LINE_TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.fg_strong)
                .child(value.into()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(tokens::SPACE_4)
                .min_h(tokens::LINE_BODY)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .children(words),
        )
}

// A title with its buttons at the right.
pub fn top(title: impl IntoElement, buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .child(div().flex_1().min_w_0().child(title))
        .children(buttons)
}

// The heading of a part, with a control or muted words at its end.
pub fn section(label: impl Into<SharedString>, end: Option<AnyElement>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(tokens::H_CONTROL)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(tokens::TEXT_READING)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.fg_strong)
                .child(label.into()),
        )
        .children(end)
}

pub fn part(head: Div, body: impl IntoElement) -> Div {
    div().flex().flex_col().gap(tokens::SPACE_4).child(head).child(body)
}

// Rows with a line between them.
pub fn rows(rows: impl IntoIterator<Item = AnyElement>, c: &Colors) -> Div {
    let line = c.border;
    let rows = rows.into_iter().enumerate().map(|(i, row)| {
        div().relative().child(row).when(i > 0, |d| {
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .left(REACH)
                    .right(REACH)
                    .h(tokens::LINE)
                    .bg(line),
            )
        })
    });
    div().flex().flex_col().mx(-REACH).children(rows)
}

// A row of one line; its parts are children.
pub fn line(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(tokens::SPACE_12)
        .min_h(LINE_H)
        .px(REACH)
        .rounded(tokens::R_CONTROL)
        .text_size(tokens::TEXT_SMALL)
}

// What a row is about, with muted words after it. It takes the room that is left.
pub fn named(name: impl Into<SharedString>, meta: Option<String>, c: &Colors) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_baseline()
        .gap(tokens::SPACE_8)
        .child(
            div()
                .min_w_0()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(kit::cut(name)),
        )
        .children(meta.filter(|m| !m.is_empty()).map(|m| {
            div()
                .min_w_0()
                .flex_shrink(2.)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(kit::cut(m))
        }))
}

// The number at the end of a row.
pub fn value(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex_none()
        .whitespace_nowrap()
        .font_features(tokens::even_digits())
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg)
        .child(text.into())
}

pub fn chevron(c: &Colors) -> Svg {
    kit::icon("chevron-right", tokens::ICON, c.fg_muted)
}

// A row that says one number.
pub fn fact(
    id: impl Into<SharedString>,
    name: &str,
    meta: Option<String>,
    text: impl Into<SharedString>,
    c: &Colors,
) -> Stateful<Div> {
    line(id.into())
        .child(named(name.to_owned(), meta, c))
        .child(value(text, c))
}

// Makes a row clickable, by the keys too; one without this shows no pointer and no hover.
pub fn link(el: Stateful<Div>, c: &Colors, cx: &App) -> kit::Stop {
    let hover = c.background_row_hover;
    kit::stop(el, c, cx).cursor_pointer().hover(move |d| d.bg(hover))
}

// A heading whose part folds.
pub fn fold_head(id: impl Into<ElementId>, label: &str, meta: Option<String>, open: bool, c: &Colors) -> Stateful<Div> {
    let name = if open { "chevron-down" } else { "chevron-right" };
    line(id)
        .mx(-REACH)
        .cursor_pointer()
        .child(
            div()
                .flex_1()
                .text_size(tokens::TEXT_READING)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.fg_strong)
                .child(label.to_owned()),
        )
        .children(meta.map(|m| muted(m, c)))
        .child(kit::icon(name, tokens::ICON, c.fg_muted))
}

pub fn muted(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex_none()
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(text.into())
}

// A muted line under what it explains.
pub fn note(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .py(tokens::SPACE_4)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(text.into())
}

// A line that says something and has a button for it.
pub fn said(text: impl Into<SharedString>, button: Option<Button>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_12)
        .min_h(LINE_H)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(div().flex_1().min_w_0().child(text.into()))
        .children(button)
}

// The card of a chart: its name or what stands beside its choices, the choices, and the chart.
pub fn chart_card(
    lead: Option<AnyElement>,
    choices: impl IntoIterator<Item = AnyElement>,
    chart: impl IntoElement,
    c: &Colors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_12)
        .p(tokens::SPACE_16)
        .rounded(tokens::R_CONTROL)
        .border_1()
        .border_color(c.border_strong)
        .child(
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_6)
                .min_h(tokens::H_CONTROL)
                .child(div().flex_1().min_w_0().children(lead))
                .children(choices.into_iter().map(|el| div().flex_none().child(el))),
        )
        .child(chart)
}

// The name of a chart in its card.
pub fn chart_name(text: impl Into<SharedString>, c: &Colors) -> AnyElement {
    div()
        .text_size(tokens::TEXT_READING)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c.fg_strong)
        .child(text.into())
        .into_any_element()
}

// A price line's colour: its period's direction.
pub fn chart_color(change: Option<f64>, c: &Colors) -> Hsla {
    match change.map(super::rules::line_tone) {
        Some("ok") => c.gain,
        Some("err") => c.loss,
        _ => c.fg_muted,
    }
}

impl Finance {
    // A row that opens its stock's page, where the stock has one.
    pub(super) fn to_stock(&self, row: Stateful<Div>, symbol: &str, c: &Colors, cx: &mut Context<Self>) -> kit::Stop {
        if symbol.is_empty() || !self.is_watched(symbol) {
            return row.into();
        }
        let symbol = symbol.to_string();
        link(row.child(chevron(c)), c, cx)
            .on_click(cx.listener(move |f, _, window, cx| f.open(symbol.clone(), window, cx)))
    }

    // "Show all 40" under the first rows of a page.
    pub(super) fn all_row(&self, n: usize, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        show_more("fn-all-rows", format!("Show all {n}"), c, cx)
            .on_click(cx.listener(|f, _, _, cx| {
                f.all_rows = true;
                cx.notify();
            }))
            .into_any_element()
    }

    // Choices beside a chart or over a list.
    pub fn seg(
        &self,
        id: &'static str,
        options: &[(&'static str, &'static str)],
        picked: &str,
        pick: fn(&mut Finance, &'static str, &mut Context<Finance>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let at = options.iter().position(|(key, _)| *key == picked);
        let keys: Vec<&'static str> = options.iter().map(|o| o.0).collect();
        let me = cx.weak_entity();
        Choices::pills(id, id, options.iter().map(|o| o.1).collect::<Vec<_>>(), at)
            .on_pick(move |i, _, cx| {
                let key = keys[*i];
                let _ = me.update(cx, |f, cx| pick(f, key, cx));
            })
            .into_any_element()
    }
}

// The last row of a list that shows only its first ones.
pub fn show_more(id: &'static str, text: impl Into<SharedString>, c: &Colors, cx: &App) -> kit::Stop {
    link(line(id).text_color(c.fg_muted).child(text.into()), c, cx)
}

// A number in a cell or a row that says more under the mouse.
pub fn told(id: &'static str, el: Div, tip: Option<String>) -> AnyElement {
    match tip.filter(|t| !t.is_empty()) {
        Some(tip) => el.id(id).tip(tip).into_any_element(),
        None => el.into_any_element(),
    }
}
