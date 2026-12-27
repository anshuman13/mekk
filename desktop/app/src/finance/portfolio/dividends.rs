// Dividends and fees, behind Portfolio: the sum of this year, a bar per year, what went out this year, and what every
// holding paid.
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::finance::Finance;
use crate::finance::data::FinanceData;
use crate::finance::rules::{InstrumentDividends, YearTotals, dividends_and_fees};
use crate::finance::view::{
    chart_card, chart_name, fact, nb, nok, note, part, rows, section, title, today, whole, word,
};
use crate::format::{jround, plural};
use crate::pane;
use crate::theme::Colors;
use crate::theme::kit::Tip as _;
use crate::theme::{Theme, kit, tokens};
use crate::time::{day_text, now_ms};

const YEARS: i32 = 6;
const BARS_H: f32 = 160.;

// The last six years up to `this` from the first with a dividend, with a year without anything as zeros.
fn last_years(years: &[YearTotals], this: i32) -> Vec<YearTotals> {
    let of = |n: i32| years.iter().find(|y| y.year == n.to_string()).cloned();
    (this - YEARS + 1..=this)
        .skip_while(|n| of(*n).is_none_or(|y| y.dividends_nok == 0.0))
        .map(|n| {
            of(n).unwrap_or_else(|| YearTotals {
                year: n.to_string(),
                ..Default::default()
            })
        })
        .collect()
}

// What the mouse gets to read on a year; what is 0 is not known to be, so it is left out.
fn costs(y: &YearTotals) -> String {
    let parts = [("tax", y.tax_nok), ("fees", y.fees_nok), ("interest", y.interest_nok)];
    let known = parts.into_iter().filter(|(_, n)| jround(*n) != 0.0);
    let words = known.map(|(what, n)| format!("{what} {}", nok(Some(n))));
    std::iter::once(y.year.clone())
        .chain(words)
        .collect::<Vec<_>>()
        .join(", ")
}

// The year's sum over its bar, and the year under it. The columns touch, so their lower edges make one line.
fn year_bars(years: &[YearTotals], c: &Colors) -> Div {
    let top = years.iter().map(|y| y.dividends_nok).fold(1.0, f64::max);
    let columns = years.iter().map(|y| {
        let sum = (y.dividends_nok != 0.0).then(|| nb(jround(y.dividends_nok), 0, 0));
        let h = (y.dividends_nok.max(0.0) / top) as f32 * BARS_H;
        div()
            .id(SharedString::from(format!("fn-year-{}", y.year)))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .justify_end()
            .items_center()
            .text_size(tokens::TEXT_META)
            .text_color(c.fg_muted)
            .child(
                div()
                    .pb(tokens::SPACE_4)
                    .whitespace_nowrap()
                    .child(sum.unwrap_or_else(|| "-".into())),
            )
            .child(div().w(px(36.)).max_w(relative(0.8)).h(px(h)).bg(c.chart2))
            .child(div().w_full().h(tokens::LINE).bg(c.chart_grid))
            .child(div().pt(tokens::SPACE_6).child(y.year.clone()))
            .tip(costs(y))
    });
    div().flex().w_full().children(columns)
}

