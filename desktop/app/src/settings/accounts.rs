// Settings > Models: who the Claude accounts and ChatGPT are signed in as on the connected Mac, with the sign-in of `hub::setup`.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::Settings;
use super::data::ClaudeAccount;
use crate::chat::account::until_time;
use crate::theme::Colors;
use crate::theme::kit::Tip as _;
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;

// The email and organisation, or the state when they are not known, and the button's label.
pub fn looks(a: &ClaudeAccount) -> (String, &'static str) {
    let who: Vec<&str> = [&a.email, &a.org].into_iter().flatten().map(String::as_str).collect();
    let who = who.join(" · ");
    match a.state.as_str() {
        "in" if who.is_empty() => ("Signed in".into(), "Switch account"),
        "in" => (who, "Switch account"),
        "lost" if !who.is_empty() => (format!("Signed out · {who}"), "Sign in"),
        "lost" => ("Signed out".into(), "Sign in"),
        _ if a.install => ("Not installed on this Mac".into(), "Install"),
        _ => ("Not signed in".into(), "Sign in"),
    }
}

// What is left of the window that ends first, only for an account that can be used.
pub fn room(a: &ClaudeAccount, now: i64) -> Option<String> {
    if a.state != "in" {
        return None;
    }
    if let Some(at) = a.full_until {
        return Some(format!("Full until {}", until_time(at, now)));
    }
    let left = a.left.as_ref()?;
    let least = [left.hours, left.week].into_iter().flatten().min()?;
    Some(format!("{least}% left"))
}

// Both numbers, which show when you point at it.
pub fn numbers(a: &ClaudeAccount) -> Option<String> {
    let left = a.left.as_ref()?;
    let part = |name: &str, n: Option<u32>| n.map(|n| format!("{name}: {n}% left"));
    let parts: Vec<String> = [part("Next 5 hours", left.hours), part("This week", left.week)]
        .into_iter()
        .flatten()
        .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

// What a signed out account holds up. The titles are short enough to read, so only the first ones have theirs.
pub fn waits(a: &ClaudeAccount) -> Option<String> {
    const NAMED: usize = 3;
    let titles: Vec<&str> = a.waiting.iter().map(|c| c.title.as_str()).collect();
    let more = titles.len().saturating_sub(NAMED);
    let mut named = titles.iter().take(NAMED).copied().collect::<Vec<_>>().join(", ");
    if more > 0 {
        named = format!("{named} and {more} more");
    }
    (!titles.is_empty()).then(|| format!("Waits for it: {named}"))
}

impl Settings {
    pub(super) fn load_accounts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fetch(
            |api| Ok(api.claude_accounts()),
            |s, got, _, _| match got {
                Ok(v) => {
                    s.accounts = Some(v);
                    s.accounts_unread = None;
                }
                Err(e) => s.accounts_unread = Some(e),
            },
            window,
            cx,
        );
    }

    fn account(&self, a: &ClaudeAccount, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let name = |part: &str| ElementId::Name(format!("st-{part}-{}", a.id).into());
        let steps = self.setup.update(cx, |s, cx| {
            s.steps(&a.id, c, cx).or_else(|| s.leaving(&a.id, &a.slot, c, cx))
        });
        let (who, label) = looks(a);
        let buttons = steps.is_none().then(|| {
            let id = a.id.clone();
            let sign_in = if a.state == "lost" {
                kit::primary(name("signin"), label, "", c)
            } else {
                kit::button(name("signin"), label, c)
            }
            .on_click(cx.listener(move |s, _, window, cx| {
                s.setup.update(cx, |s, cx| s.sign_in(&id, window, cx));
            }));
            let id = a.id.clone();
            let sign_out = (a.state == "in").then(|| {
                kit::button(name("signout"), "Sign out", c)
                    .on_click(cx.listener(move |s, _, _, cx| s.setup.update(cx, |s, cx| s.ask_out(&id, cx))))
            });
            div().flex().gap(tokens::SPACE_8).child(sign_in).children(sign_out)
        });
        let same = a.same.clone().map(|text| {
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_4)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.warn)
                .child(kit::icon("warning", tokens::ICON, c.warn))
                .child(text)
        });
        let held = waits(a).map(|text| div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted).child(text));
        let left = room(a, now_ms()).map(|text| {
            let word = kit::meta(text, if a.full_until.is_some() { c.warn } else { c.fg_muted }).id(name("room"));
            match numbers(a) {
                Some(n) => word.tip(n),
                None => word,
            }
        });
        div()
            .id(name("account"))
            .flex()
            .flex_col()
            .child(
                kit::still_row(name("line"))
                    .child(kit::lines(a.slot.clone(), Some(who), c).children(same).children(held))
                    .children(left)
                    .children(buttons),
            )
            .children(steps.map(|s| div().px(kit::ROW_PAD).pb(tokens::SPACE_12).child(s)))
            .into_any_element()
    }

    pub(super) fn accounts_card(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let unread = self.accounts_unread.as_ref().map(|e| {
            let retry = kit::button("st-accounts-retry", "Retry", &c)
                .on_click(cx.listener(|s, _, window, cx| s.load_accounts(window, cx)));
            crate::theme::failed(cx, format!("Could not read the accounts: {e}"), Some(retry), &c)
        });
        let Some(v) = &self.accounts else {
            return unread.unwrap_or_else(|| {
                let rows = kit::loading("st-accounts-loading", 2);
                kit::group(kit::section("Accounts", &c), rows)
            });
        };
        let title = format!("Accounts on {}", v.mac);
        // The signed out ones first, the rest as they are.
        let (out, rest): (Vec<_>, Vec<_>) = v.accounts.iter().chain(&v.codex).partition(|a| a.state == "lost");
        let rows = out.into_iter().chain(rest).map(|a| self.account(a, &c, cx)).collect();
        let group = kit::group(kit::section(title, &c), kit::list(rows, kit::ROW_PAD, &c));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .children(unread)
            .child(group)
    }
}
