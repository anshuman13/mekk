// Overview, the first tab: net worth with its line, one bar of the four parts it is made of with a row for each, what is
// left of a month, this year's income, and what is good to know. Every row opens its page.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::edit::Edit;
use super::rules::{
    Known, Look, To, Worth, budget_summary, income_totals, net_change, paid_in, paid_text, start_day, worth_a_look,
    worth_days, year_net,
};
use crate::finance::Finance;
use crate::finance::data::{Bar, PersonalData, PersonalPage, WorthDay};
use crate::finance::market::{cut, period_from};
use crate::finance::view::{
    chart_card, chevron, colored, line, link, muted, named, nb, nok, part, pct1, period_words, rows, section, share,
    signed, title, today, value, whole, word,
};
use crate::pane;
use crate::theme::Colors;
use crate::theme::chart::{self, Series};
use crate::theme::kit::Tip as _;
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;

pub(crate) const PAGES: [(&str, &str); 5] = [
    ("home", "Home"),
    ("cash", "Cash"),
    ("income", "Income"),
    ("budget", "Budget"),
    ("pension", "Pension"),
];
const PERIODS: [(&str, &str); 4] = [("1M", "1M"), ("3M", "3M"), ("1Y", "1Y"), ("All", "All")];

struct Part {
    name: &'static str,
    // Its page, or Portfolio.
    to: To,
    now: fn(&Worth) -> Option<f64>,
    of: fn(&WorthDay) -> f64,
}

const PARTS: [Part; 4] = [
    Part {
        name: "Home",
        to: To::Page("overview", "home"),
        now: |w| w.home,
        of: |d| d.equity,
    },
    Part {
        name: "Cash",
        to: To::Page("overview", "cash"),
        now: |w| w.cash,
        of: |d| d.cash,
    },
    Part {
        name: "Investments",
        to: To::Portfolio,
        now: |w| w.investments,
        of: |d| d.investments,
    },
    Part {
        name: "Pension",
        to: To::Page("overview", "pension"),
        now: |w| w.pension,
        of: |d| d.pension,
    },
];

// A row's end where there is no data yet: a click opens its page with the form.
fn add(c: &Colors) -> Div {
    muted("Add", c)
}

impl Finance {
    pub(crate) fn mine_el(&self, cx: &mut Context<Self>) -> Div {
        let Some(page) = &self.personal.data else {
            return match &self.personal.error {
                Some(e) => self.failed(format!("Could not load my finances: {e}"), cx),
                None => kit::loading_lines("fn-overview-loading", 6),
            };
        };
        let d = &page.data;
        if let Some(form) = self.open_form() {
            return self.form_el(form, cx);
        }
        if let Some(edit) = self.page.and_then(Edit::of).filter(|e| !e.known(d)) {
            return self.nothing_el(edit, cx);
        }
        match self.page {
            Some("home") => self.home_el(d, cx),
            Some("cash") => self.cash_el(d, cx),
            Some("income") => self.income_el(d, cx),
            Some("budget") => self.budget_el(d, cx),
            Some("pension") => self.pension_el(d, cx),
            _ => self.worth_el(page, cx),
        }
    }

    // Opens what a line of Overview is about.
    fn go(&mut self, to: &To, window: &mut Window, cx: &mut Context<Self>) {
        match to {
            To::Page(view, page) => {
                if self.view != *view {
                    self.set_view(view, cx);
                }
                self.open_page((!page.is_empty()).then_some(*page), cx);
            }
            To::Portfolio => self.lend_period(self.worth_range, cx),
            To::Stock(symbol) => self.open(symbol.clone(), window, cx),
        }
    }

    fn to(&self, row: Stateful<Div>, to: To, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        link(row, &c, cx)
            .on_click(cx.listener(move |f, _, window, cx| f.go(&to, window, cx)))
            .into_any_element()
    }

