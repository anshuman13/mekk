// Portfolio: the total with its value line, periods and Compare, then the holdings, and a row each for Transactions,
// Returns, Allocation, Dividends and fees and Accounts, which open as pages. An account and Add a statement stand behind
// Accounts.
mod accounts;
pub(super) mod allocation;
mod dividends;
mod holdings;
mod returns;
pub(super) mod statement;
mod transactions;

use std::collections::BTreeMap;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::view::{
    chart_card, chevron, colored, line, link, named, nb, nok, note, part, pct1, period_words, rows, said, section,
    signed, signed_nok, title, today, when, word,
};
use crate::finance::Finance;
use crate::finance::data::{Bar, FinanceData, Quote};
use crate::finance::market::{Line, PERIODS, Period, Today, against, today_change};
use crate::finance::rules::{account_source, last_trade, older_day, since_purchase, staleness, summary};
use crate::pane;
use crate::theme::Colors;
use crate::theme::chart::{self, Chart, Cursor, Series};
use crate::theme::kit::Tip as _;
use crate::theme::menu::Entry;
use crate::theme::press::on;
use crate::theme::{Theme, kit, tokens};
use crate::time::{day_start, day_text, now_ms};
use tilework_gpui::Button;

pub(super) const PAGES: [(&str, &str); 7] = [
    ("transactions", "Transactions"),
    ("returns", "Returns"),
    ("allocation", "Allocation"),
    ("dividends", "Dividends and fees"),
    ("accounts", "Accounts"),
    // Behind Accounts.
    ("account", "Account"),
    ("statement", "Add a statement"),
];
const ROWS: usize = 5;
// What Compare and Returns offer: a fund that follows the index, and the index's name.
pub(super) const INDEXES: [(&str, &str); 2] = [("SPY", "S&P 500"), ("QQQ", "Nasdaq 100")];

pub(super) fn periods() -> Vec<(&'static str, &'static str)> {
    PERIODS.iter().map(|p| (*p, *p)).collect()
}

fn series(name: &'static str, color: Hsla, points: &[Bar]) -> Series {
    Series::new(name, color, points.iter().map(|b| (b.day.clone(), b.close)))
}

// The two lines of `against`, in percent since the day both start.
pub(super) fn percent_lines(name: impl Into<SharedString>, lines: &[Line], c: &Colors) -> Vec<Series> {
    let index = |l: &Line| INDEXES.iter().find(|i| i.0 == l.key).map_or("Index", |i| i.1);
    let names = [name.into(), lines.get(1).map_or("Index", index).into()];
    lines
        .iter()
        .zip(names)
        .zip([c.chart1, c.chart2])
        .map(|((l, name), color)| Series::new(name, color, l.points.iter().map(|b| (b.day.clone(), b.close - 100.0))))
        .collect()
}

pub(super) fn compare_chart(id: &'static str, cursor: &Entity<Cursor>, both: Vec<Series>) -> Chart {
    chart::chart(id, cursor, both, pct1).percent()
}

// Said when the line ends before today and more than 1% from the total above it.
fn line_to(total: f64, last: Option<&Bar>, today: &str) -> Option<String> {
    let last = last.filter(|b| b.day != today && (total - b.close).abs() > b.close.abs() * 0.01)?;
    Some(format!("line to {}", day_text(&last.day, now_ms())))
}

// What the holdings gained or lost on the day of their newest price. One with an older price does not count in it.
fn last_day(d: &FinanceData, quotes: &BTreeMap<String, Quote>) -> Option<Today> {
    let day = day_start(today_change(d, quotes)?.at);
    let same = quotes.iter().filter(|(_, q)| day_start(q.at) == day);
    today_change(d, &same.map(|(s, q)| (s.clone(), q.clone())).collect())
}

