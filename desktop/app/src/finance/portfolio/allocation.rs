// Allocation, behind Portfolio: how it is spread by holding, sector, currency or account, a bar for each part.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::holdings::title;
use crate::finance::Finance;
use crate::finance::data::FinanceData;
use crate::finance::market::sector_shares;
use crate::finance::rules::{Share, holding_rows, summary};
use crate::finance::view::{line, named, nok, rows, share, title as head, value, whole, word};
use crate::theme::{Theme, tokens};

const BAR_W: Pixels = px(240.);
const BAR_H: Pixels = px(4.);

pub(crate) fn by_holding(d: &FinanceData) -> Vec<Share> {
    let mut out: Vec<Share> = vec![];
    for r in holding_rows(d, "value") {
        let (Some(value_nok), Some(weight)) = (r.value_nok, r.weight) else {
            continue;
        };
        let key = if r.symbol.is_empty() { &r.name } else { &r.symbol };
        // The same stock in two accounts.
        if let Some(s) = out.iter_mut().find(|s| s.key == *key) {
            s.value_nok += value_nok;
            s.share += weight;
        } else {
            out.push(Share {
                key: key.clone(),
                label: title(&r).to_string(),
                value_nok,
                share: weight,
            });
        }
    }
    out.sort_by(|a, b| b.value_nok.total_cmp(&a.value_nok));
    out
}

fn percent(n: f64) -> String {
    if n < 0.005 { "<1%".into() } else { share(Some(n)) }
}

impl Finance {
    pub(super) fn allocation_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let s = summary(d);
        // Only when at least half of the value has a sector.
        let sectors = self
            .market
            .data
            .as_ref()
            .map(|m| sector_shares(d, m))
            .filter(|all| all.iter().filter(|s| s.key != "Unknown").map(|s| s.share).sum::<f64>() >= 0.5);
        let mut splits = vec![("holdings", "Holding", by_holding(d))];
        splits.extend(sectors.map(|s| ("sectors", "Sector", s)));
        splits.push(("currencies", "Currency", s.by_currency));
        if s.by_account.len() > 1 {
            splits.push(("accounts", "Account", s.by_account));
        }
        let options: Vec<(&'static str, &'static str)> = splits.iter().map(|s| (s.0, s.1)).collect();
        let at = splits.iter().position(|s| s.0 == self.split).unwrap_or(0);
        let picker = self.seg(
            "fn-split",
            &options,
            options[at].0,
            |f, v, cx| {
                f.split = v;
                cx.notify();
            },
            cx,
        );
        let shares = &splits[at].2;
        let top = shares.iter().map(|s| s.share).fold(f64::EPSILON, f64::max);
        let list = shares.iter().filter(|s| s.share > 0.0).map(|s| {
            let bar = div()
                .flex_none()
                .w(BAR_W)
                .h(BAR_H)
                .mr(tokens::SPACE_12)
                .rounded_full()
                .bg(c.chart_grid)
                .child(
                    div()
                        .h_full()
                        .w(relative((s.share / top) as f32))
                        .rounded_full()
                        .bg(c.chart1),
                );
            line(SharedString::from(format!("fn-share-{}", s.key)))
                .child(named(s.label.clone(), Some(percent(s.share)), &c))
                .child(bar)
                .child(value(whole(s.value_nok), &c).w(px(80.)).text_right())
                .into_any_element()
        });
        let of = word(format!("What the {} is made of", nok(Some(s.total_nok))));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(head("Allocation", [of], &c))
            .child(picker)
            .child(rows(list.collect::<Vec<_>>(), &c))
            .into_any_element()
    }
}
