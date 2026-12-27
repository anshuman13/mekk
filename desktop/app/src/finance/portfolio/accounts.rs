// Accounts, behind Portfolio: where the numbers come from. A press opens one account with its holdings and its latest
// transactions.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::transactions::newest;
use crate::finance::Finance;
use crate::finance::data::{Account, FinanceData, Txn};
use crate::finance::rules::{account_source, accounts_failure, shown_txns, staleness, summary, sync_error_hint};
use crate::finance::view::{
    chevron, fact, line, link, named, nok, note, part, rows, section, title, top, value, when, whole, word,
};
use crate::format::plural;
use crate::pane;
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{day_long, now_ms, parse};

const LATEST: usize = 5;

fn day_words(day: &str) -> String {
    parse(&format!("{day}T12:00:00")).map_or_else(|| day.to_owned(), |t| day_long(t, now_ms()))
}

// What was paid in less what was taken out, in all years. None when a sum has no value in NOK.
fn paid_in(txns: &[Txn], account: &str) -> Option<f64> {
    let own = txns.iter().filter(|t| t.account_id == account);
    let moved: Vec<Option<f64>> = own
        .filter(|t| matches!(t.kind.as_str(), "deposit" | "withdrawal"))
        .map(|t| t.amount_nok)
        .collect();
    if moved.is_empty() {
        None
    } else {
        moved.into_iter().sum()
    }
}

fn about(a: &Account, c: &Colors) -> (String, Hsla) {
    if let Some(e) = &a.last_error {
        return (format!("Not read since {}: {}", when(a.updated_at), e.message), c.warn);
    }
    if staleness(a.updated_at, now_ms()).stale {
        return (format!("{}, over 3 days ago", account_source(a, now_ms())), c.warn);
    }
    (account_source(a, now_ms()), c.fg_muted)
}

impl Finance {
    pub(in crate::finance) fn account_name(&self) -> String {
        let accounts = self.data.data.as_ref().map(|d| &d.accounts);
        let own = accounts.and_then(|all| all.iter().find(|a| a.id == self.one_account));
        own.map_or_else(|| self.one_account.clone(), |a| a.name.clone())
    }

    fn sync_button(&self, cx: &mut Context<Self>) -> tilework_gpui::Button {
        let busy = self.syncing();
        pane::button("fn-accounts-sync", "Sync now", cx, |f, _, cx| f.sync(cx)).loading(busy)
    }

