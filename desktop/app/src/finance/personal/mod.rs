// Cash, Income, Budget and Pension, behind Overview (`overview.rs`): the number, one chart where it helps, and rows.
// `edit.rs` has their forms, `home_loan.rs` is Home.
pub(super) mod edit;
pub(super) mod home_loan;
pub(super) mod overview;
pub mod rules;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::finance::Finance;
use crate::finance::data::{Payslip, PersonalData};
use crate::finance::market::period_from;
use crate::finance::table::{self, Column, Sort, number, table};
use crate::finance::view::{
    chart_card, chart_name, chevron, colored, fact, line, link, muted, named, nb, nok, part, pct1, rows, section,
    share, signed, title, today, top, value, whole, word,
};
use crate::format::capital;
use crate::theme::Colors;
use crate::theme::kit::Tip as _;
use crate::theme::{Theme, kit, tokens};
use crate::time::{day_long, now_ms, parse};
use edit::Edit;
use rules::{
    IncomeTotal, YearState, budget_summary, cash_summary, income_totals, last_months, net_change, year_from, year_state,
};

const MONTHS: i32 = 12;
const BARS_H: f32 = 160.;
const YEARS: [Column; 5] = [
    Column::first("Year", ""),
    Column::new("Before tax", "", px(104.)),
    Column::new("Tax", "", px(96.)).wide_only(),
    Column::new("After tax", "", px(152.)),
    Column::new("Rate", "", px(64.)),
];

// "Dec 2026", or "Dec", for a YYYY-MM month.
fn month_text(month: &str, form: &str) -> String {
    let day = format!("{month}-01").parse::<jiff::civil::Date>();
    day.map_or_else(|_| month.to_string(), |d| d.strftime(form).to_string())
}

// "from 3 February", for the day a number is from.
fn from_day(day: Option<&str>) -> Option<String> {
    let day = day.filter(|d| !d.is_empty())?;
    let at = parse(&format!("{day}T12:00:00"));
    Some(format!(
        "from {}",
        at.map_or_else(|| day.to_owned(), |t| day_long(t, now_ms()))
    ))
}

// What the mouse gets to read on a month.
fn slip_text(p: &Payslip) -> String {
    let parts = [("before tax", p.gross), ("tax", p.tax), ("after tax", p.net)];
    let known = parts
        .into_iter()
        .filter_map(|(name, n)| Some(format!("{name} {}", nok(Some(n?)))));
    format!(
        "{}: {}",
        month_text(&p.month, "%b %Y"),
        known.collect::<Vec<_>>().join(", ")
    )
}

// A column per month with what came in after tax. The columns touch, so their lower edges make one line.
fn month_bars(months: &[(String, Option<&Payslip>)], c: &Colors) -> Div {
    let slips = months.iter().filter_map(|(_, p)| p.and_then(|p| p.net));
    let top = slips.fold(1.0, f64::max);
    let columns = months.iter().map(|(month, slip)| {
        let h = (slip.and_then(|p| p.net).unwrap_or(0.0).max(0.0) / top) as f32 * BARS_H;
        div()
            .id(SharedString::from(format!("fn-month-{month}")))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .items_center()
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_center()
                    .w_full()
                    .h(px(BARS_H))
                    .child(div().w(px(36.)).max_w(relative(0.8)).h(px(h)).bg(c.chart2)),
            )
            .child(div().w_full().h(tokens::LINE).bg(c.chart_grid))
            .child(
                div()
                    .pt(tokens::SPACE_6)
                    .text_size(tokens::TEXT_META)
                    .text_color(c.fg_muted)
                    .child(month_text(month, "%b")),
            )
            .when_some(*slip, |d, p| d.tip(slip_text(p)))
    });
    div().flex().w_full().children(columns)
}

fn year_row(y: &IncomeTotal, state: YearState, frame: kit::Stop, c: &Colors) -> table::Row {
    let known = state != YearState::Missing;
    let from = year_from(y, state);
    let amount = |n: Option<f64>| n.filter(|_| known).map_or(String::new(), whole);
    let rate = y
        .tax_pct()
        .filter(|_| known)
        .map_or(String::new(), |n| format!("{}%", nb(n, 1, 1)));
    let net = if known {
        number(amount(y.known_net()), c.fg_strong, None)
    } else {
        number("Not known", c.fg_muted, None)
    };
    table::Row {
        frame,
        cells: vec![
            named(y.year.to_string(), Some(from), c).into_any_element(),
            number(amount(y.gross), c.fg, None),
            number(amount(y.tax), c.fg, None),
            net,
            number(rate, c.fg_muted, None),
        ],
    }
}

