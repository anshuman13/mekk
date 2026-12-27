use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::rules::{Failure, Kind, SetupRow, Step, where_to_open};
use super::{Leaving, Setup};
use crate::shell::frames;
use crate::theme::Colors;
use crate::theme::{kit, tokens};

fn said(text: impl Into<SharedString>, color: Hsla) -> Div {
    div().text_size(tokens::TEXT_SMALL).text_color(color).child(text.into())
}

fn line() -> Div {
    div().flex().flex_wrap().items_center().gap(tokens::SPACE_8)
}

impl Setup {
    // The row's button, and under it why the last press failed or the steps of its sign-in. `later` stands before the button
    // until it was pressed.
    pub fn act_el(&self, r: &SetupRow, later: Option<AnyElement>, c: &Colors, cx: &mut Context<Self>) -> Div {
        self.act_as(r, later, false, c, cx)
    }

    // The same beside a page's own main button.
    pub fn act_quiet(&self, r: &SetupRow, c: &Colors, cx: &mut Context<Self>) -> Div {
        self.act_as(r, None, true, c, cx)
    }

    fn act_as(&self, r: &SetupRow, later: Option<AnyElement>, quiet: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        frames::drew("setup", cx);
        let action = r.action.clone().filter(|a| a.kind != Kind::Unknown);
        let signs = action.as_ref().filter(|a| a.kind == Kind::SignIn);
        let steps = signs.and_then(|a| self.steps(&a.value, c, cx));
        let busy = self.busy.as_ref() == Some(&r.id);
        let why = self.failed.as_ref().filter(|f| f.0 == r.id);
        let id = r.id.clone();
        let press = match action {
            _ if busy && quiet => Some(kit::button("setup-do", "Working", c).bg(c.surf_bg).opacity(tokens::OFF)),
            _ if busy => Some(kit::primary_off("setup-do", "Working", "", c)),
            Some(a) if steps.is_none() => Some(
                if quiet {
                    kit::button("setup-do", a.label.clone(), c).bg(c.surf_bg)
                } else {
                    kit::primary("setup-do", a.label.clone(), "", c)
                }
                .debug_selector(|| "setup-do".into())
                .on_click(cx.listener(move |s, _, window, cx| s.act(&id, &a, window, cx))),
            ),
            _ => None,
        };
        let buttons = steps.is_none().then(|| line().children(later).children(press));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .children(why.map(|f| said(f.1.clone(), c.err)))
            .children(steps)
            .children(buttons)
    }

