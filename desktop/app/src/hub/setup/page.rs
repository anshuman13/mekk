// A sign-in as a page of Settings > Accounts: open the page, paste the code, done. ChatGPT shows its code to type and
// goes on by itself. Home has the same steps in its row (`view.rs`).
use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::rules::{Failure, Step};
use super::{Setup, Signing};
use crate::page_picture;
use crate::settings::parts;
use crate::theme::press::on;
use crate::theme::{Colors, dialog, tokens};

const FIELD_W: Pixels = px(180.);

fn plain(id: &'static str, label: impl Into<SharedString>) -> Button {
    Button::new(id, label).quiet().round()
}

fn main(id: &'static str, label: impl Into<SharedString>) -> Button {
    Button::new(id, label).primary().round()
}

fn foot(buttons: Vec<Button>) -> AnyElement {
    div()
        .flex()
        .justify_end()
        .gap(tokens::SPACE_8)
        .children(buttons)
        .into_any_element()
}

impl Setup {
    // The login whose sign-in is open.
    pub fn signs(&self) -> Option<&str> {
        self.signing.as_ref().map(|s| s.id.as_str())
    }

    // Starts one that stays on its page until Done is pressed.
    pub fn sign_in_page(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.sign_in(id, window, cx);
        self.stays = true;
    }

    pub fn close_done(&mut self, cx: &mut Context<Self>) {
        if self
            .signing
            .as_ref()
            .is_some_and(|s| matches!(s.step, Step::Done { .. }))
        {
            self.leave_page(cx);
        }
    }

    // Leaves the page. A sign-in that is not over ends.
    pub fn leave_page(&mut self, cx: &mut Context<Self>) {
        self.stays = false;
        if matches!(
            &self.signing,
            Some(Signing {
                step: Step::Done { .. },
                ..
            })
        ) {
            self.signing = None;
            cx.notify();
        } else {
            self.cancel(cx);
        }
    }

    // `name` is the account's, `held` what goes on once it is signed in.
    pub fn page(&self, name: &str, held: Option<&str>, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let signing = self.signing.as_ref()?;
        let about = match &signing.step {
            Step::Paste {
                expects: Some(email), ..
            } => format!("Use {email}, in the browser that has this account"),
            Step::Paste { .. } => format!("Use your {name} account, in the browser that has it"),
            Step::Type { .. } => "Mekk goes on by itself when you are done".into(),
            _ => String::new(),
        };
        let page = parts::column()
            .child(
                parts::back("signin-back", "Accounts", c)
                    .debug_selector(|| "signin-back".into())
                    .on_click(cx.listener(|s, _, _, cx| s.leave_page(cx))),
            )
            .child(parts::title(format!("Sign in to {name}"), about, c));
        let (rows, end) = self.page_rows(signing, held, c, cx);
        Some(page.child(parts::card(rows, c)).children(end))
    }

