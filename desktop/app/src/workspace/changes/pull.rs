// The form of a new pull request, in a dialog over the page. The server writes the title and the
// text from the chat, and opens it.
use std::collections::HashMap;

use gpui_kit::component::input::{Escape, Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Banner, Button, Modal, Prop, SearchMenu, Tone};

use super::super::files::fetch;
use super::{Changes, Leads};
use crate::hub::setup::{Setup, SignedIn};
use crate::net::{OpenedPull, PullText};
use crate::shell::wake;
use crate::sidebar::Page;
use crate::theme::menu::Entry;
use crate::theme::{Colors, tokens};

actions!(pull_request, [OpenIt, CancelIt]);

pub(super) const CONTEXT: &str = "NewPullRequest";
const WIDTH: Pixels = px(750.);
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
    draft: bool,
    reviewer: Option<String>,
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
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Title"));
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 14)
                .placeholder("What it does")
        });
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
            draft: false,
            reviewer: None,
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

    // The form for the branch that shows. Its base comes with the text when no push said it.
    pub(super) fn show_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chat.is_empty() {
            return;
        }
        let push = self.next.as_ref().and_then(|n| n.push.clone());
        let branch = self.status.as_ref().map(|s| s.branch.clone());
        let branch = push.as_ref().map(|p| p.branch.clone()).or(branch).unwrap_or_default();
        let (chat, base) = (self.chat.clone(), push.and_then(|p| p.base).unwrap_or_default());
        self.read_reviewers(cx);
        // What was written for another branch does not fit.
        if self.pulls.get(&chat).is_none_or(|f| f.branch != branch) {
            let form = Form::new(branch, base, window, cx);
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
        let branch = form.branch.clone();
        fetch(
            cx,
            move || api.pull_text(&chat).ok(),
            move |c, text, cx| {
                let Some(form) = c.pulls.get_mut(&asked).filter(|f| f.branch == branch) else {
                    return;
                };
                form.writing = false;
                if let Some(t) = &text {
                    // Before the page has read its folder the branch is not known.
                    if form.branch.is_empty() {
                        form.branch.clone_from(&t.branch);
                    }
                    if form.base.is_empty() {
                        form.base.clone_from(&t.base);
                    }
                }
                form.written = text.filter(|t| t.branch == form.branch);
                cx.notify();
            },
        );
    }

    // The plus in the list of pull requests.
    pub fn new_pull(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_form(window, cx);
    }

    // Who can be asked for a review. Without an answer nobody is offered.
    fn read_reviewers(&mut self, cx: &mut Context<Self>) {
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let asked = chat.clone();
        fetch(
            cx,
            move || api.reviewers(&chat).unwrap_or_default(),
            move |c, people, cx| {
                if c.chat == asked {
                    c.reviewers = people;
                    cx.notify();
                }
            },
        );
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
        let (draft, reviewers) = (form.draft, form.reviewer.iter().cloned().collect::<Vec<_>>());
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let asked = chat.clone();
        cx.notify();
        fetch(
            cx,
            move || {
                let body = json!({
                    "title": title, "body": body, "branch": branch, "draft": draft, "reviewers": reviewers,
                });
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

    fn set_form(&mut self, set: impl FnOnce(&mut Form), cx: &mut Context<Self>) {
        if let Some(form) = self.pulls.get_mut(&self.chat) {
            set(form);
            cx.notify();
        }
    }

    // The branch, who is asked and whether it is a draft, as small buttons under the text.
    fn form_props(&self, form: &Form, cx: &Context<Self>) -> Div {
        let way = format!("{} ← {}", form.base, form.branch);
        let now = form.reviewer.clone();
        let people = self.reviewers.iter().map(|name| {
            let (me, who, on) = (cx.weak_entity(), name.clone(), now.as_ref() == Some(name));
            Entry::toggle(name.clone(), on, move |_, cx| {
                let to = (!on).then(|| who.clone());
                let _ = me.update(cx, |ch, cx| ch.set_form(|f| f.reviewer = to, cx));
            })
        });
        let draft = form.draft;
        let button = Button::new("scm-pull-reviewer", now.clone().unwrap_or_else(|| "Reviewer".into()))
            .icon("person")
            .round();
        let asks = SearchMenu::new("scm-pull-reviewers", button, people.collect()).placeholder("Ask for a review...");
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(tokens::SPACE_6)
            .child(Prop::new("scm-pull-way", way).icon("pull-request"))
            .children((!self.reviewers.is_empty()).then_some(asks))
            .child(
                Button::new("scm-pull-draft", if draft { "Draft, on" } else { "Draft" })
                    .icon(if draft { "check" } else { "edit" })
                    .round()
                    .on_click(cx.listener(move |ch, _, _, cx| ch.set_form(|f| f.draft = !draft, cx))),
            )
    }

    // The dialog while the form is open.
    pub(super) fn form_el(&mut self, c: &Colors, window: &mut Window, cx: &mut Context<Self>) -> Option<Modal> {
        let form = self.pulls.get_mut(&self.chat).filter(|f| f.open)?;
        form.fill(window, cx);
        let form = self.form()?;
        let why = form.refused.as_ref();
        let signs = why.is_some_and(|w| w.1);
        let steps = signs.then(|| self.signing(c, cx)).flatten();
        let signs = signs && steps.is_none();
        let sign = signs.then(|| {
            Button::new("scm-pull-sign-in", "Sign in").on_click(cx.listener(|ch, _, window, cx| ch.sign_in(window, cx)))
        });
        let refused = why.map(|(why, _)| {
            let said = format!("GitHub refused it. {why}. What you wrote is kept.");
            let banner = Banner::new("scm-pull-refused", Tone::Err, said);
            match sign {
                Some(sign) => banner.button(sign),
                None => banner,
            }
        });
        let (can, form) = (form.can_open(cx), self.form()?);
        let open = Button::new("scm-pull-open", "Open pull request")
            .tip("Open it (⌘Enter)")
            .disabled(!can)
            .loading(form.sending)
            .on_click(cx.listener(|ch, _, _, cx| ch.open_pull(cx)));
        let title = if self.folder.is_empty() {
            "New pull request".to_owned()
        } else {
            format!("{} › New pull request", self.folder)
        };
        let writing = form.writing.then_some("Writing it from the session…");
        let body = div()
            .key_context(CONTEXT)
            .on_action(cx.listener(|ch, _: &OpenIt, _, cx| ch.open_pull(cx)))
            .on_action(cx.listener(|ch, _: &CancelIt, window, cx| ch.close_form(window, cx)))
            .on_action(cx.listener(|ch, _: &Escape, window, cx| ch.close_form(window, cx)))
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(
                Input::new(&form.title)
                    .appearance(false)
                    .text_size(tokens::TEXT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .px_0(),
            )
            .child(
                div().min_h(px(96.)).mx(-tokens::SPACE_8).child(
                    Textarea::new(&form.body)
                        .appearance(false)
                        .text_size(tokens::TEXT_READING)
                        .line_height(tokens::LINE_READING),
                ),
            )
            .children(writing.map(|t| div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted).child(t)))
            .child(self.form_props(form, cx))
            .children(refused)
            .children(steps);
        Some(
            Modal::new(
                "scm-pull",
                title,
                cx.listener(|ch, _, window, cx| ch.close_form(window, cx)),
            )
            .width(WIDTH)
            .held()
            .focus(&form.title.focus_handle(cx))
            .child(body)
            .button(if can { open.primary() } else { open }),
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
