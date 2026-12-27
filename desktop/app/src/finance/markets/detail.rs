// A stock (its price with your trades on the line, your position, key numbers, earnings, options) or another instrument
// (its price and key numbers from its world row), over the view it was opened from. A number that is not known is left
// out with its label.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::world::no_data_text;
use crate::finance::Finance;
use crate::finance::data::{Bar, Earnings, InstrumentPage, OptionSnap, StockPage};
use crate::finance::market::{
    AskInput, STOCK_PERIODS, STRESS_NOTE, Trade, TradeMarker, against, average_cost, chart_closes, cut, distance,
    key_numbers, period_from, quote_session, range_part, stock_ask, trade_markers, trades_on, vix_term,
};
use crate::finance::portfolio::{compare_chart, percent_lines};
use crate::finance::rules::{add_days, holding_rows, trade_gap};
use crate::finance::table::{self, Column, Sort, number, table};
use crate::finance::view::{
    Word, chart_card, chart_color, colored, fact, fold_head, line, muted, named, nb, note, part, pct1, period_words,
    price, qty, rows, said, section, share, signed, title, today, tone, top, value, when, whole, word,
};
use crate::hub::wiki::AskChat;
use crate::pane;
use crate::theme::Colors;
use crate::theme::chart::{self, Series};
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, kit, tokens};
use crate::time::{day, day_text, local, now_ms};

// The funds Compare offers and the indexes they follow, which have no Compare themselves.
const NOT_COMPARED: [&str; 4] = ["SPY", "QQQ", "SPX", "NDX"];

// The last trades of a stock on its own page.
const TRADES: usize = 3;

const OPTIONS: [Column; 3] = [
    Column::first("", ""),
    Column::new("Call", "", px(96.)),
    Column::new("Put", "", px(96.)),
];

// What the price line and the numbers above it are drawn from.
struct Price<'a> {
    symbol: &'a str,
    currency: &'a str,
    bars: &'a [Bar],
    trades: &'a [TradeMarker],
    last: Option<f64>,
    // When `last` is from, and whether that was after the close.
    at: Option<i64>,
    late: bool,
    day_abs: Option<f64>,
    day_pct: Option<f64>,
    // " USD" after a price; a rate has a percent sign instead.
    unit: String,
    rate: bool,
}

type Act = Box<dyn Fn(&mut Finance, &mut Context<Finance>)>;

impl Price<'_> {
    fn text(&self, n: f64) -> String {
        if self.rate {
            format!("{}%", nb(n, 2, 2))
        } else {
            format!("{}{}", price(Some(n)), self.unit)
        }
    }

    // "+1,2%  +3,40", with as many decimals as the price has.
    fn change(&self, pct: Option<f64>, abs: Option<f64>) -> Option<String> {
        let small = !self.rate && self.last.is_some_and(|l| l.abs() < 10.0);
        let places = if small { 4 } else { 2 };
        let abs = abs.map(|n| format!("{}{}", if n > 0.0 { "+" } else { "" }, nb(n, places, places)));
        let parts: Vec<String> = [pct.map(pct1), abs].into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join("  "))
    }
}

fn trade_text(t: &Trade) -> String {
    let did = if t.buy { "Bought" } else { "Sold" };
    format!("{did} {} at {}", qty(t.quantity), price(Some(t.price)))
}

// The day's change, named by its day when the price is not from today.
fn day_words(p: &Price, today: &str, c: &Colors) -> Vec<Word> {
    let Some(change) = p.change(p.day_pct, None).or_else(|| p.change(None, p.day_abs)) else {
        return vec![];
    };
    let label = match p.at {
        Some(at) if local(at).date().to_string() == today => "today".to_string(),
        Some(at) => format!("on {}", day(at, now_ms())),
        None => "in the last day".to_string(),
    };
    vec![colored(change, tone(p.day_pct.or(p.day_abs), c)), word(label)]
}

