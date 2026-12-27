// Transactions, behind Portfolio: the search with its filter, then one list with a heading for each month. This year
// shows first; the search looks in all years.
use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Filter, FilterBar};

use crate::finance::Finance;
use crate::finance::data::{FinanceData, Txn};
use crate::finance::rules::{EXCHANGE, TXN_TYPES, TxnFilter, is_exchange, no_trades, shown_txns};
use crate::finance::view::{LINE_H, line, muted, named, nb, qty, section, show_more, signed, told, value};
use crate::format::capital;
use crate::pane;
use crate::theme::in_view::blocks_in_view;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{self, now_ms};

const DAY_W: Pixels = px(64.);
const ACCOUNT_W: Pixels = px(120.);
const AMOUNT_W: Pixels = px(88.);
const HEAD_H: Pixels = tokens::H_LIST;

fn at(day: &str) -> Option<i64> {
    time::parse(&format!("{day}T12:00:00"))
}

// Rows in the order of their days as one list per month. Without `years`, those of the newest `keep` years.
fn by_month(rows: &[&Txn], keep: Option<usize>) -> Vec<Vec<Txn>> {
    let year = |t: &Txn| t.date.get(..4).unwrap_or_default().to_owned();
    let mut years: Vec<String> = rows.iter().map(|t| year(t)).collect();
    years.dedup();
    years.truncate(keep.unwrap_or(years.len()));
    rows.chunk_by(|a, b| a.date.get(..7) == b.date.get(..7))
        .filter(|month| years.contains(&year(month[0])))
        .map(|month| month.iter().map(|t| (*t).clone()).collect())
        .collect()
}

// The newest of them, each of its own.
pub(super) fn newest(rows: Vec<&Txn>, n: usize) -> Vec<Txn> {
    rows.into_iter().take(n).cloned().collect()
}

fn money(n: f64, currency: &str) -> String {
    format!("{} {currency}", nb(n, 0, 2))
}

// "Bought 23 Sunrise Solar", "Dividend from Mill Bank", "Deposit".
fn what(t: &Txn) -> String {
    let name = if t.name.is_empty() { &t.symbol } else { &t.name };
    let n = qty(t.quantity.abs());
    match t.kind.as_str() {
        "buy" => format!("Bought {n} {name}"),
        "sell" => format!("Sold {n} {name}"),
        "dividend" if !name.is_empty() => format!("Dividend from {name}"),
        _ if is_exchange(t) => format!("Exchanged {name}"),
        kind => capital(kind),
    }
}

// The price, or what a row is about that has none.
fn beside(t: &Txn) -> String {
    if t.price > 0.0 && matches!(t.kind.as_str(), "buy" | "sell") {
        return money(t.price, &t.currency);
    }
    let named = matches!(t.kind.as_str(), "buy" | "sell" | "dividend") || is_exchange(t);
    if named { String::new() } else { t.name.clone() }
}

