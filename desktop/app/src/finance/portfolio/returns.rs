// Returns, behind Portfolio: the return beside two indexes, what was gained and lost, and the gain per holding.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{INDEXES, periods};
use crate::finance::Finance;
use crate::finance::data::FinanceData;
use crate::finance::market::{
    GainBar, Line, Period, cut, gain_bars, period_from, realised_gain, realised_in, rebased, tax_estimate,
};
use crate::finance::rules::{holding_rows, since_purchase, trade_gap};
use crate::finance::view::{
    chart_card, fact, line, named, note, part, pct1, period_words, rows, section, signed, title, today, tone, value,
    whole, word,
};
use crate::format::{capital, plural};
use crate::theme::Colors;
use crate::theme::chart::{self, Series};
use crate::theme::kit::Tip as _;
use crate::theme::{Theme, kit, tokens};
use crate::time::{day_long, now_ms, parse};

const BAR_W: Pixels = px(260.);

// The `n` holdings that gained or lost most, still from the best to the worst.
fn largest(mut bars: Vec<GainBar>, n: usize) -> Vec<GainBar> {
    bars.sort_by(|a, b| b.gain_nok.abs().total_cmp(&a.gain_nok.abs()));
    bars.truncate(n);
    bars.sort_by(|a, b| b.gain_nok.total_cmp(&a.gain_nok));
    bars
}

// "19 February" for 2026-02-19.
fn day_words(day: &str) -> String {
    parse(&format!("{day}T12:00:00")).map_or_else(|| day.to_owned(), |t| day_long(t, now_ms()))
}