    // The open sign-in of login `id`: what to do on its page, and the field for its code.
    pub fn steps(&self, id: &str, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let signing = self.signing.as_ref().filter(|s| s.id == id)?;
        let cancel = |label: &'static str| {
            kit::button("signin-cancel", label, c).on_click(cx.listener(|s, _, _, cx| s.cancel(cx)))
        };
        let again = |url: &str| {
            let url = url.to_owned();
            kit::button("signin-open", "Open page", c).on_click(move |_, _, cx| cx.open_url(&url))
        };
        let copy_link = |url: &str| {
            let url = url.to_owned();
            let label = if signing.copied { "Link copied" } else { "Copy link" };
            kit::button("signin-copy-link", label, c)
                .on_click(cx.listener(move |s, _, _, cx| s.copy_link(url.clone(), cx)))
        };
        let out = div().flex().flex_col().gap(tokens::SPACE_8);
        Some(match &signing.step {
            Step::Starting => out.child(
                line()
                    .child(said("Getting the sign-in page", c.fg_muted))
                    .child(cancel("Cancel")),
            ),
            Step::Paste { url, slot, expects } => out
                .child(said(where_to_open(slot.as_deref(), expects.as_deref()), c.fg_muted))
                .child(line().child(again(url)).child(copy_link(url)))
                .child(said("Then paste the code the page shows", c.fg_muted))
                .child(
                    line()
                        .child(div().flex_1().min_w(px(180.)).child(Input::new(&self.code).small()))
                        .child(
                            kit::primary("signin-send", "Send code", "check", c)
                                .on_click(cx.listener(|s, _, _, cx| s.send_code(cx))),
                        )
                        .child(cancel("Cancel")),
                ),
            Step::Type { url, code, note } => {
                let copied = code.clone();
                out.child(said(
                    if signing.not_yet {
                        "Not signed in yet. Type this code on the page, then check again"
                    } else {
                        "Type this code on the page that opened. Mekk goes on by itself"
                    },
                    c.fg_muted,
                ))
                .child(
                    line()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(120.))
                                .font_family(tokens::FONT_CODE)
                                .text_size(tokens::TEXT_HEADLINE)
                                .text_color(c.fg_strong)
                                .child(code.clone()),
                        )
                        .child(kit::button("signin-copy", "Copy code", c).on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                        }))
                        .child(again(url))
                        .child(copy_link(url))
                        .child(
                            kit::button("signin-check", "Check", c)
                                .on_click(cx.listener(|s, _, _, cx| s.check_sign_in(true, cx))),
                        )
                        .child(cancel("Cancel")),
                )
                .children(note.clone().map(|n| said(n, c.fg_muted)))
            }
            Step::Checking => out.child(
                line()
                    .child(said("Checking the code", c.fg_muted))
                    .child(cancel("Cancel")),
            ),
            Step::Missing { why, install, docs } => {
                let id = id.to_owned();
                out.child(said(why.clone(), c.fg_muted)).child(
                    line()
                        .child(
                            kit::primary("signin-install", install.clone(), "", c)
                                .on_click(cx.listener(move |s, _, window, cx| s.start(&id, true, window, cx))),
                        )
                        .children(docs.clone().map(|url| {
                            kit::button("signin-docs", "Read the docs", c).on_click(move |_, _, cx| cx.open_url(&url))
                        }))
                        .child(cancel("Cancel")),
                )
            }
            Step::Installing => out.child(
                line()
                    .child(said("Installing. The sign-in page opens after that", c.fg_muted))
                    .child(cancel("Cancel")),
            ),
            Step::Done { email: None, .. } => out.child(said("Signed in", c.ok)),
            Step::Done {
                email: Some(email),
                warns,
            } => {
                let id = id.to_owned();
                let again = if warns.is_some() {
                    kit::primary("signin-again", "Sign in again", "", c)
                } else {
                    kit::button("signin-again", "Wrong account", c)
                }
                .on_click(cx.listener(move |s, _, window, cx| s.sign_in(&id, window, cx)));
                let done = cancel(if warns.is_some() { "Keep it" } else { "Done" });
                let buttons = if warns.is_some() {
                    line().child(again).child(done)
                } else {
                    line().child(done).child(again)
                };
                out.child(said(format!("Signed in as {email}"), c.ok))
                    .children(warns.clone().map(|w| said(w, c.warn)))
                    .child(buttons)
            }
            Step::Failed(Failure { why, again, detail }) => {
                let id = id.to_owned();
                let show = detail.is_some() && !signing.shows;
                out.child(said(why.clone(), c.err))
                    .children(detail.clone().filter(|_| signing.shows).map(|d| said(d, c.fg_muted)))
                    .child(
                        line()
                            .child(
                                kit::button("signin-retry", again.clone(), c)
                                    .on_click(cx.listener(move |s, _, window, cx| s.sign_in(&id, window, cx))),
                            )
                            .children(show.then(|| {
                                kit::button("signin-why", "Show why", c)
                                    .on_click(cx.listener(|s, _, _, cx| s.show_why(cx)))
                            }))
                            .child(cancel("Close")),
                    )
            }
        })
    }

    // The question before login `id`, called `name`, is signed out, and what came of it.
    pub fn leaving(&self, id: &str, name: &str, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let (_, leaving) = self.leaving.as_ref().filter(|l| l.0 == id)?;
        let id = id.to_owned();
        let stay = kit::button("signout-cancel", "Cancel", c).on_click(cx.listener(|s, _, _, cx| s.stay(cx)));
        let out = |label: &'static str| {
            kit::button("signout-go", label, c).on_click(cx.listener(move |s, _, _, cx| s.sign_out(id.clone(), cx)))
        };
        let (text, color, buttons) = match leaving {
            Leaving::Asks => (
                format!("Sign out of {name}? Its chats wait until you sign in again"),
                c.fg_muted,
                Some(line().child(out("Sign out")).child(stay)),
            ),
            Leaving::Runs => ("Signing out".into(), c.fg_muted, None),
            Leaving::Failed(why) => (
                format!("Not signed out: {why}"),
                c.err,
                Some(line().child(out("Retry")).child(stay)),
            ),
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_8)
                .child(said(text, color))
                .children(buttons),
        )
    }
}
