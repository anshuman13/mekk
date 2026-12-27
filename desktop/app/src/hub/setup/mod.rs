// What Mekk still needs, each with one button: GET /api/setup without the rows that are ok. Home shows one at a time and
// Settings its sign-in. It is read when Home opens and when the window becomes the active one, at most once a minute, and after an action.
mod page;
pub mod rules;
mod view;

pub use page::sign_out_dialog;

use std::time::{Duration, Instant};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;

use crate::net::Api;
use crate::ops::mcp::CONNECTORS_URL;
use crate::shell::{RunInTerminal, wake};
use crate::sidebar::Page;
use rules::{Kind, SetupAction, SetupRow, SignIn, Step, due, looked, settings_group, shown, started};

const LOOK_AGAIN: Duration = Duration::from_secs(3);

// Asks the shell for a group of Settings.
pub struct ShowSettings(pub &'static str);

// An account was signed in or out.
pub struct SignedIn;

struct Signing {
    id: String,
    step: Step,
    // Check was pressed and the page had not been finished.
    not_yet: bool,
    // Its link was copied.
    copied: bool,
    // The command's own line is open.
    shows: bool,
}

// Sign out was pressed: it asks, runs, or failed with why.
#[derive(Clone, PartialEq)]
pub enum Leaving {
    Asks,
    Runs,
    Failed(String),
}

pub struct Setup {
    api: Api,
    rows: Vec<SetupRow>,
    // The page of the active window, None while it is not active.
    front: Option<Page>,
    // The open chat has no messages, so it shows the rows.
    last: Option<Instant>,
    reads: u64,
    // The first read has ended, with or without an answer.
    pub known: bool,
    // The row whose action runs, and the one whose action failed with why.
    busy: Option<String>,
    failed: Option<(String, String)>,
    signing: Option<Signing>,
    // Its page in Settings shows what came of it until it is closed there.
    stays: bool,
    leaving: Option<(String, Leaving)>,
    // Counts the sign-in's requests: an answer to an earlier one is dropped.
    asks: u64,
    code: Entity<InputState>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<ShowSettings> for Setup {}
impl EventEmitter<SignedIn> for Setup {}

// The page asks for the code, so it is on the clipboard by then.
fn open_with(url: &str, code: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(code.to_owned()));
    cx.open_url(url);
}

impl Setup {
    pub fn new(api: Api, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("Code"));
        let subs = vec![
            cx.subscribe(&code, |s, _, ev: &InputEvent, cx| match ev {
                InputEvent::PressEnter { .. } => s.send_code(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
            wake::on_front(cx, Self::fronted),
        ];
        Self {
            api,
            rows: Vec::new(),
            front: None,
            last: None,
            reads: 0,
            known: false,
            busy: None,
            failed: None,
            signing: None,
            stays: false,
            leaving: None,
            asks: 0,
            code,
            _subs: subs,
        }
    }

    fn fronted(&mut self, front: Option<Page>, cx: &mut Context<Self>) {
        let came = self.front.is_none() && front.is_some();
        self.front = front;
        if came {
            self.check_sign_in(false, cx);
        }
        self.look(cx);
    }

    // Reads the rows once, for the number beside Needs you, and then when they are in view and the last read is a minute old.
    fn look(&mut self, cx: &mut Context<Self>) {
        let first = self.last.is_none() && self.front.is_some();
        let in_view = first || matches!(self.front, Some(Page::Home | Page::Needs));
        if in_view && due(self.last, cx.background_executor().now()) {
            self.read(cx);
        }
    }

    pub fn rows(&self) -> &[SetupRow] {
        &self.rows
    }

    pub fn read(&mut self, cx: &mut Context<Self>) {
        self.last = Some(cx.background_executor().now());
        self.reads += 1;
        let (api, n) = (self.api.clone(), self.reads);
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.setup() }).await;
            let _ = this.update(cx, |s, cx| {
                if s.reads == n {
                    s.took(got, cx);
                }
            });
        })
        .detach();
    }

    fn took(&mut self, got: Result<Vec<SetupRow>, String>, cx: &mut Context<Self>) {
        let busy = self.busy.take();
        let done = self
            .signing
            .take_if(|s| !self.stays && matches!(s.step, Step::Done { warns: None, .. }))
            .is_some();
        let mut changed = busy.is_some() || done || !std::mem::replace(&mut self.known, true);
        match got {
            Ok(rows) => {
                let rows = shown(rows);
                changed |= rows != self.rows;
                self.rows = rows;
            }
            Err(e) => {
                log::warn!("setup not read: {e}");
                self.failed = busy.map(|id| (id, e));
            }
        }
        if changed {
            cx.notify();
        }
    }

    fn act(&mut self, id: &str, action: &SetupAction, window: &mut Window, cx: &mut Context<Self>) {
        self.failed = None;
        match action.kind {
            Kind::SignIn => self.sign_in(&action.value, window, cx),
            Kind::Terminal => window.dispatch_action(
                Box::new(RunInTerminal {
                    cmd: action.value.clone(),
                }),
                cx,
            ),
            Kind::Post => self.post(id, action.value.clone(), cx),
            Kind::Connectors => cx.open_url(CONNECTORS_URL),
            Kind::Page => cx.emit(ShowSettings(settings_group(&action.value))),
            Kind::Recheck => {
                self.busy = Some(id.to_owned());
                self.read(cx);
            }
            Kind::Unknown => {}
        }
        cx.notify();
    }

    fn post(&mut self, id: &str, path: String, cx: &mut Context<Self>) {
        self.busy = Some(id.to_owned());
        let (api, id) = (self.api.clone(), id.to_owned());
        cx.spawn(async move |this, cx| {
            let done = cx.background_spawn(async move { api.setup_post(&path) }).await;
            let _ = this.update(cx, |s, cx| match done {
                Ok(()) => s.read(cx),
                Err(e) => {
                    s.busy = None;
                    s.failed = Some((id, e));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // Starts the sign-in on the server. Codex's link opens here; Claude's waits for the user to pick the browser, since
    // the page approves the account that browser is signed in to. Only one runs, so another one ends.
    pub fn sign_in(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.start(id, false, window, cx);
    }

    pub(super) fn start(&mut self, id: &str, install: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.leaving = None;
        if self.signing.as_ref().is_some_and(|s| s.id != id) {
            self.cancel(cx);
        }
        self.code.update(cx, |i, cx| i.set_value("", window, cx));
        let window = window.window_handle();
        let begin = move |api: &Api, id: &str| api.sign_in(id, install);
        self.ask(id, Step::Starting, begin, cx, move |s, reply, cx| {
            let step = started(reply);
            match &step {
                Step::Paste { .. } => {
                    let field = s.code.clone();
                    cx.defer(move |cx| {
                        let _ = window.update(cx, |_, window, cx| field.update(cx, |i, cx| i.focus(window, cx)));
                    });
                }
                Step::Type { url, code, .. } => open_with(url, code, cx),
                _ => {}
            }
            Some(step)
        });
    }

    fn send_code(&mut self, cx: &mut Context<Self>) {
        let code = self.code.read(cx).value().trim().to_owned();
        let Some(Signing {
            id,
            step: Step::Paste { .. },
            ..
        }) = &self.signing
        else {
            return;
        };
        if code.is_empty() {
            return;
        }
        let id = id.clone();
        let send = move |api: &Api, id: &str| api.sign_in_code(id, &code);
        self.ask(&id, Step::Checking, send, cx, |_, reply, _| Some(started(reply)));
    }

    // Whether a sign-in that waits for its page went through, asked when the user comes back from it or
    // presses Check.
    fn check_sign_in(&mut self, pressed: bool, cx: &mut Context<Self>) {
        let Some(s) = self.signing.as_ref().filter(|s| s.step.waits() || s.step.follows()) else {
            return;
        };
        let (id, step) = (s.id.clone(), s.step.clone());
        let now = step.clone();
        self.ask(&id, step, Api::sign_in_state, cx, move |s, reply, cx| {
            let step = looked(&now, reply);
            // Installing went over into signing in.
            if let Some(Step::Type { url, code, .. }) = &step {
                open_with(url, code, cx);
            }
            if let (true, None, Some(signing)) = (pressed, &step, &mut s.signing) {
                signing.not_yet = true;
                cx.notify();
            }
            if step.is_none() {
                s.follow(cx);
            }
            step
        });
    }

    // Looks again in a while. Another request meanwhile looks for itself.
    fn follow(&mut self, cx: &mut Context<Self>) {
        if !self.signing.as_ref().is_some_and(|s| s.step.follows()) {
            return;
        }
        let n = self.asks;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOOK_AGAIN).await;
            let _ = this.update(cx, |s, cx| {
                if s.asks == n {
                    s.check_sign_in(false, cx);
                }
            });
        })
        .detach();
    }

    pub fn ask_out(&mut self, id: &str, cx: &mut Context<Self>) {
        self.leaving = Some((id.to_owned(), Leaving::Asks));
        cx.notify();
    }

    // Where signing `id` out is.
    pub fn leaves(&self, id: &str) -> Option<&Leaving> {
        self.leaving.as_ref().filter(|l| l.0 == id).map(|l| &l.1)
    }

    fn stay(&mut self, cx: &mut Context<Self>) {
        self.leaving = None;
        cx.notify();
    }

    fn sign_out(&mut self, id: String, cx: &mut Context<Self>) {
        self.leaving = Some((id.clone(), Leaving::Runs));
        cx.notify();
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let of = id.clone();
            let done = cx.background_spawn(async move { api.sign_out(&of) }).await;
            let _ = this.update(cx, |s, cx| {
                s.leaving = done.err().map(|e| (id, Leaving::Failed(e)));
                if s.leaving.is_none() {
                    cx.emit(SignedIn);
                    s.read(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    // Sends one request of the sign-in and shows `step` meanwhile; `f` gives the next step, None to stay.
    fn ask(
        &mut self,
        id: &str,
        step: Step,
        call: impl FnOnce(&Api, &str) -> Result<SignIn, String> + Send + 'static,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, Result<SignIn, String>, &mut Context<Self>) -> Option<Step> + 'static,
    ) {
        self.asks += 1;
        let (api, id, n) = (self.api.clone(), id.to_owned(), self.asks);
        if self.signing.as_ref().is_none_or(|s| s.step != step) {
            cx.notify();
        }
        let same = self.signing.take().filter(|s| s.id == id && s.step == step);
        self.signing = Some(same.unwrap_or_else(|| Signing {
            id: id.clone(),
            step,
            not_yet: false,
            copied: false,
            shows: false,
        }));
        cx.spawn(async move |this, cx| {
            let reply = cx.background_spawn(async move { call(&api, &id) }).await;
            let _ = this.update(cx, |s, cx| {
                if s.asks != n {
                    return;
                }
                if let Some(step) = f(s, reply, cx) {
                    s.stepped(step, cx);
                }
            });
        })
        .detach();
    }

    fn copy_link(&mut self, url: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(url));
        if let Some(s) = &mut self.signing {
            s.copied = true;
        }
        cx.notify();
    }

    fn show_why(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = &mut self.signing {
            s.shows = true;
        }
        cx.notify();
    }

    fn stepped(&mut self, step: Step, cx: &mut Context<Self>) {
        let done = matches!(step, Step::Done { .. });
        if let Some(s) = &mut self.signing {
            s.step = step;
        }
        if done {
            cx.emit(SignedIn);
            self.read(cx);
        }
        self.follow(cx);
        cx.notify();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.stays = false;
        let Some(s) = self.signing.take() else { return };
        self.asks += 1;
        let api = self.api.clone();
        cx.background_spawn(async move {
            if let Err(e) = api.cancel_sign_in(&s.id) {
                log::warn!("sign-in not cancelled: {e}");
            }
        })
        .detach();
        cx.notify();
    }

    pub fn bridge_state(&self) -> serde_json::Value {
        json!({
            "rows": self.rows.iter().map(|r| &r.id).collect::<Vec<_>>(),
            "reads": self.reads,
            "busy": self.busy,
            "failed": self.failed.as_ref().map(|f| &f.1),
            "signing": self.signing.as_ref().map(|s| json!([s.id, s.step.name()])),
        })
    }
}
