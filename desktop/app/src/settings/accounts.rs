// Settings > Accounts: who the Claude accounts and ChatGPT are signed in as on the connected Mac and what each has left,
// a page for each, and the OpenRouter key. The sign-in is a page of `hub::setup`.
use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::data::ClaudeAccount;
use super::{Settings, parts};
use crate::chat::account::until_time;
use crate::format::plural;
use crate::hub::setup::{Leaving, sign_out_dialog};
use crate::page_picture;
use crate::theme::dialog::{self, Dialog};
use crate::theme::press::on;
use crate::theme::{Colors, kit, tokens};
use crate::time::now_ms;

const KEY_W: Pixels = px(220.);

// Shows what this account has used, by the name Usage has for it.
pub struct ShowUsage(pub String);
impl EventEmitter<ShowUsage> for Settings {}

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

// "2 sessions and 1 routine", what a signed out account holds up.
fn held(a: &ClaudeAccount) -> Option<String> {
    let routines = a.waiting.iter().filter(|w| w.routine).count();
    let sessions = a.waiting.len() - routines;
    let part = |n: usize, what: &str| (n > 0).then(|| plural(n, what));
    let parts: Vec<String> = [part(sessions, "session"), part(routines, "routine")]
        .into_iter()
        .flatten()
        .collect();
    (!parts.is_empty()).then(|| parts.join(" and "))
}

// The same with a verb that fits the number.
fn held_do(a: &ClaudeAccount, one: &str, more: &str) -> Option<String> {
    let verb = if a.waiting.len() == 1 { one } else { more };
    held(a).map(|h| format!("{h} {verb}"))
}

