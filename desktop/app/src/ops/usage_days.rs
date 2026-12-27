// The tokens of each day as standing bars, with the numbers of the day the pointer is on, and the sum of each kind.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::data::UsageDay;
use super::usage::{self, TOKEN_KINDS};
use crate::theme::kit::Tip as _;
use crate::theme::{Colors, tokens};
use crate::time::{day_text, now_ms};

const PLOT_H: Pixels = px(132.);
// Room for the scale at the right.
const SCALE_W: Pixels = px(40.);
// The widest a bar gets.
const BAR_W: Pixels = px(28.);

pub(super) fn days(days: &[UsageDay], c: &Colors) -> Div {
    let now = now_ms();
    let bars = usage::day_bars(days);
    let top = usage::scale_top(bars.iter().map(|b| b.total).fold(0.0, f64::max));
    let (most, half) = usage::scale_texts(top);
    let line = |at: f32, text: String| {
        div()
            .absolute()
            .top(relative(at))
            .left_0()
            .right_0()
            .flex()
            .items_center()
            .h_0()
            .child(div().flex_1().h(tokens::LINE).bg(c.chart_grid))
            .child(div().flex_none().w(SCALE_W).pl(tokens::SPACE_8).child(text))
    };
    let columns = bars.iter().enumerate().map(|(i, bar)| {
        let hover = c.list_hover;
        let says = format!("{} · {}", day_text(&bar.day, now), usage::tokens(bar.total));
        div()
            .id(("usage-day", i))
            .flex()
            .flex_1()
            .h_full()
            .items_end()
            .justify_center()
            .px(tokens::LINE)
            .hover(move |d| d.bg(hover))
            .tip(says)
            .child(
                div()
                    .w_full()
                    .max_w(BAR_W)
                    .h(relative((bar.total / top) as f32))
                    .bg(c.chart1),
            )
    });
    let plot = div()
        .relative()
        .h(PLOT_H)
        .child(line(0., most))
        .child(line(0.5, half))
        .child(line(1., "0".into()))
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right(SCALE_W)
                .flex()
                .children(columns),
        );
    // Each day under its bar, and of a month one a week.
    let step = if bars.len() > 10 { 7 } else { 1 };
    let names = bars.iter().step_by(step).map(|b| {
        div()
            .flex_1()
            .when(step == 1, Styled::text_center)
            .child(day_text(&b.day, now))
    });
    let names = div().flex().mr(SCALE_W).children(names);
    let totals = usage::token_totals(days);
    let kinds = TOKEN_KINDS.iter().zip(totals).map(|((_, name), (_, n))| {
        div()
            .flex()
            .items_center()
            .h(tokens::ROW_H)
            .border_t_1()
            .border_color(c.border)
            .child(div().flex_1().text_color(c.fg_strong).child(*name))
            .child(div().text_color(c.fg_muted).child(usage::tokens(n)))
    });
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_12)
        .pt(tokens::SPACE_8)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(plot)
        .child(names)
        .child(
            div()
                .flex()
                .flex_col()
                .mt(tokens::SPACE_4)
                .text_size(tokens::TEXT_SMALL)
                .children(kinds),
        )
}