fn page() -> Div {
    div().flex().flex_col().gap(tokens::SPACE_24)
}

impl Finance {
    fn top_el(&self, head: Div, edit: Edit, cx: &mut Context<Self>) -> Div {
        top(head, [self.edit_button(edit, cx).into_any_element()])
    }

    pub(super) fn cash_el(&self, d: &PersonalData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let s = cash_summary(d);
        let words = s
            .months_covered
            .map(|n| word(format!("Covers {} months of outgoings", nb(n, 0, 1))));
        let mut accounts = d.cash.clone();
        accounts.sort_by(|a, b| b.balance.total_cmp(&a.balance));
        let list = accounts.iter().map(|a| {
            let bank = (!a.bank.is_empty()).then(|| a.bank.clone());
            let about = [bank, from_day(Some(&a.as_of))]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
            let about = capital(&about);
            let edit = Edit::Cash(Some(a.clone()));
            let row = fact(format!("fn-cash-{}", a.id), &a.name, Some(about), whole(a.balance), &c).child(chevron(&c));
            link(row, &c, cx)
                .on_click(cx.listener(move |f, _, window, cx| f.start_edit(edit.clone(), window, cx)))
                .into_any_element()
        });
        let list: Vec<AnyElement> = list.collect();
        page()
            .child(self.top_el(title(nok(Some(s.total)), words, &c), Edit::Cash(None), cx))
            .child(rows(list, &c))
    }

    pub(super) fn income_el(&self, d: &PersonalData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let years = income_totals(d);
        let Some(newest) = years.first() else {
            return div();
        };
        let today = today();
        let state = year_state(newest, &d.payslips, &today);
        let year = newest.year;
        let head = if state == YearState::Missing {
            title(
                "Not known",
                [word(format!("{} in {year}", year_from(newest, state)))],
                &c,
            )
        } else {
            let so_far = if state == YearState::SoFar { " so far" } else { "" };
            let change = net_change(&d.payslips, year);
            let mut words = vec![word(format!("After tax in {year}{so_far}"))];
            if let Some(n) = change {
                words = vec![
                    word(format!("After tax in {year}{so_far},")),
                    colored(pct1(n), c.fg),
                    word(format!("from {}", year - 1)),
                ];
            }
            title(nok(newest.known_net()), words, &c)
        };
        let months = last_months(&d.payslips, MONTHS);
        let paid = |p: &Payslip| p.net.is_some();
        let bars = months.iter().any(|(_, p)| p.is_some_and(paid)).then(|| {
            chart_card(
                Some(chart_name("After tax each month", &c)),
                [],
                month_bars(&months, &c),
                &c,
            )
        });
        let picked = self
            .income_year
            .or_else(|| Some(years.iter().find(|y| y.months > 0)?.year));
        let slips = picked.map(|year| self.slips_el(d, year, &today, cx));
        let states: Vec<_> = years.iter().map(|y| year_state(y, &d.payslips, &today)).collect();
        let me = cx.entity().downgrade();
        let n = years.len();
        let per_year = table(
            "fn-income-years",
            &YEARS,
            Sort::down("year"),
            |_, _, _| {},
            n,
            move |i, _, cx| {
                let (me, year) = (me.clone(), years[i].year);
                let row = div().id(SharedString::from(format!("fn-income-{year}")));
                let frame = link(row, &c, cx).on_click(move |_, _, cx| {
                    let _ = me.update(cx, |f, cx| {
                        f.income_year = Some(year);
                        cx.notify();
                    });
                });
                year_row(&years[i], states[i], frame, &c)
            },
        );
        page()
            .child(self.top_el(head, Edit::Slip(None, String::new()), cx))
            .children(bars)
            .child(part(section("Each year", None, &c), per_year))
            .children(slips)
    }

