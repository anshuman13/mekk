// The form of a new pull request, in the place of the box, the commit and the files. The server writes the title and the
// text from the chat, and opens it.
use std::collections::HashMap;

use gpui_kit::component::input::{Escape, InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Banner, Button, Field, Tone};

use super::super::files::fetch;
use super::{Changes, Leads};
use crate::hub::setup::{Setup, SignedIn};
use crate::net::{OpenedPull, PullText};
use crate::shell::wake;
use crate::sidebar::{Page, parts};
use crate::theme::{Colors, tokens};

actions!(pull_request, [OpenIt, CancelIt]);

pub(super) const CONTEXT: &str = "NewPullRequest";
// The sign-in to GitHub, by its id on the server.
pub(super) const GITHUB: &str = "github";

pub(super) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-enter", OpenIt, Some("NewPullRequest && !Input")),
        KeyBinding::new("escape", CancelIt, Some("NewPullRequest && !Input")),
    ]);
}

// The form of a chat. It stays after Cancel and a refusal, until the pull request is open.
pub(super) struct Form {
    pub(super) title: Entity<InputState>,
    body: Entity<TextareaState>,
    open: bool,
    // Where it goes from and into.
    branch: String,
    base: String,
    // What the server wrote, as it stands in the fields. A field with something else is the user's.
    filled: (String, String),
    // Its answer, until the next draw puts it in.
    written: Option<PullText>,
    writing: bool,
    sending: bool,
    // Why the last request was refused, and whether signing in helps.
    refused: Option<(String, bool)>,
    _subs: [Subscription; 2],
}

pub(super) type Forms = HashMap<String, Form>;

impl Form {
    fn new(branch: String, base: String, window: &mut Window, cx: &mut Context<Changes>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx));
        let body = cx.new(|cx| TextareaState::new(window, cx).auto_grow(4, 14));
        let heard = |c: &mut Changes, ev: &InputEvent, cx: &mut Context<Changes>| match ev {
            InputEvent::PressEnter { secondary: true, .. } => c.open_pull(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        };
        let subs = [
            cx.subscribe(&title, move |c, _, ev, cx| heard(c, ev, cx)),
            cx.subscribe(&body, move |c, _, ev, cx| heard(c, ev, cx)),
        ];
        Self {
            title,
            body,
            open: false,
            branch,
            base,
            filled: Default::default(),
            written: None,
            writing: false,
            sending: false,
            refused: None,
            _subs: subs,
        }
    }

    fn texts(&self, cx: &App) -> (String, String) {
        let title = self.title.read(cx).value().to_string();
        (title, self.body.read(cx).value().to_string())
    }

    fn can_open(&self, cx: &App) -> bool {
        !self.sending && !self.title.read(cx).value().trim().is_empty()
    }

    // Fills the fields the user has not touched.
    fn fill(&mut self, window: &mut Window, cx: &mut Context<Changes>) {
        let Some(w) = self.written.take() else { return };
        let (title, body) = self.texts(cx);
        if title == self.filled.0 {
            self.title.update(cx, |t, cx| t.set_value(w.title.clone(), window, cx));
            self.filled.0 = w.title;
        }
        if body == self.filled.1 {
            self.body.update(cx, |t, cx| t.set_value(w.body.clone(), window, cx));
            self.filled.1 = w.body;
        }
    }
}

impl Changes {
    // The sign-in of the window, which the pane draws where GitHub asks for one.
    pub fn use_setup(&mut self, setup: &Entity<Setup>, cx: &mut Context<Self>) {
        self.setup_subs = vec![
            cx.observe(setup, |_, _, cx| cx.notify()),
            cx.subscribe(setup, |c, _, _: &SignedIn, cx| {
                for form in c.pulls.values_mut() {
                    form.refused.take_if(|r| r.1);
                }
                c.refresh(cx);
            }),
        ];
        self.setup = Some(setup.clone());
    }

