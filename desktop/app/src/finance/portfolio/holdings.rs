// The holdings in one table: the account, a line of 3 months, how each moved, its gain and its value. One account's page
// has the same table without the account and the line.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use crate::finance::Finance;
use crate::finance::data::{FinanceData, Quote};
use crate::finance::market::{sparkline, watch_rows};
use crate::finance::rules::{HoldingRow, holding_rows, older_day};
use crate::finance::table::{self, Column, Sort, number, table};
use crate::finance::view::{
    link, muted, named, note, part, pct1, price, qty, section, share, show_more, signed, tone, whole,
};
use crate::theme::Theme;
use crate::theme::chart::spark;
use crate::theme::menu::Entry;
use crate::time::now_ms;

const COLUMNS: [Column; 7] = [
    Column::first("Name", "name"),
    Column::new("Account", "account", px(120.)).words().wide_only(),
    Column::new("3 months", "", px(64.)).wide_only(),
    Column::new("Today", "day", px(64.)),
    Column::new("This year", "ytd", px(72.)).wide_only(),
    Column::new("Gain", "gain", px(88.)),
    Column::new("Value", "value", px(88.)),
];
const OF_ONE: [Column; 5] = [
    Column::first("Name", "name"),
    Column::new("Today", "day", px(64.)),
    Column::new("This year", "ytd", px(72.)).wide_only(),
    Column::new("Gain", "gain", px(88.)),
    Column::new("Value", "value", px(88.)),
];
const FIRST: usize = 8;

pub(super) fn title(r: &HoldingRow) -> &str {
    if r.name.is_empty() { &r.symbol } else { &r.name }
}

// A holding with what the market data says about it.
struct Held {
    row: HoldingRow,
    account: String,
    ytd: Option<f64>,
}

impl Finance {
    fn quote(&self, symbol: &str) -> Option<&Quote> {
        self.market.data.as_ref()?.quotes.get(symbol)
    }

    fn day_pct(&self, symbol: &str) -> Option<f64> {
        self.quote(symbol)?.day_pct
    }

    fn held(&self, d: &FinanceData, account: &str) -> Vec<Held> {
        let sort = self.holding_sort;
        let year = self.market.data.as_ref().map(watch_rows).unwrap_or_default();
        let name = |id: &str| {
            d.accounts
                .iter()
                .find(|a| a.id == id)
                .map_or("", |a| &a.name)
                .to_owned()
        };
        let rows = holding_rows(d, "value").into_iter();
        let mut rows: Vec<Held> = rows
            .filter(|r| account.is_empty() || r.account_id == account)
            .map(|row| Held {
                account: name(&row.account_id),
                ytd: year.iter().find(|w| w.symbol == row.symbol).and_then(|w| w.ytd_pct),
                row,
            })
            .collect();
        rows.sort_by(|a, b| match sort.by {
            "name" => sort.words(title(&a.row), title(&b.row)),
            "account" => sort.words(&a.account, &b.account),
            "day" => sort.numbers(self.day_pct(&a.row.symbol), self.day_pct(&b.row.symbol)),
            "ytd" => sort.numbers(a.ytd, b.ytd),
            "gain" => sort.numbers(a.row.gain_nok, b.row.gain_nok),
            _ => sort.numbers(a.row.value_nok, b.row.value_nok),
        });
        rows
    }

