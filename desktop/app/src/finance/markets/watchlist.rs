// Watchlist: every symbol in one table with its price, today's move, the year's and how far it is from its high. A
// symbol that is not held can be removed from the menu of its row. The field above it finds and adds (`find.rs`).
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::find::has_words;
use crate::finance::Finance;
use crate::finance::market::{WatchRow, market_failure, quotes_as_of, sparkline, watch_rows};
use crate::finance::rules::older_day;
use crate::finance::table::{self, Column, Sort, number, table};
use crate::finance::view::{link, named, note, pct1, price, tone, when};
use crate::pane;
use crate::theme::chart::spark;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;

const COLUMNS: [Column; 7] = [
    Column::first("Name", "name"),
    Column::new("3 months", "", px(64.)).wide_only(),
    Column::new("Price", "price", px(104.)),
    Column::new("Today", "day", px(64.)),
    Column::new("This year", "ytd", px(72.)),
    Column::new("From high", "high", px(72.)).wide_only(),
    Column::new("", "", px(28.)),
];

fn title(r: &WatchRow) -> &str {
    if r.name.is_empty() { &r.symbol } else { &r.name }
}

fn is_held(r: &WatchRow) -> bool {
    r.source == "holding"
}

// Words of a legal form or a share class. One listing of a company has them and another writes them its own way.
const FORMS: [&str; 17] = [
    "inc",
    "corp",
    "corporation",
    "co",
    "company",
    "ltd",
    "limited",
    "plc",
    "nv",
    "asa",
    "sa",
    "ag",
    "se",
    "ab",
    "adr",
    "cl",
    "class",
];

// What two listings of one company have in common: "novo nordisk" for "NOVO NORDISK A/S-B".
fn company(name: &str) -> String {
    let name = name.to_lowercase();
    let words = name.split(|c: char| !c.is_alphanumeric());
    let own = words.filter(|w| w.chars().count() > 1 && !FORMS.contains(w));
    own.collect::<Vec<_>>().join(" ")
}

// Whether each row has another with the name of its company, such as a stock on two exchanges.
fn twins(rows: &[WatchRow]) -> Vec<bool> {
    let names: Vec<String> = rows.iter().map(|r| company(&r.name)).collect();
    let mut count: HashMap<&str, usize> = HashMap::new();
    for name in names.iter().filter(|n| !n.is_empty()) {
        *count.entry(name).or_default() += 1;
    }
    names
        .iter()
        .map(|n| count.get(n.as_str()).is_some_and(|n| *n > 1))
        .collect()
}

fn remove(symbol: &str, me: WeakEntity<Finance>) -> Entry {
    let symbol = symbol.to_owned();
    Entry::new("Remove from the watchlist", "trash", move |_, cx| {
        let _ = me.update(cx, |f, cx| f.unwatch(symbol.clone(), cx));
    })
}

impl Finance {
    pub(crate) fn watchlist_el(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let Some(m) = self.market.data.as_ref() else {
            return match &self.market.error {
                Some(e) => self
                    .failed(format!("Could not load the watchlist: {e}"), cx)
                    .into_any_element(),
                None => kit::loading_lines("fn-watch-loading", 8).into_any_element(),
            };
        };
        let sort = self.watch_sort;
        let mut rows = watch_rows(m);
        let words = self.find.words(cx);
        // What is held is yours, so it hides with the amounts.
        let mine = self.mine();
        let some_held = mine && rows.iter().any(is_held) && !rows.iter().all(is_held);
        let held_only = some_held && self.held_only;
        let filter = some_held.then(|| {
            self.seg(
                "fn-held",
                &[("all", "All"), ("held", "Held")],
                if held_only { "held" } else { "all" },
                |f, v, cx| {
                    f.held_only = v == "held";
                    cx.notify();
                },
                cx,
            )
        });
        // Counted over the whole list, since a filter may hide the other one.
        let twin: Vec<String> = rows
            .iter()
            .zip(twins(&rows))
            .filter(|(_, twin)| *twin)
            .map(|(r, _)| r.symbol.clone())
            .collect();
        rows.retain(|r| has_words(r, &words) && (!held_only || is_held(r)));
        let failed = market_failure(m, now_ms()).is_some();
        let page = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(self.find_el(cx))
            .children(filter.map(|el| div().flex().child(el)));
        if rows.is_empty() {
            let text = "Everything you own stands here by itself. Add what else you want to follow.";
            let none = words
                .is_empty()
                .then(|| pane::empty("search", "Nothing to watch yet", text, [], &c));
            return page.children(none).into_any_element();
        }
        rows.sort_by(|a, b| match sort.by {
            "price" => sort.numbers(a.last, b.last),
            "day" => sort.numbers(a.day_pct, b.day_pct),
            "ytd" => sort.numbers(a.ytd_pct, b.ytd_pct),
            "high" => sort.numbers(a.from_high_pct, b.from_high_pct),
            _ => sort.words(title(a), title(b)),
        });
        // The symbol, its exchange where the company is on the list twice, and whether you hold it.
        let under: Vec<String> = rows
            .iter()
            .map(|r| {
                let entry = m.watchlist.iter().find(|w| w.symbol == r.symbol);
                let exchange = entry.map(|w| w.exchange.clone()).filter(|_| twin.contains(&r.symbol));
                let parts = [
                    (title(r) != r.symbol).then(|| r.symbol.clone()),
                    exchange.filter(|e| !e.is_empty()),
                    (mine && is_held(r)).then(|| "Held".to_string()),
                ];
                parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
            })
            .collect();
        // The line about a failed sync has the time.
        let (now, quotes) = (now_ms(), quotes_as_of(m));
        let at = quotes.as_ref().map(|q| q.at);
        let newest = at.unwrap_or(now);
        let as_of = quotes
            .filter(|_| !failed)
            .map(|q| note(format!("Prices from {}, {}", when(q.at), q.session), &c));
        let rows: Rc<[WatchRow]> = rows.into();
        let (n, of_menu, me) = (rows.len(), rows.clone(), cx.entity().downgrade());
        let today = crate::finance::view::today();
        let list = table(
            "fn-watchlist",
            &COLUMNS,
            sort,
            cx.processor(|f, sort: Sort, _, cx| {
                f.watch_sort = sort;
                cx.notify();
            }),
            n,
            cx.processor(move |f, i: usize, _, cx| f.watch_row(&rows[i], &under[i], &today, newest, cx)),
        )
        .day(older_day(at, now, now))
        .menu(move |i| {
            let r = of_menu.get(i).filter(|r| !is_held(r))?;
            Some((format!("fn-watch-{}", r.symbol), vec![remove(&r.symbol, me.clone())]))
        });
        let list = div().flex().flex_col().gap(tokens::SPACE_4).child(list).children(as_of);
        page.child(list).into_any_element()
    }