// A row for each number that is known.
fn facts(facts: impl IntoIterator<Item = (&'static str, Option<String>)>, c: &Colors) -> Vec<AnyElement> {
    let known = facts.into_iter().filter_map(|(name, text)| Some((name, text?)));
    known
        .map(|(name, text)| fact(format!("fn-fact-{name}"), name, None, text, c).into_any_element())
        .collect()
}

// The low and the high of a year, with a bar where the price is now, and how far it is from both.
fn year_el(p: &Price, low: Option<f64>, high: Option<f64>, c: &Colors) -> Option<AnyElement> {
    let (low, high) = (low?, high?);
    let marker = p.last.and_then(|last| range_part(low, high, last)).map(|part| {
        div()
            .absolute()
            .left(relative(part))
            .top(px(-3.))
            .w(px(2.))
            .h(px(10.))
            .bg(c.fg_strong)
    });
    let from = |end: f64, name: &str| distance(p.last, Some(end)).map(|n| format!("{} from the {name}", pct1(n)));
    let about: Vec<String> = [from(high, "high"), from(low, "low")].into_iter().flatten().collect();
    let bar = div()
        .relative()
        .flex_none()
        .w(px(160.))
        .h(px(4.))
        .rounded_full()
        .bg(c.chart_grid)
        .children(marker);
    let row = line("fn-year")
        .child(named("Lowest and highest in a year", Some(about.join(", ")), c))
        .child(bar)
        .child(value(format!("{} to {}", p.text(low), p.text(high)), c));
    Some(row.into_any_element())
}

fn key_group(year: Option<AnyElement>, facts: Vec<AnyElement>, c: &Colors) -> Option<Div> {
    let all: Vec<AnyElement> = year.into_iter().chain(facts).collect();
    (!all.is_empty()).then(|| part(section("Key numbers", None, c), rows(all, c)))
}

// What was written about the last report, or about the next one.
fn earnings_el(e: &Earnings, c: &Colors) -> Option<Div> {
    if e.summary.is_empty() {
        return None;
    }
    let kind = match e.kind.as_deref() {
        Some("recap") => "Recap",
        Some("preview") => "Preview",
        _ => "Insight",
    };
    let of = e.at.as_ref().map(|d| day_text(d, now_ms()));
    let head: Vec<String> = [Some(kind.to_string()), of].into_iter().flatten().collect();
    let text = div()
        .text_size(tokens::TEXT_SMALL)
        .line_height(tokens::LINE_BODY)
        .child(e.summary.clone());
    let end = muted(head.join(" · "), c).into_any_element();
    Some(part(section("Earnings", Some(end), c), text))
}

// A call and a put side by side, a row for each number at least one of them has.
fn options_table(o: &OptionSnap) -> table::Table {
    let two = |n: f64| nb(n, 2, 2);
    let three = |n: f64| nb(n, 2, 3);
    let percent = |n: f64| format!("{}%", nb(n, 2, 2));
    let row = |label: &'static str, call: Option<f64>, put: Option<f64>, text: &dyn Fn(f64) -> String| {
        let known = call.is_some() || put.is_some();
        known.then(|| (label, [call, put].map(|n| n.map(text).unwrap_or_default())))
    };
    let (call, put) = (&o.call, &o.put);
    let rows: Vec<(&'static str, [String; 2])> = [
        row("Bid", call.bid, put.bid, &two),
        row("Ask", call.ask, put.ask, &two),
        row("Break-even", call.break_even, put.break_even, &two),
        row("Implied volatility", call.iv, put.iv, &percent),
        row("Delta", call.delta, put.delta, &three),
        row("Theta", call.theta, put.theta, &three),
    ]
    .into_iter()
    .flatten()
    .collect();
    table(
        "fn-options",
        &OPTIONS,
        Sort::down(""),
        |_, _, _| {},
        rows.len(),
        move |i, _, cx| {
            let c = Theme::of(cx).c;
            let (label, sides) = &rows[i];
            let label = div().text_color(c.fg_muted).child(*label).into_any_element();
            let sides = sides.iter().map(|text| number(text.clone(), c.fg_strong, None));
            table::Row {
                frame: div().id(("fn-option", i)).into(),
                cells: std::iter::once(label).chain(sides).collect(),
            }
        },
    )
}