    // A row without data, whose page opens with its form.
    fn to_add(&self, row: Stateful<Div>, to: To, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        link(row, &c, cx)
            .on_click(cx.listener(move |f, _, window, cx| {
                f.go(&to, window, cx);
                if let Some(edit) = f.page.and_then(Edit::of) {
                    f.start_edit(edit, window, cx);
                }
            }))
            .into_any_element()
    }

    fn worth_el(&self, page: &PersonalPage, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let d = &page.data;
        let now = Worth::of(d, page.investments);
        if PARTS.iter().all(|p| (p.now)(&now).is_none()) {
            let cash = pane::button("fn-first-cash", "Add a cash account", cx, |f, window, cx| {
                f.open_page(Some("cash"), cx);
                f.start_edit(Edit::Cash(None), window, cx);
            });
            let statement = pane::button("fn-first-statement", "Add a statement", cx, |f, _, cx| {
                f.open_statement(cx)
            });
            let text = "Net worth is the sum of your home, cash, investments and pension. Start with one of them.";
            return pane::empty("graph-line", "Nothing here yet", text, [statement, cash.primary()], &c);
        }
        let month = part(
            section("Every month", None, &c),
            rows([self.month_row(d, &c, cx), self.income_row(d, &c, cx)], &c),
        );
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_32)
            .child(self.parts_el(d, now, cx))
            .child(month)
            .children(self.looks_el(d, cx))
    }

    // The number, its line, the bar and its four rows. All of them follow the day the line is pointed at.
    fn parts_el(&self, d: &PersonalData, now: Worth, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let today = today();
        let days = worth_days(&d.snapshots, now, &today);
        let from = period_from(self.worth_range, &today);
        let bars = |of: fn(&WorthDay) -> f64| -> Vec<Bar> {
            let bar = |d: &WorthDay| Bar {
                day: d.day.clone(),
                close: of(d),
            };
            cut(&days.iter().map(bar).collect::<Vec<_>>(), from.as_deref())
        };
        let line_of = |bars: &[Bar]| Series::new("", c.chart1, bars.iter().map(|b| (b.day.clone(), b.close)));
        let total = bars(WorthDay::total);
        let values = line_of(&total);
        let day = self.chart.read(cx).day();
        let reading = values.read(day);
        let first = total.first().map(|b| b.day.as_str());
        let many = total.len() > 1;
        let words = match reading.and_then(|r| r.day) {
            Some(day) => format!("on {}", chart::day_text(day)),
            None if many => period_words(self.worth_range, first),
            None => String::new(),
        };
        let head = reading.map(|r| {
            let change = many.then(|| colored(signed(r.change), c.fg));
            let lead = word(if many { "Net worth," } else { "Net worth" });
            let words = [Some(lead), change, Some(word(words))];
            title(nok(Some(r.value)), words.into_iter().flatten(), &c)
        });
        let picker = self.seg(
            "fn-worth-range",
            &PERIODS,
            self.worth_range,
            |f, v, cx| {
                f.worth_range = v;
                cx.notify();
            },
            cx,
        );
        // A part's value and change, None for one without data today.
        let read: Vec<Option<(f64, f64)>> = PARTS
            .iter()
            .map(|p| {
                (p.now)(&now)?;
                line_of(&bars(p.of)).read(day).map(|r| (r.value, r.change))
            })
            .collect();
        let sum: f64 = read.iter().flatten().map(|(n, _)| n.max(0.0)).sum();
        // A portfolio that did not load again may miss a deposit its value has.
        let portfolio = self.data.data.as_ref().filter(|_| self.data.error.is_none());
        let start = start_day(&days, from.as_deref());
        let paid = portfolio.zip(start).and_then(|(d, start)| paid_in(d, start, &today));
        let colors = [c.chart1, c.chart2, c.chart3, c.chart4];
        let pieces = PARTS.iter().zip(&read).zip(colors);
        let pieces = pieces.filter_map(|((p, r), color)| Some(chart::Part::new(p.name, (*r)?.0, color)));
        let bar = chart::split_bar(&pieces.collect::<Vec<_>>());
        let list: Vec<AnyElement> = PARTS
            .into_iter()
            .zip(read)
            .zip(colors)
            .map(|((part, read), color)| {
                let about = match (&part.to, read) {
                    (To::Page(_, "home"), Some(_)) => Some("Value minus the loan".to_owned()),
                    // Pointed at, it would say what the whole period had.
                    (To::Portfolio, Some((_, change))) if day.is_none() => paid.map(|paid| paid_text(paid, change)),
                    _ => None,
                };
                let row = line(SharedString::from(format!("fn-part-{}", part.name)))
                    .child(chart::swatch(color))
                    .child(named(part.name, about, &c));
                let Some((worth, change)) = read else {
                    return self.to_add(row.child(add(&c)).child(chevron(&c)), part.to, cx);
                };
                let of = (worth > 0.0).then(|| share(Some(worth / sum)));
                let row = row
                    .children(many.then(|| muted(signed(change), &c).w(px(88.)).text_right()))
                    .child(value(whole(worth), &c).w(px(96.)).text_right())
                    .child(chevron(&c))
                    .when_some(of, |d, of| d.tip(format!("{of} of what you have")));
                self.to(row, part.to, cx)
            })
            .collect();
        // One day is no line yet.
        let card = many.then(|| {
            let plot = chart::chart("fn-worth", &self.chart, vec![values], |n| nb(n, 0, 2));
            chart_card(None, [picker], plot, &c)
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .children(head)
            .children(card)
            .child(bar)
            .child(rows(list, &c))
    }

    fn looks_el(&self, d: &PersonalData, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let portfolio = self.data.data.as_ref().map(|d| self.named(d));
        let known = Known {
            mine: d,
            portfolio: portfolio.as_ref(),
            market: self.market.data.as_ref(),
        };
        let looks = worth_a_look(&known, now_ms());
        let list: Vec<AnyElement> = looks
            .into_iter()
            .enumerate()
            .map(|(i, Look { text, to })| {
                let row = line(("fn-look", i)).child(named(text, None, &c)).child(chevron(&c));
                self.to(row, to, cx)
            })
            .collect();
        (!list.is_empty()).then(|| part(section("Good to know", None, &c), rows(list, &c)))
    }

    fn month_row(&self, d: &PersonalData, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let b = budget_summary(d);
        let to = To::Page("overview", "budget");
        let row = line("fn-month");
        if !Edit::Budget.known(d) {
            return self.to_add(
                row.child(named("Budget", None, c)).child(add(c)).child(chevron(c)),
                to,
                cx,
            );
        }
        // Without a line or a loan nobody knows what goes out, so nothing is said to be left either.
        let left = b.surplus.filter(|_| !b.lines.is_empty());
        let row = match (left, b.income) {
            (Some(left), _) => row
                .child(named("Left over", Some("In a usual month".into()), c))
                .child(value(whole(left), c)),
            (None, income) => row
                .child(named("Budget", income.map(|_| "Income in a usual month".into()), c))
                .children(income.map(|n| value(whole(n), c))),
        };
        self.to(row.child(chevron(c)), to, cx)
    }

    // The newest year's net, and how it differs from the year before.
    fn income_row(&self, d: &PersonalData, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let newest = income_totals(d).into_iter().next();
        // A year without its net says nothing here; its page has the gross.
        let net = newest
            .as_ref()
            .and_then(|y| Some((y.year, year_net(y, &d.payslips, &today())?)));
        let meta = net.as_ref().map(|(year, _)| {
            let change = net_change(&d.payslips, *year).map(|n| format!(", {} from {}", pct1(n), year - 1));
            format!("{year}, after tax{}", change.unwrap_or_default())
        });
        let row = line("fn-income").child(named("Income", meta, c));
        let row = match net {
            Some((_, net)) => row.child(value(whole(net), c)),
            None if newest.is_some() => row,
            None => row.child(add(c)),
        };
        self.to(row.child(chevron(c)), To::Page("overview", "income"), cx)
    }
}