    fn watch_row(&self, r: &WatchRow, under: &str, today: &str, newest: i64, cx: &mut Context<Self>) -> table::Row {
        let c = Theme::of(cx).c;
        let market = self.market.data.as_ref();
        let closes = market.and_then(|m| m.closes.get(&r.symbol));
        let at = market.and_then(|m| m.quotes.get(&r.symbol)).map(|q| q.at);
        let from =
            older_day(at.filter(|_| r.day_pct.is_some()), newest, now_ms()).map(|day| format!("Price from {day}"));
        let line = sparkline(closes.map_or(&[][..], Vec::as_slice), today);
        let line = if line.closes.len() > 1 {
            spark(&line.closes, line.up, &c)
        } else {
            div().into_any_element()
        };
        let more = (!is_held(r)).then(|| {
            let entry = remove(&r.symbol, cx.entity().downgrade());
            menu::more(SharedString::from(format!("fn-watch-more-{}", r.symbol)), vec![entry])
        });
        let change = |n: Option<f64>, color: Hsla| number(n.map_or("-".into(), pct1), color, None);
        let from_high = if r.from_high_pct.is_some() { c.fg } else { c.fg_muted };
        let currency = market.and_then(|m| m.watchlist.iter().find(|w| w.symbol == r.symbol));
        let currency = currency.map_or("", |w| w.currency.as_str());
        let last = format!("{} {currency}", price(r.last));
        let cells = vec![
            named(title(r).to_string(), Some(under.to_string()), &c).into_any_element(),
            line,
            number(last.trim_end().to_owned(), c.fg_strong, None),
            number(r.day_pct.map_or("-".into(), pct1), tone(r.day_pct, &c), from),
            change(r.ytd_pct, tone(r.ytd_pct, &c)),
            change(r.from_high_pct, from_high),
            div().children(more).into_any_element(),
        ];
        let symbol = r.symbol.clone();
        let frame = div().id(SharedString::from(format!("fn-watch-{}", r.symbol)));
        let frame =
            link(frame, &c, cx).on_click(cx.listener(move |f, _, window, cx| f.open(symbol.clone(), window, cx)));
        table::Row { frame, cells }
    }
}

#[cfg(test)]
mod tests {
    // Over the test macro that gpui_kit exports.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn listings_of_one_company_are_twins() {
        let row = |name: &str| WatchRow {
            symbol: String::new(),
            name: name.into(),
            source: "user".into(),
            last: None,
            day_abs: None,
            day_pct: None,
            ytd_pct: None,
            from_high_pct: None,
        };
        let of = |names: &[&str]| twins(&names.iter().map(|n| row(n)).collect::<Vec<_>>());
        assert_eq!(of(&["EXAMPLE CORP", "Example Corp", "Other Inc"]), [true, true, false]);
        assert_eq!(of(&["Sample Works A/S", "SAMPLE WORKS A/S-B"]), [true, true]);
        assert_eq!(of(&["Example Energy", "Example Bank"]), [false, false]);
        // Without a name there is nothing to compare.
        assert_eq!(of(&["", "", "Inc", "Corp"]), [false; 4]);
    }
}