    pub(super) fn accounts_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let s = summary(d);
        let head = title("Accounts", [word("Where the numbers come from")], &c);
        let add = pane::button("fn-accounts-add", "Add a statement", cx, |f, _, cx| {
            f.open_statement(cx)
        })
        .primary();
        let buttons = [self.sync_button(cx).into_any_element(), add.into_any_element()];
        let hint = accounts_failure(&d.accounts, now_ms()).map(|f| sync_error_hint(&f.error));
        let hint = hint
            .filter(|h| !h.is_empty())
            .map(|h| note(format!("{h}, then sync"), &c));
        let list: Vec<AnyElement> = d
            .accounts
            .iter()
            .map(|a| {
                let (text, color) = about(a, &c);
                let id = a.id.clone();
                let worth = match s.by_account.iter().find(|x| x.key == a.id) {
                    Some(s) => whole(s.value_nok),
                    None if d.holdings.iter().any(|h| h.account_id == a.id) => "No value in NOK".into(),
                    None => "No holdings".into(),
                };
                let words = div()
                    .flex_1()
                    .min_w_0()
                    .text_size(tokens::TEXT_META)
                    .text_color(color)
                    .child(kit::cut(text));
                let row = line(SharedString::from(format!("fn-account-{id}")))
                    .child(named(a.name.clone(), None, &c).flex_none())
                    .child(words)
                    .child(value(worth, &c))
                    .child(chevron(&c));
                link(row, &c, cx)
                    .on_click(cx.listener(move |f, _, _, cx| f.open_account(id.clone(), cx)))
                    .into_any_element()
            })
            .collect();
        let none = list.is_empty().then(|| {
            line("fn-no-accounts").child(named(
                "No accounts yet",
                Some("They come with the first statement or sync".into()),
                &c,
            ))
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(top(head, buttons))
            .children(hint)
            .children(none)
            .child(rows(list, &c))
    }

    pub(super) fn account_el(&self, d: &FinanceData, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let Some(a) = d.accounts.iter().find(|a| a.id == self.one_account) else {
            return note("This account is gone", &c);
        };
        let worth = summary(d)
            .by_account
            .into_iter()
            .find(|s| s.key == a.id)
            .map(|s| s.value_nok);
        let mine: Vec<&Txn> = d.txns.iter().filter(|t| t.account_id == a.id).collect();
        let from = mine.iter().map(|t| t.date.as_str()).min();
        let failed = a.last_error.as_ref().map(|e| {
            let hint = sync_error_hint(&e.message);
            let why = if hint.is_empty() {
                e.message.clone()
            } else {
                format!("{}. {hint}", e.message)
            };
            line("fn-account-failed")
                .child(named(format!("Not read since {}", when(a.updated_at)), Some(why), &c))
                .child(self.sync_button(cx).quiet())
                .into_any_element()
        });
        let own_id = (a.name != a.id).then(|| fact("fn-account-id", "Account number", None, a.id.clone(), &c));
        let facts: Vec<AnyElement> = failed
            .into_iter()
            .chain(
                [
                    Some(fact(
                        "fn-account-last",
                        "Last sync",
                        None,
                        account_source(a, now_ms()),
                        &c,
                    )),
                    from.map(|day| {
                        let count = Some(plural(mine.len(), "transaction"));
                        fact("fn-account-from", "Transactions from", count, day_words(day), &c)
                    }),
                    paid_in(&d.txns, &a.id).map(|n| fact("fn-account-paid", "Paid in, all years", None, whole(n), &c)),
                    own_id,
                ]
                .into_iter()
                .flatten()
                .map(IntoElement::into_any_element),
            )
            .collect();
        let latest = newest(
            shown_txns(
                &d.txns,
                &crate::finance::rules::TxnFilter {
                    account: a.id.clone(),
                    ..Default::default()
                },
            ),
            LATEST,
        );
        let mut list: Vec<AnyElement> = latest.iter().map(|t| self.txn_row(t, &c, cx)).collect();
        if !list.is_empty() {
            let id = a.id.clone();
            let all = line("fn-account-all")
                .child(named("All transactions", None, &c))
                .child(chevron(&c));
            let all = link(all, &c, cx).on_click(cx.listener(move |f, _, _, cx| {
                f.set_txn(|t| t.account.clone_from(&id), cx);
                f.open_page(Some("transactions"), cx);
            }));
            list.push(all.into_any_element());
        }
        let latest = (!list.is_empty()).then(|| part(section("Latest transactions", None, &c), rows(list, &c)));
        let holdings = part(section("Holdings", None, &c), self.holdings_table(d, &a.id, true, cx));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_32)
            .child(title(nok(worth), [word(a.name.clone())], &c))
            .child(rows(facts, &c))
            .child(holdings)
            .children(latest)
    }
}

#[cfg(test)]
mod tests {
    // Over the test macro that gpui_kit exports.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn what_was_paid_in_is_not_guessed() {
        let txn = |kind: &str, account: &str, amount_nok| Txn {
            kind: kind.into(),
            account_id: account.into(),
            amount_nok,
            ..Default::default()
        };
        let mut all = vec![
            txn("deposit", "a", Some(500.0)),
            txn("withdrawal", "a", Some(-200.0)),
            txn("deposit", "b", Some(9.0)),
            txn("buy", "a", Some(-100.0)),
        ];
        assert_eq!(paid_in(&all, "a"), Some(300.0));
        assert_eq!(paid_in(&all, "c"), None);
        all.push(txn("deposit", "a", None));
        assert_eq!(paid_in(&all, "a"), None);
    }
}