impl Finance {
    // What the page of a stock can do: ask about it, and take it off the watchlist.
    fn stock_menu(&self, symbol: &str, ask: String, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        let asks = Entry::new("Ask an agent", "comment", move |_, cx| {
            let text = ask.clone();
            let _ = me.update(cx, |_, cx| {
                cx.emit(AskChat {
                    text,
                    profile: "personal".into(),
                    id: None,
                });
            });
        });
        let mut entries = vec![asks];
        let listed = self
            .market
            .data
            .as_ref()
            .and_then(|m| m.watchlist.iter().find(|w| w.symbol == symbol));
        if listed.is_some_and(|w| w.source != "holding") {
            let (me, symbol) = (cx.entity().downgrade(), symbol.to_owned());
            entries.push(Entry::new("Remove from the watchlist", "trash", move |_, cx| {
                let _ = me.update(cx, |f, cx| f.unwatch(symbol.clone(), cx));
            }));
        }
        menu::more("fn-stock-more", entries).into_any_element()
    }

    // The price, the name with the day's and the period's change, and the card with the line.
    fn price_el(&self, p: &Price, name: &str, more: Option<AnyElement>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let today = today();
        let mut points = cut(p.bars, period_from(self.stock_range, &today).as_deref());
        let compares = self.mine() && !p.rate && !NOT_COMPARED.contains(&p.symbol);
        let index = self.stock_compare.filter(|_| compares);
        let against = index.and_then(|i| against(&points, i, self.closes(i), &today));
        if let Some(lines) = &against {
            // The change above counts from the day both lines start.
            points = cut(&points, lines[0].points.first().map(|b| b.day.as_str()));
        }
        let both = against
            .as_ref()
            .map(|lines| percent_lines(p.symbol.to_string(), lines, &c));
        let trades = trades_on(&points, p.trades);
        let many = points.len() > 1;
        let change = many.then(|| points[points.len() - 1].close - points[0].close);
        let line = Series::new(
            "",
            chart_color(change, &c),
            points.iter().map(|b| (b.day.clone(), b.close)),
        );
        let read = line.read(self.chart.read(cx).day());
        let pointed = read.and_then(|r| r.day);
        let shown = match pointed {
            Some(_) => read.map(|r| r.value),
            None => p.last.or(read.map(|r| r.value)),
        };
        let moved = read.filter(|_| many).and_then(|r| {
            // As the line has it, which is rounded.
            let drawn = both.as_ref().and_then(|b| b[0].read(pointed));
            let pct = drawn.map_or(r.pct, |d| Some(d.value));
            Some((p.change(pct, None)?, p.change(pct, Some(r.change))?))
        });
        let mut words = vec![word(format!("{name},"))];
        if let Some(day) = pointed {
            let on = add_days("1970-01-01", day);
            let done = trades.iter().filter(|t| t.day == on).map(trade_text);
            let said: Vec<String> = std::iter::once(chart::day_text(day)).chain(done).collect();
            words.extend(moved.as_ref().map(|m| colored(m.0.clone(), c.fg)));
            words.push(word(said.join(" · ")));
        } else {
            words.extend(day_words(p, &today, &c));
            if let Some((change, _)) = &moved {
                words.push(word("and"));
                words.push(colored(change.clone(), c.fg));
                words.push(word(period_words(
                    self.stock_range,
                    points.first().map(|b| b.day.as_str()),
                )));
            }
        }
        let session = if p.late { ", after hours" } else { "" };
        let from = p.at.map(|at| format!("Price from {}{session}", when(at)));
        let day_change = p.change(p.day_pct, p.day_abs).map(|t| format!("Last day {t}"));
        let period = moved.as_ref().map(|m| format!("Period {}", m.1));
        let tip: Vec<String> = [from, day_change, period].into_iter().flatten().collect();
        let head = title(shown.map_or_else(|| name.to_owned(), |v| p.text(v)), words, &c);
        let head = div().id("fn-price-head").child(head).tip(tip.join(". "));
        let long = matches!(self.stock_range, "5Y" | "10Y") && !p.rate;
        let on_log = long && self.on_log(p.symbol) && both.is_none();
        let plot = if many {
            let plot = match both {
                Some(both) => compare_chart("fn-price", &self.chart, both),
                None => chart::chart("fn-price", &self.chart, vec![line], |n| {
                    nb(n, 0, if n.abs() < 10.0 { 4 } else { 2 })
                })
                .log(on_log),
            };
            let marks = trades.iter().map(|t| (t.day.clone(), t.buy));
            plot.marks(marks).into_any_element()
        } else {
            note("No price history for this period", &c).into_any_element()
        };
        let periods: Vec<(&'static str, &'static str)> = STOCK_PERIODS.iter().map(|p| (*p, *p)).collect();
        let picker = self.seg(
            "fn-srange",
            &periods,
            self.stock_range,
            |f, v, cx| {
                f.stock_range = v;
                cx.notify();
            },
            cx,
        );
        let compare = index.filter(|_| many).and_then(|_| {
            let other = !matches!(p.currency, "" | "USD");
            let other = other.then(|| format!("{} in {}", p.symbol, p.currency));
            self.compare_el(against.as_deref(), other, cx)
        });
        let lead = on_log.then(|| muted("Log scale", &c).into_any_element());
        let choices = compare
            .map(IntoElement::into_any_element)
            .into_iter()
            .chain([picker])
            .chain(self.chart_menu(p, many && compares, long, on_log, cx));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(top(head, more))
            .child(chart_card(lead, choices, plot, &c))
    }