impl Finance {
    // The total and its line; None while neither a value nor a line is known.
    fn overview_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let today = today();
        let s = summary(d);
        let mut p = Period::new(&d.snapshots, self.range, &today);
        let against = self
            .compare
            .and_then(|symbol| against(&p.line.points, symbol, self.closes(symbol), &today));
        if let Some(lines) = &against {
            // The numbers above count from the day both lines start.
            p = p.since(lines[0].points.first().map(|b| b.day.as_str()));
        }
        let many = p.values.len() > 1;
        // An account without shares, or without their value in NOK, has only what the sync says it is worth.
        let valued = (!s.by_account.is_empty()).then_some(s.total_nok);
        let total = valued.or(p.values.last().map(|b| b.close))?;
        let values = series("", c.chart1, &p.values);
        let returns = series("", c.chart1, &p.line.points);
        let at = self.chart.read(cx).day();
        let read = values.read(at);
        let pointed = read.filter(|r| r.day.is_some());
        let change = read.filter(|_| many);
        let pct = change.and_then(|_| returns.read(at)?.pct);
        let quotes = self.market.data.as_ref().map(|m| &m.quotes);
        // The total of a failed sync does not have the change of a later day in it.
        let failed = d.accounts.iter().filter(|a| a.last_error.is_some());
        let old = failed.map(|a| a.updated_at).min();
        let counts = |t: &Today| old.is_none_or(|at| day_start(at) >= day_start(t.at));
        let now = quotes.and_then(|q| last_day(d, q)).filter(counts);
        let day = match (pointed.and_then(|r| r.day), &now) {
            (Some(day), _) => Some((None, format!("on {}", chart::day_text(day)))),
            (None, Some(t)) => {
                // Prices of another day name it.
                let now = now_ms();
                let label = older_day(Some(t.at), now, now).map_or("today".into(), |day| format!("on {day}"));
                Some((Some(t.change_nok), label))
            }
            (None, None) => None,
        };
        let mut words = vec![];
        if let Some(r) = change {
            let period = period_words(self.range, p.values.first().map(|b| b.day.as_str()));
            let end = line_to(total, p.values.last(), &today).filter(|_| pointed.is_none());
            let period = [Some(period), end].into_iter().flatten().collect::<Vec<_>>().join(", ");
            words.push(colored(pct.map_or_else(|| signed_nok(Some(r.change)), pct1), c.fg));
            words.push(word(if day.is_some() { format!("{period},") } else { period }));
        }
        if let Some((change, label)) = day {
            words.extend(change.map(|n| colored(signed(n), c.fg)));
            words.push(word(label));
        }
        let mut tip: Vec<String> = vec![];
        if let Some(r) = change {
            tip.push(format!(
                "{} {}",
                signed_nok(Some(r.change)),
                period_words(self.range, None)
            ));
            tip.push(
                if p.is_twr() {
                    "The percentage leaves deposits out, the kroner count them"
                } else {
                    "Deposits count as gain"
                }
                .into(),
            );
        }
        if let Some(t) = &now {
            let pct = t.pct.map_or(String::new(), |p| format!("{}. ", pct1(p)));
            let (known, held) = (t.known, t.held);
            tip.push(format!(
                "Today {pct}{known} of {held} holdings have a price of that day, the newest from {}",
                when(t.at)
            ));
        }
        if let Some(b) = since_purchase(d) {
            let pct = b.pct.map_or(String::new(), |p| format!(", {}", pct1(p)));
            let (known, held) = (b.known, b.held);
            tip.push(format!(
                "Since purchase {}{pct}. {known} of {held} holdings have a purchase cost",
                signed_nok(Some(b.gain_nok))
            ));
        }
        if !s.note.is_empty() {
            tip.push(s.note.clone());
        }
        let head = div()
            .id("fn-total")
            .child(title(nok(Some(pointed.map_or(total, |r| r.value))), words, &c))
            .when(!tip.is_empty(), |d| d.tip(tip.join(". ")));
        if d.snapshots.is_empty() {
            return Some(div().child(head));
        }
        let plot = match &against {
            _ if !many => note("No earlier values for this period", &c).into_any_element(),
            Some(lines) => compare_chart("fn-value", &self.chart, percent_lines("Yours", lines, &c)).into_any_element(),
            None => chart::chart("fn-value", &self.chart, vec![values], |n| nb(n, 0, 2)).into_any_element(),
        };
        let picker = self.seg(
            "fn-range",
            &periods(),
            self.range,
            |f, v, cx| {
                f.range = v;
                cx.notify();
            },
            cx,
        );
        let compare = many.then(|| self.compare_el(against.as_deref(), Some("your portfolio in NOK".into()), cx));
        let choices = compare.flatten().map(IntoElement::into_any_element).into_iter();
        let card = chart_card(None, choices.chain([picker]), plot, &c);
        Some(div().flex().flex_col().gap(tokens::SPACE_16).child(head).child(card))
    }

    // The button that puts an index beside the page's line; it carries the index's name and change once chosen, and a
    // press takes the index away again. `other` is what the line is in when that is not USD: "your portfolio in NOK".
    pub(super) fn compare_el(
        &self,
        against: Option<&[Line]>,
        other: Option<String>,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let chosen = self.compared();
        let known = self.indexes_known();
        if known.is_empty() {
            return None;
        }
        let Some(name) = INDEXES.iter().find(|i| Some(i.0) == chosen).map(|i| i.1) else {
            let finance = cx.entity();
            let entries = known.into_iter().map(|(symbol, name)| {
                let finance = finance.clone();
                Entry::new(name, "graph-line", move |_, cx| {
                    finance.update(cx, |f, cx| f.set_compare(Some(symbol), cx));
                })
            });
            return Some(Button::new("fn-compare", "Compare").round().menu(entries.collect()));
        };
        let change = against
            .and_then(|lines| lines.get(1)?.points.last())
            .map(|b| pct1(b.close - 100.0));
        let label = change.map_or_else(|| name.to_owned(), |change| format!("{name} {change}"));
        let off = on(cx, |f, _, cx| f.set_compare(None, cx));
        let button = Button::new("fn-compare", label)
            .icon("close")
            .round()
            .on_click(move |_, window, cx| off(window, cx));
        Some(match other {
            Some(other) => button.tip(format!("{name} is in USD, {other}")),
            None => button,
        })
    }

    pub(super) fn indexes_known(&self) -> Vec<(&'static str, &'static str)> {
        let known = |(symbol, _): &(&'static str, &'static str)| !self.closes(symbol).is_empty();
        INDEXES.into_iter().filter(known).collect()
    }

    // The way to the pages behind Portfolio.
    fn more_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        // One that failed is in the line at the top.
        let late = d
            .accounts
            .iter()
            .filter(|a| a.last_error.is_none() && staleness(a.updated_at, now_ms()).stale);
        let late = late.count();
        let about = |page: &str| match page {
            "transactions" => last_trade(&d.txns).map(|t| {
                let done = if t.kind == "buy" { "Bought" } else { "Sold" };
                let what = if t.name.is_empty() { &t.symbol } else { &t.name };
                format!("{done} {what} on {}", day_text(&t.date, now_ms()))
            }),
            "accounts" if late > 0 => Some(format!("{late} not updated for over 3 days")),
            "accounts" => d
                .accounts
                .iter()
                .max_by_key(|a| a.updated_at)
                .map(|a| account_source(a, now_ms())),
            _ => None,
        };
        let list = PAGES[..ROWS].iter().map(|(page, label)| {
            let page = *page;
            let row = line(SharedString::from(format!("fn-page-{page}")))
                .child(named(*label, about(page), &c))
                .child(chevron(&c));
            link(row, &c, cx)
                .on_click(cx.listener(move |f, _, _, cx| f.open_page(Some(page), cx)))
                .into_any_element()
        });
        let list: Vec<AnyElement> = list.collect();
        part(section("More", None, &c), rows(list, &c))
    }

    pub(super) fn portfolio_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let Some(raw) = &self.data.data else {
            return match &self.data.error {
                Some(e) => self.failed(format!("Could not load finance: {e}"), cx),
                None => kit::loading_lines("fn-loading", 6),
            };
        };
        let d = self.named(raw);
        if d.accounts.is_empty() && self.page != Some("accounts") {
            let add = pane::button("fn-statement-add", "Add a statement", cx, |f, _, cx| {
                f.open_statement(cx)
            })
            .primary();
            let text = "Add a statement from Interactive Brokers, or wait for the daily sync.";
            return pane::empty("graph-line", "No holdings yet", text, [add], &c);
        }
        match self.page {
            Some("accounts") => return self.accounts_el(&d, cx),
            Some("account") => return self.account_el(&d, cx),
            Some("returns") => return div().child(self.returns_el(&d, cx)),
            Some("transactions") => return div().child(self.transactions_el(&d, cx)),
            Some("allocation") => return div().child(self.allocation_el(&d, cx)),
            Some("dividends") => return div().child(self.dividends_el(&d, cx)),
            _ => {}
        }
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_32)
            .children(self.overview_el(&d, cx))
            .child(self.holdings_el(&d, cx))
            .child(self.more_el(&d, cx))
    }
}

