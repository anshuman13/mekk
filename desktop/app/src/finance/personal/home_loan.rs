// Home, behind Overview: what of it is yours, the loan down to 0 with What if, and the value, the loan and what it costs.
// What if is kept only while the page is open.
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::edit::{Edit, amount};
use super::from_day;
use super::rules::{Loan, loan, loan_days, months_on, mortgage_split};
use crate::finance::Finance;
use crate::finance::data::{Mortgage, PersonalData};
use crate::finance::view::{chart_card, chart_name, fact, nb, nok, note, rows, said, title, today, value, whole, word};
use crate::format::{capital, plural};
use crate::pane;
use crate::theme::chart::{self, Series};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, kit, tokens};

// An extra payment, read as the forms read an amount, also with NOK after it; 0 for what is no amount to pay.
fn kroner(text: &str) -> f64 {
    let text = text.trim().trim_end_matches("NOK");
    amount(text).unwrap_or(0.0).max(0.0)
}

// "7 years 9 months".
fn span(months: usize) -> String {
    let parts = [(months / 12, "year"), (months % 12, "month")];
    let words = parts
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, word)| plural(n, word));
    words.collect::<Vec<_>>().join(" ")
}

fn paid_off(l: &Loan, today: &str) -> String {
    months_on(today, l.months()).map_or("-".into(), |d| d.strftime("%b %Y").to_string())
}

// What What if changes, beside the loan as it is.
fn result(now: &Loan, then: &Loan, today: &str, c: &Colors) -> Vec<AnyElement> {
    let more = then.payment - now.payment;
    let sign = if more > 0.0 { "+" } else { "" };
    let sooner = now.months().abs_diff(then.months());
    let way = if then.months() < now.months() {
        "sooner"
    } else {
        "later"
    };
    let saved = now.interest - then.interest;
    let label = if saved < 0.0 {
        "More interest"
    } else {
        "Interest you do not pay"
    };
    let by = (sooner > 0).then(|| format!("{} {way}", span(sooner)));
    let row = |name: &str, about: &str, text: String| {
        pane::field(name.to_owned(), about.to_owned(), value(text, c).text_right(), None, c)
    };
    vec![
        row("Each month", &format!("{sign}{}", whole(more)), whole(then.payment)),
        row("Paid off", &by.unwrap_or_default(), paid_off(then, today)),
        row(label, "Nothing of this is stored", whole(saved.abs())),
    ]
}

impl Finance {
    pub(super) fn home_el(&self, d: &PersonalData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let m = &d.mortgage;
        let split = mortgage_split(m);
        let head = match split.equity {
            Some(n) => title(nok(Some(n)), [word("Value minus the loan")], &c),
            None => title("Home", [], &c),
        };
        let now = m.balance.filter(|b| *b > 0.0).and_then(|_| loan(m, 0.0, 0.0));
        let today = today();
        let of = split.ltv_pct.map(|n| format!("{}% of the value", nb(n, 0, 1)));
        let loan_about = [of, from_day(m.as_of.as_deref())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");
        let loan_about = capital(&loan_about);
        let interest = split.interest.map(|n| format!("{} of it is interest", whole(n)));
        let facts: Vec<AnyElement> = [
            m.property_value.map(|n| {
                fact(
                    "fn-home-value",
                    "Value",
                    from_day(m.value_as_of.as_deref()).map(|d| capital(&d)),
                    whole(n),
                    &c,
                )
            }),
            m.balance
                .map(|n| fact("fn-home-loan", "Loan", Some(loan_about), whole(n), &c)),
            split
                .payment
                .map(|n| fact("fn-home-month", "Each month", interest, whole(n), &c)),
            now.as_ref().map(|l| {
                let about = format!("{} of interest still to pay", whole(l.interest));
                fact("fn-home-paid", "Paid off", Some(about), paid_off(l, &today), &c)
            }),
        ]
        .into_iter()
        .flatten()
        .map(IntoElement::into_any_element)
        .collect();
        let rough = now
            .is_some()
            .then(|| note("Annuity loan, fixed rate, before tax relief", &c));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_24)
            .child(self.top_el(head, Edit::Home, cx))
            .children(self.loan_el(m, now, cx))
            .child(div().child(rows(facts, &c)).children(rough))
    }

    fn loan_el(&self, m: &Mortgage, now: Option<Loan>, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        m.balance.filter(|b| *b > 0.0)?;
        let Some(now) = now else {
            let add = pane::button("fn-loan-add", "Add", cx, |f, window, cx| {
                f.start_edit(Edit::Home, window, cx)
            });
            return Some(said("The rate or the years left are missing", Some(add), &c));
        };
        let today = today();
        let then = self.what_if.then(|| {
            let rate = amount(self.rate_text.read(cx).value().trim().trim_end_matches('%'));
            let points = rate.zip(m.rate_pct).map_or(0.0, |(rate, now)| rate - now);
            loan(m, kroner(&self.extra_text.read(cx).value()), points)
        });
        let then = then.flatten().filter(|then| *then != now);
        // The loan as it is keeps its colour beside the changed one.
        let line = |name: &str, l: &Loan, color| {
            let name = format!("{name}, paid off {}", paid_off(l, &today));
            Series::new(name, color, loan_days(l, &today))
        };
        let mut lines = vec![line("Now", &now, c.chart1)];
        lines.extend(then.as_ref().map(|then| line("What if", then, c.chart2)));
        let plot = chart::chart("fn-loan", &self.chart, lines, |n| nb(n, 0, 0)).within(0.0, now.left[0] * 1.04);
        let on_now = self.what_if;
        let rate = m.rate_pct;
        let turn = on(cx, move |f, window, cx| {
            f.what_if = !on_now;
            if f.what_if {
                let rate = rate.map_or(String::new(), |r| nb(r, 0, 2));
                f.rate_text.update(cx, |i, cx| i.set_value(rate, window, cx));
                f.extra_text.update(cx, |i, cx| {
                    i.set_value("", window, cx);
                    i.focus(window, cx);
                });
            }
            cx.notify();
        });
        let button = Button::new("fn-what-if", "What if").round();
        let button = if on_now { button.icon("close") } else { button };
        let button = button
            .on_click(move |_, window, cx| turn(window, cx))
            .into_any_element();
        let card = chart_card(Some(chart_name("The loan", &c)), [button], plot, &c);
        let choices = on_now.then(|| {
            let mut fields = vec![
                pane::field("Pay more each month", "", Input::new(&self.extra_text), None, &c),
                pane::field("Interest rate", "", Input::new(&self.rate_text), None, &c),
            ];
            fields.extend(then.iter().flat_map(|then| result(&now, then, &today, &c)));
            kit::list(fields, kit::ROW_PAD, &c)
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_12)
                .child(card)
                .children(choices),
        )
    }
}

#[cfg(test)]
mod tests {
    // Over the test macro that gpui_kit exports.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn an_own_amount_is_read_as_it_is_written_here() {
        let read = [
            "2500",
            "2 500",
            "2\u{a0}500 NOK",
            "2.500",
            "2.500,50",
            "2.5",
            "",
            "some",
            "-500",
        ]
        .map(kroner);
        assert_eq!(read, [2500.0, 2500.0, 2500.0, 2500.0, 2500.5, 2.5, 0.0, 0.0, 0.0]);
        assert_eq!(span(93), "7 years 9 months");
        assert_eq!(span(12), "1 year");
    }
}