    fn page_rows(
        &self,
        signing: &Signing,
        held: Option<&str>,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, Option<AnyElement>) {
        let id = signing.id.clone();
        let again = |button: Button, install: bool| {
            let id = id.clone();
            button.on_click({
                let start = on(cx, move |s: &mut Self, window, cx| s.start(&id, install, window, cx));
                move |_, window, cx| start(window, cx)
            })
        };
        let link = |url: &str| {
            let url = url.to_owned();
            let label = if signing.copied { "Link copied" } else { "Copy link" };
            let copy = on(cx, move |s: &mut Self, _, cx| s.copy_link(url.clone(), cx));
            plain("signin-copy-link", label).on_click(move |_, window, cx| copy(window, cx))
        };
        let open = |url: &str| {
            let url = url.to_owned();
            main("signin-open", "Open page").on_click(move |_, _, cx| cx.open_url(&url))
        };
        let waits = |text: &str| vec![parts::row("signin-waits", text.to_owned(), "", c).into_any_element()];
        match &signing.step {
            Step::Starting => (waits("Getting the sign-in page"), None),
            Step::Checking => (waits("Checking the code"), None),
            Step::Installing => (waits("Installing. The sign-in page opens after that"), None),
            Step::Paste { url, .. } => {
                let typed = !self.code.read(cx).value().trim().is_empty();
                let send = on(cx, |s: &mut Self, _, cx| s.send_code(cx));
                let send = Button::new("signin-send", "Continue")
                    .round()
                    .on_click(move |_, window, cx| send(window, cx));
                let first = parts::row("signin-page", "Open the sign-in page", "", c)
                    .child(link(url))
                    .child(open(url));
                let code = parts::row("signin-code", "Paste the code from its last page", "", c)
                    .child(self.code_field(c))
                    .children(typed.then_some(send));
                (vec![first.into_any_element(), code.into_any_element()], None)
            }
            Step::Type { url, code, note } => {
                let copied = code.clone();
                let copy = plain("signin-copy", "Copy code").on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                });
                let check = on(cx, |s: &mut Self, _, cx| s.check_sign_in(true, cx));
                let cancel = on(cx, |s: &mut Self, _, cx| s.leave_page(cx));
                let first = parts::row("signin-type", "Type this code on the page", code.clone(), c)
                    .font_family(tokens::FONT_UI)
                    .child(link(url))
                    .child(copy)
                    .child(open(url));
                let under = if signing.not_yet { "Not signed in yet" } else { "" };
                let wait = parts::row("signin-wait", "Waiting for the page", under, c)
                    .child(plain("signin-check", "Check").on_click(move |_, window, cx| check(window, cx)))
                    .child(plain("signin-cancel", "Cancel").on_click(move |_, window, cx| cancel(window, cx)));
                let note = note.clone().map(|n| parts::footnote(n, c).into_any_element());
                (vec![first.into_any_element(), wait.into_any_element()], note)
            }
            Step::Missing { why, install, docs } => {
                let docs = docs
                    .clone()
                    .map(|url| plain("signin-docs", "Read the docs").on_click(move |_, _, cx| cx.open_url(&url)));
                let row = parts::row("signin-missing", why.clone(), "Mekk installs it first", c)
                    .children(docs)
                    .child(again(main("signin-install", install.clone()), true));
                (vec![row.into_any_element()], None)
            }
            Step::Done { email, warns } => {
                let who = email
                    .as_ref()
                    .map_or("Signed in".into(), |e| format!("Signed in as {e}"));
                let done = on(cx, |s: &mut Self, _, cx| s.leave_page(cx));
                let done = move |label: &'static str| main("signin-done", label).on_click(move |_, w, cx| done(w, cx));
                let other = |label: &'static str| again(Button::new("signin-again", label).round(), false);
                match warns {
                    Some(warns) => (
                        vec![parts::row_wrong("signin-is", who, warns.clone(), c).into_any_element()],
                        Some(foot(vec![other("Sign in again"), done("Keep it")])),
                    ),
                    None => {
                        let held = held.map_or(String::new(), |h| format!("{h} on now"));
                        (
                            vec![parts::row("signin-is", who, held, c).into_any_element()],
                            Some(foot(vec![other("Wrong account"), done("Done")])),
                        )
                    }
                }
            }
            Step::Failed(Failure {
                why,
                again: label,
                detail,
            }) => {
                // The code that did not fit still stands in its field.
                let coded = !self.code.read(cx).value().is_empty();
                let show = on(cx, |s: &mut Self, _, cx| s.show_why(cx));
                let more = (detail.is_some() && !signing.shows)
                    .then(|| plain("signin-why", "Show why").on_click(move |_, window, cx| show(window, cx)));
                let start = again(main("signin-retry", label.clone()), false);
                let shown = detail.clone().filter(|_| signing.shows);
                let end = shown.map(|d| parts::footnote(d, c).into_any_element());
                if !coded {
                    let row = parts::row_wrong("signin-failed", "Signing in did not work", why.clone(), c)
                        .children(more)
                        .child(start);
                    return (vec![row.into_any_element()], end);
                }
                let first =
                    parts::row("signin-page", "Open the sign-in page", "A new page gives a new code", c).child(start);
                let code = parts::row_wrong("signin-code", "Paste the code from its last page", why.clone(), c)
                    .children(more)
                    .child(self.code_field(c));
                (vec![first.into_any_element(), code.into_any_element()], end)
            }
        }
    }

    fn code_field(&self, c: &Colors) -> Div {
        div()
            .relative()
            .flex_none()
            .w(FIELD_W)
            .child(Input::new(&self.code).small())
            .children(page_picture::cover(c))
    }
}

// The question before a login called `name` is signed out.
pub fn sign_out_dialog(setup: &Entity<Setup>, id: String, name: &str) -> dialog::Dialog {
    let (yes, no) = (setup.clone(), setup.clone());
    dialog::dialog(
        "signout",
        format!("Sign out of {name}?"),
        "Its sessions wait until you sign in again.",
        "Sign out",
        move |_, _, cx| yes.update(cx, |s, cx| s.sign_out(id.clone(), cx)),
        move |_, _, cx| no.update(cx, |s, cx| s.stay(cx)),
    )
    .deletes()
}