    // What the line shows: the price, the stock beside an index, or the price on a log scale.
    fn chart_menu(
        &self,
        p: &Price,
        compares: bool,
        long: bool,
        on_log: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let entry = |label: String, on: bool, act: Act| {
            let me = cx.entity().downgrade();
            Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |f, cx| act(f, cx));
            })
        };
        let chosen = self.stock_compare.filter(|_| compares);
        let of = p.symbol.to_owned();
        let plain = entry(
            "Price".into(),
            chosen.is_none() && !on_log,
            Box::new(move |f, cx| {
                f.set_compare(None, cx);
                if f.on_log(&of) {
                    f.toggle_log(&of, cx);
                }
            }),
        );
        let mut entries = vec![plain];
        for (symbol, name) in self.indexes_known().into_iter().filter(|_| compares) {
            let act = Box::new(move |f: &mut Finance, cx: &mut Context<Finance>| f.set_compare(Some(symbol), cx));
            entries.push(entry(format!("Compare with {name}"), chosen == Some(symbol), act));
        }
        if !p.rate {
            let of = p.symbol.to_owned();
            let log = entry(
                "Log scale".into(),
                on_log,
                Box::new(move |f, cx| {
                    f.set_compare(None, cx);
                    f.toggle_log(&of, cx);
                }),
            );
            entries.push(log.note("For 5 and 10 years").disabled(!long).apart());
        }
        (entries.len() > 1).then(|| menu::more("fn-chart-more", entries).into_any_element())
    }

    // Asks IB for the options of a watched stock, which can take 2 minutes; the page may be left.
    fn refresh_options(&mut self, symbol: String, cx: &mut Context<Self>) {
        if self.reading.contains(&symbol) {
            return;
        }
        self.reading.push(symbol.clone());
        cx.notify();
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let of = symbol.clone();
            let got = cx
                .background_spawn(async move { api.finance_options::<OptionSnap>(&of) })
                .await;
            let _ = this.update(cx, |f, cx| {
                f.reading.retain(|s| *s != symbol);
                match got {
                    Ok(Some(o)) => {
                        let other = f.instrument.data.as_mut().and_then(|i| i.stock.as_mut());
                        let pages = [f.stock.data.as_mut(), other];
                        for s in pages.into_iter().flatten().filter(|s| s.entry.symbol == symbol) {
                            s.options = Some(o.clone());
                        }
                    }
                    Ok(None) => f.say(format!("IB has no options for {symbol}"), cx),
                    Err(e) => f.say(format!("Could not read the options of {symbol}: {e}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // The last options read from IB, and Refresh options; none for a stock that is not watched and has none.
    fn options_el(&self, s: &StockPage, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let symbol = s.entry.symbol.clone();
        let watched = self.is_watched(&symbol);
        let o = s.options.as_ref();
        if o.is_none() && !watched {
            return None;
        }
        let open = self.fold("options");
        let of = o.map(|o| format!("{}, strike {}", day_text(&o.expiry, now_ms()), price(Some(o.strike))));
        let head = fold_head("fn-options-head", "Options", of, open, &c)
            .on_click(cx.listener(|f, _, _, cx| f.toggle("options", cx)));
        let body = open.then(|| {
            let at = o.map_or("No options read yet".into(), |o| format!("From {}", when(o.at)));
            let reading = self.reading.contains(&symbol);
            let text = if reading {
                "Reading the options, up to 2 minutes".into()
            } else {
                at
            };
            let refresh = (watched && !reading).then(|| {
                pane::button(
                    "fn-options-refresh",
                    "Refresh from Interactive Brokers",
                    cx,
                    move |f, _, cx| {
                        f.refresh_options(symbol.clone(), cx);
                    },
                )
                .quiet()
            });
            div()
                .flex()
                .flex_col()
                .children(o.map(options_table))
                .child(said(text, refresh, &c))
        });
        Some(div().flex().flex_col().child(head).children(body))
    }

    fn stock_el(&self, s: &StockPage, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let today = today();
        let mine = self.mine();
        let data = self.data.data.as_ref().map(|d| self.named(d)).unwrap_or_default();
        let symbol = s.entry.symbol.as_str();
        let held = if mine { holding_rows(&data, "value") } else { vec![] };
        let k = key_numbers(symbol, s.quote.as_ref(), &held, s.options.as_ref());
        let txns = if mine { data.txns.as_slice() } else { &[] };
        let ask = stock_ask(
            &AskInput {
                symbol,
                name: &s.entry.name,
                currency: &s.entry.currency,
                hidden: !mine,
            },
            &k,
            txns,
            s.earnings.as_ref(),
            s.options.as_ref(),
        );
        let unit = |currency: &str| {
            if currency.is_empty() {
                String::new()
            } else {
                format!(" {currency}")
            }
        };
        let at = k.at.filter(|a| *a > 0);
        let p = Price {
            symbol,
            currency: &s.entry.currency,
            bars: &chart_closes(&s.bars, s.quote.as_ref(), &s.entry.currency),
            trades: &trade_markers(txns, symbol, "10Y", &today),
            last: k.last,
            at,
            late: at.is_some_and(|at| quote_session(at, &s.entry.currency) == "after hours"),
            day_abs: k.day_abs,
            day_pct: k.day_pct,
            unit: unit(&s.entry.currency),
            rate: false,
        };
        let position = k.position.as_ref().filter(|p| p.quantity != 0.0).map(|own| {
            let mine = || held.iter().filter(move |h| h.symbol == symbol);
            let part_of: f64 = mine().filter_map(|h| h.weight).sum();
            let paid_in = mine().next().map_or(String::new(), |h| unit(&h.currency));
            let cost = average_cost(&data, symbol);
            let cost = cost.map(|a| format!("Bought at {}{paid_in} on average", price(Some(a))));
            let of = (part_of > 0.0).then(|| format!(", {} of the portfolio", share(Some(part_of))));
            let count = format!("{} shares{}", qty(own.quantity), of.unwrap_or_default());
            let gain = own.gain_nok.map(|g| {
                let pct = own.gain_pct.map(pct1);
                let about: Vec<String> = [cost.clone(), pct].into_iter().flatten().collect();
                let row = line("fn-own-gain").child(named("Gain", Some(about.join(", ")), &c));
                row.child(value(signed(g), &c).text_color(tone(Some(g), &c)))
                    .into_any_element()
            });
            // Without a gain the price it was bought at has a row of its own.
            let cost = cost.filter(|_| own.gain_nok.is_none());
            let cost = cost.map(|text| line("fn-own-cost").child(named(text, None, &c)).into_any_element());
            let worth = own.value_nok.map_or("-".into(), whole);
            let worth = fact("fn-own-value", "Value", Some(count), worth, &c).into_any_element();
            let trades = data.txns.iter().filter(|t| t.symbol == symbol);
            let trades = trades.filter(|t| t.kind == "buy" || t.kind == "sell");
            let trades: Vec<_> = trades.cloned().collect();
            let mut trades: Vec<_> = trades.iter().collect();
            trades.sort_by(|a, b| b.date.cmp(&a.date));
            let trades = trades.into_iter().take(TRADES).map(|t| {
                let did = if t.kind == "buy" { "Bought" } else { "Sold" };
                let about = format!("{} at {}", day_text(&t.date, now_ms()), price(Some(t.price)));
                let sum = t
                    .amount_nok
                    .map_or_else(|| format!("{} {}", nb(t.amount, 0, 2), t.currency), signed);
                let name = format!("{did} {}", qty(t.quantity.abs()));
                fact(format!("fn-own-{}", t.key), &name, Some(about), sum, &c).into_any_element()
            });
            let all: Vec<AnyElement> = std::iter::once(worth).chain(gain).chain(cost).chain(trades).collect();
            part(section("My position", None, &c), rows(all, &c))
        });
        let gap = if mine { trade_gap(&data, symbol) } else { None };
        let gap = gap.map(|d| {
            let text = format!("Trades before {} come from a statement", day_text(&d, now_ms()));
            let add = pane::button("fn-gap-add", "Add a statement", cx, |f, _, cx| f.open_statement(cx));
            said(text, Some(add.quiet()), &c)
        });
        let percent = |n: Option<f64>| n.map(|n| format!("{}%", nb(n, 2, 2)));
        let implied = if k.iv_from_options {
            "Volatility from options"
        } else {
            "Implied volatility"
        };
        let next = s
            .earnings
            .as_ref()
            .and_then(|e| e.next_date.clone())
            .filter(|d| *d >= today);
        let numbers = facts(
            [
                ("Dividend yield", percent(k.div_yield)),
                ("Volatility, 30 days", percent(k.hv)),
                (implied, percent(k.iv)),
                ("Next report", next.map(|d| day_text(&d, now_ms()))),
            ],
            &c,
        );
        let name = if s.entry.name.is_empty() { symbol } else { &s.entry.name };
        let more = self.stock_menu(symbol, ask, cx);
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_32)
            .child(self.price_el(&p, name, Some(more), cx))
            .children(position)
            .children(gap)
            .children(key_group(year_el(&p, k.low52, k.high52, &c), numbers, &c))
            .children(s.earnings.as_ref().and_then(|e| earnings_el(e, &c)))
            .children(self.options_el(s, cx))
    }

    fn instrument_el(&self, p: &InstrumentPage, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let r = p.row.as_ref();
        let opened = p.opened.as_ref().and_then(|o| o["name"].as_str().map(str::to_string));
        let name = r
            .map(|r| r.name.clone())
            .or(opened)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| p.key.clone());
        let symbol = r.map_or(p.key.clone(), |r| r.symbol.clone());
        let (via, label) = r.map_or((None, None), |r| (r.via.clone(), r.label.clone()));
        let sub: Vec<String> = [Some(symbol).filter(|s| *s != name), via, label]
            .into_iter()
            .flatten()
            .collect();
        if p.status != "ok" {
            let body = if p.status == "unavailable" {
                note(no_data_text(&p.status, p.reason.as_deref()), &c)
            } else if p.loading {
                kit::loading_lines("fn-history-loading", 6)
            } else {
                note("Not synced yet", &c)
            };
            let head = title(name, [word(sub.join(" · "))], &c);
            return div().flex().flex_col().gap(tokens::SPACE_24).child(head).child(body);
        }
        let today = today();
        let last = r.and_then(|r| r.last).or_else(|| p.quote.as_ref().and_then(|q| q.last));
        let year = || {
            let from = add_days(&today, -365);
            let closes = p.bars.iter().filter(move |b| b.day > from).map(|b| b.close);
            closes.chain(last)
        };
        let (low, high) = (year().reduce(f64::min), year().reduce(f64::max));
        let ch = r.map(|r| r.changes.clone()).unwrap_or_default();
        let price_of = Price {
            symbol: r.map_or(p.key.as_str(), |r| r.symbol.as_str()),
            currency: r.map_or("", |r| r.currency.as_str()),
            bars: &p.bars,
            trades: &[],
            last,
            at: r
                .and_then(|r| r.at)
                .or_else(|| p.quote.as_ref().map(|q| q.at))
                .filter(|a| *a > 0),
            late: false,
            day_abs: r.and_then(|r| r.day_abs),
            day_pct: ch.day,
            unit: String::new(),
            rate: r.is_some_and(|r| r.kind == "rate"),
        };
        let vix = (p.key.starts_with("VIX") && !p.key.starts_with("VIX9"))
            .then_some(self.market.data.as_ref())
            .flatten()
            .map(|m| {
                let t = vix_term(&m.gauges, &m.closes);
                let list = t.points.iter().map(|pt| {
                    let moved = pt
                        .day_abs
                        .map(|d| format!("{}{} today", if d > 0.0 { "+" } else { "" }, nb(d, 2, 2)));
                    let about = [Some(pt.symbol.clone()), moved]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>();
                    let id = format!("fn-vix-{}", pt.symbol);
                    fact(id, &pt.label, Some(about.join(", ")), price(pt.last), &c).into_any_element()
                });
                let list: Vec<AnyElement> = list.collect();
                let stress = t.stress.then(|| note(STRESS_NOTE, &c).text_color(c.warn));
                part(
                    section("By length", None, &c),
                    div().children(stress).child(rows(list, &c)),
                )
            });
        let changes = facts(
            [
                ("In the past month", ch.m1.map(pct1)),
                ("This year", ch.ytd.map(pct1)),
                ("In the past year", ch.y1.map(pct1)),
                ("In the past 5 years", ch.y5.map(pct1)),
                ("In the past 10 years", ch.y10.map(pct1)),
            ],
            &c,
        );
        let sub = (!sub.is_empty()).then(|| note(sub.join(" · "), &c));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_32)
            .child(self.price_el(&price_of, &name, None, cx))
            .children(vix)
            .children(key_group(year_el(&price_of, low, high, &c), changes, &c))
            .children(sub)
    }

    // The name and the symbol of what is still loading, from the list it was opened from.
    pub(in crate::finance) fn known(&self, key: &str) -> Option<(String, String)> {
        let watched = self.market.data.as_ref().and_then(|m| {
            let w = m.watchlist.iter().find(|w| w.symbol == key)?;
            Some((w.name.clone(), w.symbol.clone()))
        });
        let world = || {
            let w = self.world.data.as_ref()?;
            let sections = w.regions.iter().chain([&w.macro_, &w.companies, &w.sectors]);
            let r = sections.flat_map(|s| &s.rows).find(|r| r.key == key)?;
            Some((r.name.clone(), r.symbol.clone()))
        };
        watched.or_else(world).filter(|(name, _)| !name.is_empty())
    }

    pub(crate) fn detail_el(&self, cx: &mut Context<Self>) -> Div {
        let key = self.detail.clone().unwrap_or_default();
        let err = if self.is_watched(&key) {
            if let Some(s) = self.stock.data.clone() {
                return self.stock_el(&s, cx);
            }
            self.stock.error.clone()
        } else {
            match self.instrument.data.clone() {
                Some(p) => match &p.stock {
                    Some(s) => return self.stock_el(s, cx),
                    None => return self.instrument_el(&p, cx),
                },
                None => self.instrument.error.clone(),
            }
        };
        let name = self.known(&key).map_or_else(|| key.clone(), |k| k.0);
        let body = match err {
            Some(e) => self.failed(format!("Could not load {key}: {e}"), cx),
            None => kit::loading_lines("fn-detail-loading", 6),
        };
        let head = title(name, [], &Theme::of(cx).c);
        div().flex().flex_col().gap(tokens::SPACE_24).child(head).child(body)
    }
}