impl Finance {
    pub(super) fn dividends_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let all = dividends_and_fees(d);
        if all.by_instrument.is_empty() {
            return self.no_dividends_el(&all.years, cx);
        }
        let year = today().get(..4).unwrap_or_default().to_owned();
        let years = last_years(&all.years, year.parse().unwrap_or_default());
        let now = all.years.iter().find(|y| y.year == year);
        let sum = now.map_or(0.0, |y| y.dividends_nok);
        let head = title(nok(Some(sum)), [word(format!("Dividends in {year}"))], &c);
        let bars = (!years.is_empty()).then(|| {
            chart_card(
                Some(chart_name("Dividends each year", &c)),
                [],
                year_bars(&years, &c),
                &c,
            )
        });
        let missing = (!all.note.is_empty()).then(|| note(all.note.clone(), &c));
        // What is 0 is not known to be, so it is left out.
        let out = now.map_or([("", 0.0); 3], |y| {
            [
                ("Tax", y.tax_nok),
                ("Fees", y.fees_nok),
                ("Interest paid", y.interest_nok),
            ]
        });
        let out: Vec<AnyElement> = out
            .into_iter()
            .filter(|(_, n)| jround(*n) != 0.0)
            .map(|(name, n)| fact(format!("fn-out-{name}"), name, None, whole(n), &c).into_any_element())
            .collect();
        let out = (!out.is_empty()).then(|| part(section(format!("In {year}"), None, &c), rows(out, &c)));
        let n = all.by_instrument.len();
        let shown = if self.all_rows { n } else { n.min(kit::FOLD) };
        let mut held: Vec<AnyElement> = all.by_instrument[..shown]
            .iter()
            .map(|i| self.dividend_row(i, &c, cx).into_any_element())
            .collect();
        if shown < n {
            held.push(self.all_row(n, &c, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_24)
            .child(head)
            .children(bars)
            .children(missing)
            .children(out)
            .child(part(section("In all years", None, &c), rows(held, &c)))
            .into_any_element()
    }

    // The daily sync reads trades only, so without a statement there are fees at most.
    fn no_dividends_el(&self, years: &[YearTotals], cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let add = pane::button("fn-statement-add", "Add a statement", cx, |f, _, cx| {
            f.open_statement(cx)
        })
        .primary();
        let none = pane::empty(
            "graph-line",
            "No dividends yet",
            "They come from a statement of Interactive Brokers.",
            [add],
            &c,
        );
        let fees: Vec<AnyElement> = years
            .iter()
            .filter(|y| jround(y.fees_nok) != 0.0)
            .map(|y| fact(format!("fn-fees-{}", y.year), &y.year, None, whole(y.fees_nok), &c).into_any_element())
            .collect();
        let fees = (!fees.is_empty()).then(|| part(section("Fees each year", None, &c), rows(fees, &c)));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_24)
            .child(none)
            .children(fees)
            .into_any_element()
    }

    fn dividend_row(&self, i: &InstrumentDividends, c: &Colors, cx: &mut Context<Self>) -> kit::Stop {
        let name = if i.name.is_empty() { &i.symbol } else { &i.name };
        let last = day_text(&i.last_date, now_ms());
        let of = format!("{}, last {last}", plural(i.count, "payment"));
        let id = format!("fn-div-{}{}", i.symbol, i.name);
        self.to_stock(fact(id, name, Some(of), whole(i.dividends_nok), c), &i.symbol, c, cx)
    }
}

#[cfg(test)]
mod tests {
    // Over the test macro that gpui_kit exports.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn a_year_without_dividends_keeps_its_place() {
        let year = |year: &str, dividends_nok| YearTotals {
            year: year.into(),
            dividends_nok,
            ..Default::default()
        };
        let sums = |years: &[YearTotals], this| -> Vec<(String, f64)> {
            let years = last_years(years, this);
            years.into_iter().map(|y| (y.year, y.dividends_nok)).collect()
        };
        let of = |y: &str, n: f64| (y.to_string(), n);
        // Newest first, as `dividends_and_fees` gives them.
        let paid = [year("2026", 30.0), year("2024", 10.0), year("2019", 5.0)];
        assert_eq!(sums(&paid, 2026), [of("2024", 10.0), of("2025", 0.0), of("2026", 30.0)]);
        assert_eq!(sums(&paid[2..], 2024)[0], of("2019", 5.0));
        assert_eq!(sums(&paid[2..], 2024).len(), 6);
        assert!(sums(&paid[2..], 2026).is_empty());
        // A year with only a fee does not start the bars.
        assert_eq!(sums(&[year("2026", 30.0), year("2025", 0.0)], 2026), [of("2026", 30.0)]);
    }

    #[test]
    fn a_year_says_its_tax_and_fees() {
        let mut y = YearTotals {
            year: "2026".into(),
            tax_nok: 120.4,
            fees_nok: 35.0,
            ..Default::default()
        };
        assert_eq!(costs(&y), "2026, tax 120 kr, fees 35 kr");
        (y.tax_nok, y.interest_nok) = (0.0, 42.0);
        assert_eq!(costs(&y), "2026, fees 35 kr, interest 42 kr");
    }
}