// What the mouse gets to read on the amount: the money it was in, and the fee.
fn details(t: &Txn) -> String {
    let own = (t.currency != "NOK" && t.amount_nok.is_some()).then(|| money(t.amount, &t.currency));
    let fee = (t.fee > 0.0).then(|| format!("fee {}", money(t.fee, &t.currency)));
    [own, fee].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

pub(super) fn kind_name(kind: &str) -> String {
    match kind {
        "buy" => "Bought".into(),
        "sell" => "Sold".into(),
        EXCHANGE => "Currency exchange".into(),
        kind => capital(kind),
    }
}

impl Finance {
    pub(super) fn transactions_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let add = |cx: &mut Context<Self>| {
            pane::button("fn-statement-add", "Add a statement", cx, |f, _, cx| {
                f.open_statement(cx)
            })
        };
        if d.txns.is_empty() {
            let add = add(cx).primary();
            let text = "Older ones come from a statement of Interactive Brokers.";
            return pane::empty("graph-line", "No transactions yet", text, [add], &c).into_any_element();
        }
        let older = no_trades(&d.txns, now_ms()).map(|text| super::said(text, Some(add(cx).quiet()), &c));
        let rows = shown_txns(&d.txns, &self.txn);
        let set = self.txn.is_set();
        // What was searched for is shown in full.
        let keep = (!set).then_some(self.txn_years);
        let months: Vec<Rc<Vec<Txn>>> = by_month(&rows, keep).into_iter().map(Rc::new).collect();
        let last = months.last().and_then(|m| m.last()).map(|t| t.date.clone());
        let next = last.and_then(|last| {
            rows.iter()
                .map(|t| t.date.as_str())
                .find(|d| *d < last.as_str() && d.get(..4) != last.get(..4))
        });
        let more = next.filter(|_| !set).and_then(|d| d.get(..4)).map(|year| {
            show_more("fn-txn-year", format!("Show {year}"), &c, cx).on_click(cx.listener(|f, _, _, cx| {
                f.txn_years += 1;
                cx.notify();
            }))
        });
        let none = rows.is_empty().then(|| {
            let text = if self.txn.text.is_empty() {
                "None of this kind"
            } else {
                "No transactions match"
            };
            pane::empty("graph-line", text, "", [], &c)
        });
        let heights: Vec<Pixels> = months
            .iter()
            .map(|m| HEAD_H + tokens::SPACE_4 + LINE_H * m.len() as f32)
            .collect();
        let list = blocks_in_view(
            heights,
            tokens::SPACE_24,
            cx.processor(move |f: &mut Self, i: usize, _, cx| {
                let c = Theme::of(cx).c;
                let month = &months[i];
                let name = at(&month[0].date).map_or_else(|| month[0].date.clone(), |t| time::month(t, now_ms()));
                let list: Vec<AnyElement> = month.iter().map(|t| f.txn_row(t, &c, cx)).collect();
                super::part(section(name, None, &c).h(HEAD_H), super::rows(list, &c)).into_any_element()
            }),
        );
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(self.txn_search(d, &c, cx))
            .children(self.txn_filters(d, cx))
            .children(older)
            .children(none)
            .child(list)
            .children(more)
            .into_any_element()
    }

    fn txn_search(&self, d: &FinanceData, c: &Colors, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .child(kit::icon("search", tokens::ICON, c.fg_muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.txn_text).appearance(false)),
            )
            .child(menu::filter("fn-txn-filter", self.txn_entries(d, true, true, cx)))
    }

    // One kind and one account at a time; the one that is on turns off again.
    fn txn_entries(&self, d: &FinanceData, kinds: bool, accounts: bool, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.entity();
        let mut entries: Vec<Entry> = vec![];
        for kind in TXN_TYPES.into_iter().chain([EXCHANGE]).filter(|_| kinds) {
            let on = self.txn.kind == kind;
            let me = me.clone();
            entries.push(Entry::toggle(kind_name(kind), on, move |_, cx| {
                let next = if on { "" } else { kind };
                me.update(cx, |f, cx| f.set_txn(|t| t.kind = next.into(), cx));
            }));
        }
        for (i, a) in d
            .accounts
            .iter()
            .enumerate()
            .filter(|_| accounts && d.accounts.len() > 1)
        {
            let on = self.txn.account == a.id;
            let (me, next) = (me.clone(), if on { String::new() } else { a.id.clone() });
            let entry = Entry::toggle(a.name.clone(), on, move |_, cx| {
                me.update(cx, |f, cx| f.set_txn(|t| t.account.clone_from(&next), cx));
            });
            entries.push(if i == 0 && kinds { entry.apart() } else { entry });
        }
        entries
    }

    // The kind and the account that are on, each a chip that can be taken off.
    fn txn_filters(&self, d: &FinanceData, cx: &Context<Self>) -> Option<FilterBar> {
        let account = d.accounts.iter().find(|a| a.id == self.txn.account);
        if self.txn.kind.is_empty() && account.is_none() {
            return None;
        }
        let mut bar = FilterBar::new("fn-txn-filters", "Filters");
        let chip = |id: &'static str, name: &'static str, text: String, entries, off: fn(&mut TxnFilter)| {
            let off = on(cx, move |f, _, cx| f.set_txn(off, cx));
            let chip = Filter::new(id, name).how("is", vec![]).values(text, entries);
            chip.on_remove(move |_, window, cx| off(window, cx))
        };
        if !self.txn.kind.is_empty() {
            let entries = self.txn_entries(d, true, false, cx);
            bar = bar.filter(chip("kind", "Kind", kind_name(&self.txn.kind), entries, |t| {
                t.kind.clear()
            }));
        }
        if let Some(a) = account {
            let entries = self.txn_entries(d, false, true, cx);
            bar = bar.filter(chip("account", "Account", a.name.clone(), entries, |t| {
                t.account.clear()
            }));
        }
        let clear = on(cx, |f, _, cx| {
            f.set_txn(
                |t| {
                    t.kind.clear();
                    t.account.clear();
                },
                cx,
            );
        });
        Some(bar.on_clear(move |_, window, cx| clear(window, cx)))
    }

    pub(super) fn txn_row(&self, t: &Txn, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let accounts = self.data.data.as_ref().map_or(&[][..], |d| d.accounts.as_slice());
        let account = accounts.iter().find(|a| accounts.len() > 1 && a.id == t.account_id);
        let day = at(&t.date).map_or_else(|| t.date.clone(), |t| time::local(t).strftime("%-d %b").to_string());
        let amount = match t.amount_nok {
            Some(n) => signed(n),
            None => format!(
                "{}{}",
                if t.amount > 0.0 { "+" } else { "" },
                money(t.amount, &t.currency)
            ),
        };
        let row = line(SharedString::from(format!("fn-txn-{}", t.key)))
            .child(muted(day, c).w(DAY_W))
            .child(named(what(t), Some(beside(t)), c))
            .children(account.map(|a| muted(a.name.clone(), c).w(ACCOUNT_W).truncate()))
            .child(told(
                "fn-amount",
                value(amount, c).min_w(AMOUNT_W).text_right(),
                Some(details(t)),
            ));
        if t.symbol.is_empty() || !self.is_watched(&t.symbol) {
            return row.into_any_element();
        }
        let symbol = t.symbol.clone();
        crate::finance::view::link(row, c, cx)
            .on_click(cx.listener(move |f, _, window, cx| f.open(symbol.clone(), window, cx)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    // Over the test macro that gpui_kit exports.
    use core::prelude::v1::test;

    use super::*;
    use crate::finance::rules::{TxnFilter, last_trade, last_txn};

    fn txn(date: &str, key: &str) -> Txn {
        Txn {
            date: date.into(),
            key: key.into(),
            ..Default::default()
        }
    }

    #[test]
    fn an_exchange_is_no_transaction_of_yours() {
        let of = |date: &str, kind: &str, symbol: &str| Txn {
            kind: kind.into(),
            symbol: symbol.into(),
            ..txn(date, date)
        };
        let mut all = vec![
            of("2025-11-28", "other", "USD.NOK"),
            of("2026-11-14", "dividend", "EXC"),
            of("2026-12-15", "other", "EUR.NOK"),
            // A symbol with a dot, and a row of another kind without one.
            of("2026-10-02", "other", "NOVO.B"),
        ];
        let now = time::parse("2026-12-22T12:00:00").unwrap();
        let shown = |kind: &str| -> Vec<String> {
            let f = TxnFilter {
                kind: kind.into(),
                ..Default::default()
            };
            shown_txns(&all, &f).iter().map(|t| t.date.clone()).collect()
        };
        assert_eq!(shown(""), ["2026-11-14", "2026-10-02"]);
        assert_eq!(shown("other"), ["2026-10-02"]);
        assert_eq!(shown(EXCHANGE), ["2026-12-15", "2025-11-28"]);
        assert_eq!(last_txn(&all), Some("2026-11-14"));
        assert_eq!(last_txn(&all[..1]), None);
        assert_eq!(
            no_trades(&all, now).as_deref(),
            Some("No buys or sells since 28 Nov 2025. Older ones come from a statement")
        );
        assert_eq!(
            no_trades(&[], now).as_deref(),
            Some("No buys or sells yet. Older ones come from a statement")
        );
        all.push(of("2026-12-01", "sell", "EXC"));
        assert_eq!(no_trades(&all, now), None);
        // A dividend after it is no trade, and of one day the first on the page counts.
        all.push(of("2026-12-02", "dividend", "EXC"));
        all.push(Txn {
            key: "0".into(),
            ..of("2026-12-01", "buy", "ABC")
        });
        assert_eq!(last_trade(&all).map(|t| t.symbol.as_str()), Some("ABC"));
        assert_eq!(last_trade(&all[..4]), None);
    }

    #[test]
    fn a_row_says_what_was_traded() {
        let mut t = txn("2026-11-20", "a");
        (t.kind, t.name, t.symbol, t.currency) = ("sell".into(), "Example Corp".into(), "EXC".into(), "USD".into());
        (t.quantity, t.price, t.fee) = (-10.0, 230.5, 1.0);
        assert_eq!(
            (what(&t), beside(&t)),
            ("Sold 10 Example Corp".into(), "230,5 USD".into())
        );
        assert_eq!(details(&t), "fee 1 USD");
        (t.kind, t.quantity, t.price, t.fee) = ("dividend".into(), 0.0, 0.0, 0.0);
        (t.amount, t.amount_nok) = (12.5, Some(130.0));
        assert_eq!(
            (what(&t), beside(&t)),
            ("Dividend from Example Corp".into(), String::new())
        );
        assert_eq!(details(&t), "12,5 USD");
    }
}