    pub(super) fn holdings_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let known = d.accounts.iter().any(|a| a.id == self.account);
        let account = if known { self.account.clone() } else { String::new() };
        let head = section("Holdings", self.account_pick(d, &account, cx), &c);
        part(head, self.holdings_table(d, &account, false, cx))
    }

    // `one` is the table on an account's own page.
    pub(super) fn holdings_table(
        &self,
        d: &FinanceData,
        account: &str,
        one: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = Theme::of(cx).c;
        let rows = self.held(d, account);
        let n = rows.len();
        if n == 0 {
            return note("No holdings", &c).into_any_element();
        }
        let shown = if self.all_holdings { n } else { n.min(FIRST) };
        let more = (shown < n).then(|| {
            show_more("fn-all-holdings", format!("Show {} more", n - shown), &c, cx).on_click(cx.listener(
                |f, _, _, cx| {
                    f.all_holdings = true;
                    cx.notify();
                },
            ))
        });
        let today = crate::finance::view::today();
        let now = now_ms();
        let at = rows
            .iter()
            .filter_map(|r| self.quote(&r.row.symbol))
            .map(|q| q.at)
            .max();
        let newest = at.unwrap_or(now);
        table(
            "fn-holdings",
            if one { &OF_ONE } else { &COLUMNS },
            self.holding_sort,
            cx.processor(|f, sort: Sort, _, cx| {
                f.holding_sort = sort;
                cx.notify();
            }),
            shown,
            cx.processor(move |f, i: usize, _, cx| f.holding_row(&rows[i], one, &today, newest, cx)),
        )
        .day(older_day(at, now, now))
        .foot(more)
        .into_any_element()
    }

    fn account_pick(&self, d: &FinanceData, account: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        if d.accounts.len() < 2 {
            return None;
        }
        let all = (String::new(), "All accounts".to_string());
        let accounts = d.accounts.iter().map(|a| (a.id.clone(), a.name.clone()));
        let choices: Vec<(String, String)> = std::iter::once(all).chain(accounts).collect();
        let label = choices.iter().find(|(id, _)| id == account).map(|c| c.1.clone());
        let entries = choices.into_iter().map(|(id, name)| {
            let (me, on) = (cx.entity().downgrade(), id == account);
            Entry::toggle(name, on, move |_, cx| {
                let _ = me.update(cx, |f, cx| {
                    f.account = id.clone();
                    cx.notify();
                });
            })
        });
        let button = Button::new("fn-accounts-pick", label.unwrap_or_default()).quiet();
        Some(button.menu(entries.collect()).into_any_element())
    }

    fn holding_row(&self, h: &Held, one: bool, today: &str, newest: i64, cx: &mut Context<Self>) -> table::Row {
        let c = Theme::of(cx).c;
        let r = &h.row;
        let bars = self.market.data.as_ref().and_then(|m| m.closes.get(&r.symbol));
        let line = sparkline(bars.map_or(&[][..], Vec::as_slice), today);
        let line = if line.closes.len() > 1 {
            spark(&line.closes, line.up, &c)
        } else {
            div().into_any_element()
        };
        let day = self.day_pct(&r.symbol);
        let from = self.quote(&r.symbol).filter(|_| day.is_some());
        let from = older_day(from.map(|q| q.at), newest, now_ms()).map(|day| format!("Price from {day}"));
        // The value is in NOK, so a share quoted in another currency says its price there.
        let foreign = (r.currency != "NOK" && r.quantity != 0.0)
            .then(|| format!("Price {} {}", price(Some(r.value_local / r.quantity)), r.currency));
        let weight = r.weight.map(|w| format!("{} of the portfolio", share(Some(w))));
        let value = match r.value_nok {
            Some(v) => whole(v),
            None => format!("{} {}", qty(r.value_local), r.currency),
        };
        let more: Vec<String> = [weight, foreign].into_iter().flatten().collect();
        let percent = |n: Option<f64>, more| number(n.map_or("-".into(), pct1), tone(n, &c), more);
        let gain = r.gain_nok.map_or("-".into(), signed);
        let symbol = Some(r.symbol.clone()).filter(|s| *s != title(r));
        let mut cells = vec![named(title(r).to_string(), symbol, &c).into_any_element()];
        if !one {
            cells.push(muted(h.account.clone(), &c).w_full().truncate().into_any_element());
            cells.push(line);
        }
        cells.extend([
            percent(day, from),
            percent(h.ytd, None),
            number(gain, tone(r.gain_nok, &c), r.gain_pct.map(pct1)),
            number(value, c.fg_strong, Some(more.join(". "))),
        ]);
        let frame = div().id(SharedString::from(format!("fn-holding-{}-{}", r.account_id, r.symbol)));
        let symbol = r.symbol.clone();
        let frame = if symbol.is_empty() {
            frame.into()
        } else {
            link(frame, &c, cx).on_click(cx.listener(move |f, _, window, cx| f.open(symbol.clone(), window, cx)))
        };
        table::Row { frame, cells }
    }
}