    // The months of a year, the newest first: a payslip opens its form, and a month without one adds it.
    fn slips_el(&self, d: &PersonalData, year: i32, today: &str, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let months = (1..=MONTHS).map(|m| format!("{year}-{m:02}"));
        let over: Vec<String> = months
            .filter(|m| today.get(..7).is_none_or(|t| m.as_str() <= t))
            .collect();
        let list = over.iter().rev().map(|month| {
            let slip = d.payslips.iter().find(|p| p.month == *month);
            let about = slip.map_or("No payslip".to_string(), |p| {
                let parts = [("before tax", p.gross), ("tax", p.tax)];
                let known = parts
                    .into_iter()
                    .filter_map(|(name, n)| Some(format!("{} {name}", whole(n?))));
                known.collect::<Vec<_>>().join(", ")
            });
            let row = line(SharedString::from(format!("fn-slip-{month}"))).child(named(
                month_text(month, "%B"),
                Some(about),
                &c,
            ));
            let row = match slip {
                Some(p) => row.child(value(p.net.map_or("-".into(), whole), &c)).child(chevron(&c)),
                None => row.child(muted("Add", &c)).child(chevron(&c)),
            };
            let edit = Edit::Slip(slip.cloned(), month.clone());
            link(row, &c, cx)
                .on_click(cx.listener(move |f, _, window, cx| f.start_edit(edit.clone(), window, cx)))
                .into_any_element()
        });
        let list: Vec<_> = list.collect();
        part(section(format!("Payslips in {year}"), None, &c), rows(list, &c))
    }

    pub(super) fn budget_el(&self, d: &PersonalData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let mut b = budget_summary(d);
        b.lines.sort_by(|a, b| b.amount.total_cmp(&a.amount));
        let income = b.income.filter(|i| *i > 0.0);
        let spent = !b.lines.is_empty();
        // Without a line or a loan nobody knows what goes out, so nothing is said to be left either.
        let head = match b.surplus.filter(|_| spent) {
            Some(left) => {
                let saved = b.savings_rate_pct.filter(|_| left >= 0.0);
                let saved = saved.map_or(String::new(), |n| format!(", {}% of the income", nb(n, 0, 1)));
                title(
                    nok(Some(left)),
                    [word(format!("Left over in a usual month{saved}"))],
                    &c,
                )
            }
            None => title("Budget", [], &c),
        };
        let average = d.budget.income.is_none() && b.income.is_some();
        let about = average.then(|| "The average of the last three payslips, holiday pay left out".to_owned());
        let earned = b
            .income
            .map(|n| fact("fn-budget-income", "Income", about, whole(n), &c).into_any_element());
        let list: Vec<AnyElement> = b
            .lines
            .iter()
            .map(|l| {
                let of = income.map(|i| format!("{} of the income", share(Some(l.amount / i))));
                fact(format!("fn-budget-{}", l.id), &l.name, of, whole(l.amount), &c).into_any_element()
            })
            .collect();
        let out = spent.then(|| {
            let sum = muted(whole(b.outgoings), &c).pr(tokens::SPACE_4).into_any_element();
            part(section("Outgoings", Some(sum), &c), rows(list, &c))
        });
        page()
            .child(self.top_el(head, Edit::Budget, cx))
            .children(earned.map(|row| rows([row], &c)))
            .children(out)
    }

    pub(super) fn pension_el(&self, d: &PersonalData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let p = &d.pension;
        let head = match p.balance {
            Some(n) => title(
                nok(Some(n)),
                from_day(p.as_of.as_deref()).map(|d| word(capital(&d))),
                &c,
            ),
            None => title("Pension", [], &c),
        };
        let from = period_from("1Y", &today()).unwrap_or_default();
        let mut days = d.snapshots.iter().filter(|s| s.day >= from && s.pension > 0.0);
        let first = days.next().map(|s| s.pension);
        let grown = first.zip(p.balance).map(|(then, now)| signed(now - then));
        let rate = p.rate_pct.map(|n| format!("{}%", nb(n, 0, 1)));
        let list: Vec<AnyElement> = [
            rate.map(|n| {
                fact(
                    "fn-pension-rate",
                    "Your employer pays in",
                    Some("Of your salary".into()),
                    n,
                    &c,
                )
            }),
            grown.map(|n| fact("fn-pension-year", "In the past year", None, n, &c)),
        ]
        .into_iter()
        .flatten()
        .map(IntoElement::into_any_element)
        .collect();
        page().child(self.top_el(head, Edit::Pension, cx)).child(rows(list, &c))
    }
}