// Who it is signed in as, or why it is not.
pub fn who(a: &ClaudeAccount) -> String {
    match a.state.as_str() {
        "in" => {
            let who = a.email.clone().or_else(|| a.org.clone());
            who.unwrap_or_else(|| "Signed in".into())
        }
        "lost" => held_do(a, "waits", "wait").map_or("Signed out".into(), |h| format!("Signed out. {h}.")),
        _ if a.install => "Not installed on this Mac".into(),
        _ => "Not signed in".into(),
    }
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

    // What the account whose page is open holds up, kept as the list has none of it once it is signed in.
    fn sign_in(&mut self, a: &ClaudeAccount, window: &mut Window, cx: &mut Context<Self>) {
        self.held = held_do(a, "goes", "go");
        self.account = None;
        let id = a.id.clone();
        self.setup.update(cx, |s, cx| s.sign_in_page(&id, window, cx));
        cx.notify();
    }

    pub(super) fn show_account(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.account = id;
        cx.notify();
    }

    fn all_accounts(&self) -> impl Iterator<Item = &ClaudeAccount> {
        self.accounts.iter().flat_map(|v| v.accounts.iter().chain(&v.codex))
    }

    fn account_row(&self, a: &ClaudeAccount, first: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let id = SharedString::from(format!("st-account-{}", a.id));
        if a.state == "in" {
            let to = a.id.clone();
            let who = match &a.same {
                Some(same) => format!("{} · {same}", who(a)),
                None => who(a),
            };
            let row = parts::row(id, a.slot.clone(), who, c)
                .children(room(a, now_ms()).map(|text| parts::quiet_value(text, c)));
            return kit::stop(parts::opens(row, c), c, cx)
                .on_click(cx.listener(move |s, _, _, cx| s.show_account(Some(to.clone()), cx)))
                .into_any_element();
        }
        let (button, account) = (SharedString::from(format!("st-signin-{}", a.id)), a.clone());
        let press = on(cx, move |s: &mut Self, window, cx| s.sign_in(&account, window, cx));
        let button = Button::new(button, if a.install { "Install" } else { "Sign in" }).round();
        // Only the first one that needs you is the main button.
        let button = if first { button.primary() } else { button };
        parts::row(id, a.slot.clone(), who(a), c)
            .child(button.on_click(move |_, window, cx| press(window, cx)))
            .into_any_element()
    }

    pub(super) fn accounts_el(&mut self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let signs = self.setup.read(cx).signs().map(str::to_owned);
        if let Some(id) = signs {
            let slot = self.all_accounts().find(|a| a.id == id).map(|a| a.slot.clone());
            let name = slot.unwrap_or_else(|| "this account".into());
            let held = self.held.clone();
            let page = self.setup.update(cx, |s, cx| s.page(&name, held.as_deref(), c, cx));
            return page.unwrap_or_else(parts::column);
        }
        let open = self.account.as_ref();
        if let Some(a) = open
            .and_then(|id| self.all_accounts().find(|a| a.id == *id && a.state == "in"))
            .cloned()
        {
            return self.account_el(&a, c, cx);
        }
        let mac = self.mac_name(cx);
        let mut page = parts::column().child(parts::title(
            "Accounts",
            format!("The logins your sessions run on, on {mac}"),
            c,
        ));
        let unread = self.accounts_unread.as_ref().map(|e| {
            let retry = kit::button("st-accounts-retry", "Retry", c)
                .on_click(cx.listener(|s, _, window, cx| s.load_accounts(window, cx)));
            crate::theme::failed(cx, format!("Could not read the accounts: {e}"), Some(retry), c)
        });
        let waits = self.accounts.is_none() && unread.is_none();
        page = page.children(unread);
        if waits {
            page = page.child(kit::loading("st-accounts-loading", 2));
        }
        if let Some(v) = self.accounts.clone() {
            let needs = v.accounts.iter().chain(&v.codex).find(|a| a.state == "lost");
            let none = needs.is_none() && !v.accounts.iter().chain(&v.codex).any(|a| a.state == "in");
            let main = needs.or(v.accounts.first().filter(|_| none)).map(|a| a.id.clone());
            // The signed out ones first, the rest as they are.
            let (out, rest): (Vec<_>, Vec<_>) = v.accounts.iter().partition(|a| a.state == "lost");
            let groups = [("Claude", [out, rest].concat()), ("ChatGPT", v.codex.iter().collect())];
            for (name, accounts) in groups {
                if accounts.is_empty() {
                    continue;
                }
                let rows = accounts
                    .into_iter()
                    .map(|a| self.account_row(a, main.as_ref() == Some(&a.id), c, cx));
                let card = parts::card(rows.collect(), c);
                page = page.child(parts::head(name, c)).child(card);
            }
        }
        page.child(parts::head("OpenRouter", c))
            .child(parts::card(vec![self.key_row(&mac, c, cx)], c))
    }

    // One login: who it is, what it has left, and the ways to another one and out.
    fn account_el(&self, a: &ClaudeAccount, c: &Colors, cx: &mut Context<Self>) -> Div {
        let fact = |id: &'static str, name: &'static str, text: &Option<String>| {
            let value = |t: &String| {
                parts::row(id, name, "", c)
                    .child(parts::value(t.clone(), c))
                    .into_any_element()
            };
            text.as_ref().map(value)
        };
        let usage = parts::row("st-account-usage", "Usage", "", c)
            .children(room(a, now_ms()).map(|t| parts::quiet_value(t, c)));
        let of = a.id.rsplit(':').next().unwrap_or(&a.id).to_owned();
        let usage = kit::stop(parts::opens(usage, c), c, cx)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(ShowUsage(of.clone()))))
            .into_any_element();
        let rows = [
            fact("st-account-email", "Email", &a.email),
            fact("st-account-org", "Organisation", &a.org),
            Some(usage),
        ];
        let leaving = self.setup.read(cx).leaves(&a.id).cloned();
        let failed = match &leaving {
            Some(Leaving::Failed(why)) => Some(kit::error_line(format!("Not signed out: {why}"), c)),
            _ => None,
        };
        let runs = leaving == Some(Leaving::Runs);
        let account = a.clone();
        let switch = on(cx, move |s: &mut Self, window, cx| s.sign_in(&account, window, cx));
        let id = a.id.clone();
        let out = on(cx, move |s: &mut Self, _, cx| {
            s.setup.update(cx, |s, cx| s.ask_out(&id, cx))
        });
        let foot = div()
            .flex()
            .justify_end()
            .gap(tokens::SPACE_8)
            .child(
                Button::new("st-switch", "Switch account")
                    .round()
                    .disabled(runs)
                    .on_click(move |_, window, cx| switch(window, cx)),
            )
            .child(
                Button::new("st-signout", if runs { "Signing out" } else { "Sign out" })
                    .round()
                    .disabled(runs)
                    .on_click(move |_, window, cx| out(window, cx)),
            );
        parts::column()
            .child(
                parts::back("st-account-back", "Accounts", c)
                    .on_click(cx.listener(|s, _, _, cx| s.show_account(None, cx))),
            )
            .child(parts::title(a.slot.clone(), a.same.clone().unwrap_or_default(), c))
            .child(parts::card(rows.into_iter().flatten().collect(), c))
            .children(failed)
            .child(foot)
    }

    // The key itself is never shown again once it is saved.
    fn key_row(&self, mac: &str, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let Some(router) = &self.router else {
            return parts::row("st-key", "Key", "Loading", c).into_any_element();
        };
        if router.has_key && !self.key_edits {
            let edit = cx.listener(|s, _, window, cx| {
                s.key_edits = true;
                s.key.update(cx, |k, cx| k.focus(window, cx));
                cx.notify();
            });
            let remove = cx.listener(|s, _, _, cx| s.ask_key(true, cx));
            return parts::row("st-key", "Key", "You pay OpenRouter per use", c)
                .child(Button::new("st-key-edit", "Replace").quiet().round().on_click(edit))
                .child(Button::new("st-key-remove", "Remove").quiet().round().on_click(remove))
                .into_any_element();
        }
        let typed = !self.key.read(cx).value().trim().is_empty();
        let save = Button::new("st-key-save", "Save")
            .primary()
            .round()
            .disabled(!typed || self.busy)
            .on_click(cx.listener(|s, _, window, cx| s.save_key(false, window, cx)));
        let cancel = router.has_key.then(|| {
            let cancel = cx.listener(|s, _, window, cx| {
                s.key_edits = false;
                s.key.update(cx, |k, cx| k.set_value("", window, cx));
                cx.notify();
            });
            Button::new("st-key-cancel", "Cancel").quiet().round().on_click(cancel)
        });
        let field = div()
            .relative()
            .flex_none()
            .w(KEY_W)
            .child(Input::new(&self.key).small())
            .children(page_picture::cover(c));
        parts::row("st-key", "Key", format!("Kept on {mac}"), c)
            .child(field)
            .children(cancel)
            .child(save)
            .into_any_element()
    }

    // The questions of this group, over the whole window.
    pub(super) fn accounts_asks(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        if self.key_asks {
            let stops = match self.router.as_ref().map_or(0, |v| v.chats) {
                0 => String::new(),
                1 => "1 open session uses OpenRouter and stops. ".into(),
                n => format!("{n} open sessions use OpenRouter and stop. "),
            };
            let text = format!("{stops}You need the key to use OpenRouter again.");
            let yes = cx.listener(|s, _, window, cx| s.save_key(true, window, cx));
            let no = cx.listener(|s, _, _, cx| s.ask_key(false, cx));
            return Some(dialog::dialog("key-remove", "Remove the OpenRouter key?", text, "Remove", yes, no).deletes());
        }
        let a = self
            .all_accounts()
            .find(|a| self.setup.read(cx).leaves(&a.id) == Some(&Leaving::Asks))?;
        Some(sign_out_dialog(&self.setup, a.id.clone(), &a.slot))
    }
}