#[cfg(test)]
mod tests {
    // Over the test macro that gpui_kit exports.
    use core::prelude::v1::test;

    use super::{BTreeMap, Bar, FinanceData, Quote, last_day, line_to};
    use crate::finance::data::Holding;
    use crate::time::parse;

    #[test]
    fn yesterdays_change_is_not_added_to_todays() {
        let held = |symbol: &str| Holding {
            symbol: symbol.into(),
            quantity: 10.0,
            value_local: 1000.0,
            value_nok: Some(1000.0),
            day: "2026-12-22".into(),
            ..Default::default()
        };
        let quote = |day_abs, at| Quote {
            day_abs: Some(day_abs),
            at: parse(at).unwrap(),
            ..Default::default()
        };
        let data = FinanceData {
            holdings: vec![held("ONE"), held("TWO")],
            ..Default::default()
        };
        let quotes = BTreeMap::from([
            ("ONE".to_string(), quote(2.0, "2026-12-22T09:30:00")),
            ("TWO".to_string(), quote(5.0, "2026-12-21T22:00:00")),
        ]);
        let t = last_day(&data, &quotes).unwrap();
        assert_eq!((t.change_nok, t.known, t.held), (20.0, 1, 2));
    }

    #[test]
    fn a_line_that_ends_early_and_elsewhere_says_so() {
        let end = |day: &str, close| Bar { day: day.into(), close };
        let says = |b: Bar| line_to(1000.0, Some(&b), "2026-12-22").is_some();
        assert!(says(end("2026-12-19", 980.0)));
        assert!(!says(end("2026-12-19", 995.0)));
        assert!(!says(end("2026-12-22", 980.0)));
        assert_eq!(line_to(1000.0, None, "2026-12-22"), None);
    }
}