impl Finance {
    pub(super) fn returns_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let today = today();
        let p = Period::new(&d.snapshots, self.range, &today);
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_24)
            .child(self.lines_el(&p, &today, cx))
            .child(rows(self.gain_rows(d, &p, &today, &c), &c))
            .children(self.left_out(d, &c))
            .children(self.gain_bars_el(d, cx))
            .into_any_element()
    }

    fn lines_el(&self, p: &Period, today: &str, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let first = p.values.first().map(|b| b.day.clone());
        let from = first.clone().or_else(|| period_from(self.range, today));
        let mut all = vec![Line {
            key: "Yours".into(),
            points: p.line.points.clone(),
        }];
        all.extend(INDEXES.iter().map(|(symbol, name)| Line {
            key: (*name).into(),
            points: cut(self.closes(symbol), from.as_deref()),
        }));
        let lines = rebased(&all, "All", today);
        let missing: Vec<&str> = lines
            .iter()
            .filter(|l| l.points.len() < 2)
            .map(|l| l.key.as_str())
            .collect();
        let series: Vec<Series> = lines
            .iter()
            .zip([c.chart1, c.chart2, c.chart3])
            .filter(|(l, _)| l.points.len() > 1)
            .map(|(l, color)| {
                let points = l.points.iter().map(|p| (p.day.clone(), p.close - 100.0));
                Series::new(l.key.clone(), color, points)
            })
            .collect();
        let own = &lines[0].points;
        let source = if p.is_twr() {
            "deposits left out"
        } else {
            "deposits count as gains"
        };
        let gained = own.last().filter(|_| own.len() > 1).map(|b| pct1(b.close - 100.0));
        let words = format!("{}, {source}", period_words(self.range, first.as_deref()));
        let words = gained.is_some().then(|| word(capital(&words)));
        let picker = self.seg(
            "fn-rrange",
            &periods(),
            self.range,
            |f, v, cx| {
                f.range = v;
                cx.notify();
            },
            cx,
        );
        let plot = if series.is_empty() {
            note("No earlier values for this period", &c).into_any_element()
        } else {
            let plot = chart::chart("fn-returns", &self.chart, series, pct1).percent();
            plot.into_any_element()
        };
        let missing = (!missing.is_empty()).then(|| note(format!("No history for {} yet", missing.join(" and ")), &c));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(title(gained.unwrap_or_else(|| "Returns".into()), words, &c))
            .child(chart_card(None, [picker], plot, &c))
            .children(missing)
    }

    // What was realised, what is not yet, the largest drop of the period and the tax on it all. A number that is not
    // known is left out, since 0 would read as no gain.
    fn gain_rows(&self, d: &FinanceData, p: &Period, today: &str, c: &Colors) -> Vec<AnyElement> {
        let gains: Vec<Option<f64>> = holding_rows(d, "value").iter().map(|r| r.gain_nok).collect();
        let tax = tax_estimate(&gains);
        let held = gains.iter().any(Option::is_some);
        let drop = p.drawdown();
        let days = drop.peak_day.as_deref().zip(drop.trough_day.as_deref());
        let days = days.map(|(from, to)| format!("{} to {}", day_words(from), day_words(to)));
        let all = realised_gain(&d.txns);
        let year = today.get(..4).unwrap_or_default();
        let row =
            |id: &str, name: &str, meta: Option<String>, text: String| fact(format!("fn-{id}"), name, meta, text, c);
        let realised = realised_in(&d.txns, year);
        let bought = since_purchase(d)
            .and_then(|b| b.pct)
            .map(|p| format!("{} since purchase", pct1(p)));
        [
            realised.map(|n| row("realised-year", &format!("Realised in {year}"), None, signed(n))),
            (!all.rows.is_empty()).then(|| row("realised", "Realised in all years", None, signed(all.total_nok))),
            held.then(|| {
                row(
                    "unrealised",
                    "Not realised",
                    bought,
                    signed(tax.gains_nok + tax.losses_nok),
                )
            }),
            drop.max_pct.map(|n| row("drop", "Largest drop", days, pct1(n))),
            drop.current_pct
                .filter(|n| *n < 0.0)
                .map(|n| row("below", "Below the highest day", None, pct1(n))),
            held.then(|| {
                let about = Some("An estimate, without the share savings account".to_owned());
                row("tax", "Tax if you sold it all", about, whole(tax.tax_nok))
                    .tip("22% × 1,72 of unrealised gain, without ASK and shielding")
            }),
        ]
        .into_iter()
        .flatten()
        .map(IntoElement::into_any_element)
        .collect()
    }

    fn left_out(&self, d: &FinanceData, c: &Colors) -> Option<Div> {
        let rows = holding_rows(d, "value");
        if let Some(day) = rows.iter().find_map(|r| trade_gap(d, &r.symbol)) {
            let text = format!("Trades before {} come from a statement", day_words(&day));
            return Some(note(text, c));
        }
        let n = realised_gain(&d.txns).skipped;
        (n > 0).then(|| {
            let text = format!("Realised gain leaves out {} without a known cost", plural(n, "sell"));
            note(text, c)
        })
    }

    fn gain_bars_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let all = gain_bars(d);
        let n = all.len();
        if n == 0 {
            return None;
        }
        let shown = if self.all_rows { n } else { kit::FOLD };
        let bars = largest(all, shown);
        let scale = chart::Scale::of(bars.iter().map(|b| b.gain_nok));
        let mut list: Vec<AnyElement> = bars
            .iter()
            .map(|b| {
                let name = if b.name.is_empty() { &b.symbol } else { &b.name };
                let bar = chart::bar(b.gain_nok, scale, tone(Some(b.gain_nok), &c), &c);
                let row = line(SharedString::from(format!("fn-gain-{}{}", b.symbol, b.name)))
                    .child(named(name.clone(), None, &c))
                    .child(div().flex().flex_none().w(BAR_W).child(bar))
                    .child(value(signed(b.gain_nok), &c).w(px(88.)).text_right());
                self.to_stock(row, &b.symbol, &c, cx).into_any_element()
            })
            .collect();
        if bars.len() < n {
            list.push(self.all_row(n, &c, cx));
        }
        Some(part(section("Gain per holding", None, &c), rows(list, &c)))
    }
}

#[cfg(test)]
mod tests {
    // Over the test macro that gpui_kit exports.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn the_fold_keeps_the_largest_gains_and_losses() {
        let bar = |gain_nok: f64| GainBar {
            symbol: String::new(),
            name: String::new(),
            gain_nok,
        };
        let gains = |n| -> Vec<f64> {
            let bars = [900.0, 40.0, 5.0, -30.0, -700.0].map(bar).to_vec();
            largest(bars, n).iter().map(|b| b.gain_nok).collect()
        };
        assert_eq!(gains(3), [900.0, 40.0, -700.0]);
        assert_eq!(gains(7), [900.0, 40.0, 5.0, -30.0, -700.0]);
    }
}