    pub(super) fn sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(setup) = &self.setup {
            setup.update(cx, |s, cx| s.sign_in(GITHUB, window, cx));
        }
    }

    // The steps of a sign-in to GitHub that runs, for the place of the buttons.
    pub(super) fn signing(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        self.setup.as_ref()?.update(cx, |s, cx| s.steps(GITHUB, c, cx))
    }

    // The form of the shown chat, while it is open.
    pub(super) fn form(&self) -> Option<&Form> {
        self.pulls.get(&self.chat).filter(|f| f.open)
    }

    pub(super) fn show_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(push) = self.next.as_ref().and_then(|n| n.push.clone()) else {
            return;
        };
        let (chat, base) = (self.chat.clone(), push.base.unwrap_or_default());
        // What was written for another branch does not fit.
        if self.pulls.get(&chat).is_none_or(|f| f.branch != push.branch) {
            let form = Form::new(push.branch.clone(), base, window, cx);
            self.pulls.insert(chat.clone(), form);
        }
        let Some(form) = self.pulls.get_mut(&chat) else { return };
        form.open = true;
        form.title.update(cx, |t, cx| t.focus(window, cx));
        cx.notify();
        if std::mem::replace(&mut form.writing, true) {
            return;
        }
        let api = self.api.clone();
        let asked = chat.clone();
        fetch(
            cx,
            move || api.pull_text(&chat).ok(),
            move |c, text, cx| {
                let Some(form) = c.pulls.get_mut(&asked).filter(|f| f.branch == push.branch) else {
                    return;
                };
                form.writing = false;
                form.written = text.filter(|t| t.branch == form.branch);
                cx.notify();
            },
        );
    }

    // The form for the branch as it is, also without a push from here.
    pub fn new_pull(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_form(window, cx);
    }

    fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = self.pulls.get_mut(&self.chat) {
            form.open = false;
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn open_pull(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.pulls.get_mut(&self.chat).filter(|f| f.open && f.can_open(cx)) else {
            return;
        };
        form.sending = true;
        let ((title, body), branch) = (form.texts(cx), form.branch.clone());
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let asked = chat.clone();
        cx.notify();
        fetch(
            cx,
            move || {
                let body = json!({ "title": title, "body": body, "branch": branch });
                api.open_pull(&chat, body).map_err(|e| e.to_string())
            },
            move |c, r, cx| c.pull_opened(&asked, r, cx),
        );
    }

    fn pull_opened(&mut self, chat: &str, r: Result<OpenedPull, String>, cx: &mut Context<Self>) {
        cx.notify();
        let why = match r {
            Ok(OpenedPull { pr: Some(number), .. }) => {
                let open = self.pulls.remove(chat).is_some_and(|f| f.open);
                // Not when the user went elsewhere meanwhile.
                if open && self.chat == chat && wake::on_page(Page::Changes, cx) {
                    cx.emit(Leads::Pull(number));
                }
                return self.refresh(cx);
            }
            Ok(said) => (said.why, said.signin),
            Err(e) => (e.trim_end_matches('.').to_owned(), false),
        };
        if let Some(form) = self.pulls.get_mut(chat) {
            form.sending = false;
            form.refused = Some(why);
        }
        // It can be merged or open by now.
        self.refresh(cx);
    }

    // The pane while the form is open.
    pub(super) fn form_pane(&mut self, c: &Colors, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let form = self.pulls.get_mut(&self.chat).filter(|f| f.open)?;
        form.fill(window, cx);
        let form = self.form()?;
        let help = if form.writing {
            "Writing it from the chat…".to_owned()
        } else {
            format!("From {} into {}", form.branch, form.base)
        };
        let why = form.refused.as_ref();
        let signs = why.is_some_and(|w| w.1);
        let steps = signs.then(|| self.signing(c, cx)).flatten();
        let main = if signs {
            Button::new("scm-pull-sign-in", "Sign in")
                .primary()
                .on_click(cx.listener(|ch, _, window, cx| ch.sign_in(window, cx)))
        } else {
            let label = if why.is_some() { "Retry" } else { "Open it" };
            let can = form.can_open(cx);
            let b = Button::new("scm-pull-open", label)
                .tip("Open it (⌘Enter)")
                .disabled(!can)
                .on_click(cx.listener(|ch, _, _, cx| ch.open_pull(cx)));
            if can { b.primary() } else { b }
        };
        let cancel = Button::new("scm-pull-cancel", "Cancel")
            .tip("Cancel (Escape)")
            .on_click(cx.listener(|ch, _, window, cx| ch.close_form(window, cx)));
        let buttons = steps.unwrap_or_else(|| div().flex().flex_wrap().gap(tokens::SPACE_8).child(main).child(cancel));
        let form = div()
            .id("scm-pull")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .gap(tokens::SPACE_12)
            .px(tokens::SPACE_12)
            .pt(tokens::SPACE_4)
            .pb(tokens::SPACE_12)
            .child(
                div()
                    .text_size(tokens::TEXT_TITLE)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child("New pull request"),
            )
            .children(why.map(|(why, _)| {
                let said = format!("{why}. What you wrote is kept.");
                div()
                    .flex_none()
                    .child(Banner::new("scm-pull-refused", Tone::Err, said))
            }))
            .child(Field::text("Title", &form.title).disabled(form.sending))
            .child(
                Field::area("What it does", &form.body)
                    .disabled(form.sending)
                    .help(help),
            )
            .child(buttons);
        Some(
            div()
                .key_context(CONTEXT)
                .track_focus(&self.focus)
                .on_action(cx.listener(|ch, _: &OpenIt, _, cx| ch.open_pull(cx)))
                .on_action(cx.listener(|ch, _: &CancelIt, window, cx| ch.close_form(window, cx)))
                .on_action(cx.listener(|ch, _: &Escape, window, cx| ch.close_form(window, cx)))
                .child(parts::title("Changes", c))
                .child(form),
        )
    }

    pub(super) fn form_state(&self, cx: &App) -> Option<serde_json::Value> {
        let form = self.form()?;
        let (title, body) = form.texts(cx);
        Some(json!({
            "title": title,
            "text": body,
            "branch": form.branch,
            "writing": form.writing,
            "sending": form.sending,
            "refused": form.refused.as_ref().map(|r| &r.0),
        }))
    }
}
