// Going live: which changes of main customers do not have, one button that sends them after a question, and the places with
// what runs there. A place opens on a page of its own (`place.rs`). The server writes the titles and the questions.
mod live;
mod place;
#[cfg(test)]
mod tests;
mod words;

use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};
use tilework_gpui::{Breadcrumbs, Choices};

use super::data::{DeployEnv, DeployStatus, DeployVersion, LiveAct, PullChat};
use super::pulls::StartChat;
use crate::hub::board::bar::{bar_row, page_head};
use crate::net::{Api, DeployTo};
use crate::page_text::PageText;
use crate::pane;
use crate::shell::history::{PageScroll, Spot};
use crate::shell::wake::{self, Scope};
use crate::sidebar::Page;
use crate::store::{Changed, Store};
use crate::theme::Colors;
use crate::theme::dialog::Dialog;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Theme, dialog, keys, kit, nothing, tokens};
use crate::time::now_ms;
use place::Finder;
pub use words::{left_out, put_back, setup_prompt};

actions!(deploy, [Cancel]);

const CONTEXT: &str = "Deploy";
pub const NAME: &str = "Going live";
const PLACE: &str = "place";

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some(CONTEXT))]);
}

// How often the page is read while a deploy or checks run, and else.
const SOON: Duration = Duration::from_secs(10);
const LATER: Duration = Duration::from_secs(60);
// How many times the page is read soon after a deploy was sent, which GitHub may not list yet.
const AFTER_SEND: u8 = 3;

#[derive(Clone)]
pub enum Ask {
    // What the server says would go out.
    Deploy(DeployEnv, DeployVersion),
    Rollback(DeployEnv),
}

// Asks the agent of the open chat for something.
pub struct AskAgent(pub String);

// Leads to the files of the project.
pub struct ShowFiles;

impl EventEmitter<ShowFiles> for Deploy {}
impl EventEmitter<StartChat> for Deploy {}
impl EventEmitter<AskAgent> for Deploy {}

pub struct Deploy {
    api: Api,
    store: Entity<Store>,
    pub focus: FocusHandle,
    // The chat whose project shows, None while another one opens.
    chat: Option<String>,
    app: String,
    status: Option<DeployStatus>,
    error: Option<String>,
    // The place whose page shows, by the name of its environment.
    open: Option<String>,
    all: bool,
    reading: Option<Task<()>>,
    again: Option<Task<()>>,
    sent: u8,
    // Reads what would go out, before the question. Dropping it ends that.
    look: Option<Task<()>>,
    // A deploy is on its way to the server.
    sending: bool,
    // A folder with the failed checks is made.
    fixing: Option<Task<()>>,
    // Why the last press did nothing, until the next one.
    refused: Option<String>,
    // It was putting a version back, which can be asked again.
    not_back: bool,
    ask: Option<Ask>,
    finder: Finder,
    scroll: PageScroll,
    _subs: Vec<Subscription>,
}

impl Deploy {
    pub fn new(api: Api, store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Find a branch or paste a commit"));
        let subs = vec![
            cx.subscribe(&field, |d, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => d.typed(cx),
                InputEvent::PressEnter { .. } => d.pick_marked(cx),
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
            }),
            cx.subscribe(&store, |d, _, _: &Changed, cx| {
                if wake::on_page(Page::Deploy, cx) {
                    d.moved(cx);
                }
            }),
        ];
        Self {
            api,
            store,
            focus: cx.focus_handle(),
            chat: None,
            app: String::new(),
            status: None,
            error: None,
            open: None,
            all: false,
            reading: None,
            again: None,
            sent: 0,
            look: None,
            sending: false,
            fixing: None,
            refused: None,
            not_back: false,
            ask: None,
            finder: Finder::new(field),
            scroll: PageScroll::default(),
            _subs: subs,
        }
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        if !self.moved(cx) {
            self.read(cx);
            cx.notify();
        }
    }

    // Goes over to the open chat when it is another one than the page is about. Until the server has opened it nothing
    // shows, so no deploy goes to the project of the chat before.
    fn moved(&mut self, cx: &mut Context<Self>) -> bool {
        let store = self.store.read(cx);
        let chat = store.chats.settled.then(|| store.chat_id().to_owned());
        if chat == self.chat {
            return false;
        }
        self.chat = chat;
        self.app.clear();
        self.clear();
        self.read(cx);
        cx.notify();
        true
    }

    // Nothing of another chat or app stays.
    fn clear(&mut self) {
        self.status = None;
        self.error = None;
        self.open = None;
        self.all = false;
        self.sent = 0;
        self.fixing = None;
        self.finder.found = None;
        self.press();
        self.ask = None;
    }

    // A press takes away why the last one did nothing.
    fn press(&mut self) {
        self.refused = None;
        self.not_back = false;
        self.look = None;
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.clone() else {
            (self.reading, self.again) = (None, None);
            return;
        };
        let (api, app) = (self.api.clone(), self.app.clone());
        // A read that is on its way is dropped, so an older answer never comes over a newer one.
        self.reading = Some(cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.deploy_status(&chat, &app) }).await;
            let _ = this.update(cx, |d, cx| {
                d.reading = None;
                d.took(got);
                d.read_again(cx);
                cx.notify();
            });
        }));
    }

    fn took(&mut self, got: Result<DeployStatus, String>) {
        self.sent = self.sent.saturating_sub(1);
        match got {
            Ok(s) => {
                if s.envs.iter().any(|e| e.running.is_some()) {
                    self.sent = 0;
                }
                self.status = Some(s);
                self.error = None;
            }
            Err(e) => {
                // What it said last stays, unless the folder has no places.
                if no_file(&e).is_some() {
                    self.status = None;
                }
                self.error = Some(e);
            }
        }
        // The deploy file no longer names it.
        if self.status.is_some() && self.place_env().is_none() {
            self.open = None;
        }
    }

    // Reads the page again by itself, sooner while something on it moves.
    fn read_again(&mut self, cx: &mut Context<Self>) {
        let moves = |s: &DeployStatus| s.envs.iter().any(|e| e.running.is_some()) || live::checks_run(s);
        let soon = self.sent > 0 || self.status.as_ref().is_some_and(moves);
        self.again = Some(cx.spawn(async move |this, cx| {
            wake::wait(if soon { SOON } else { LATER }, Scope::Page(Page::Deploy), cx).await;
            let _ = this.update(cx, |d, cx| d.read(cx));
        }));
    }

    fn pick_app(&mut self, app: String, cx: &mut Context<Self>) {
        self.app = app;
        self.clear();
        self.load(cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.press();
        self.load(cx);
    }

    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.take().is_some() {
            cx.notify();
        } else if self.open.is_some() {
            self.close(window, cx);
        } else {
            cx.propagate();
        }
    }

    // One press at a time.
    fn busy(&self) -> bool {
        self.sending || self.sent > 0 || self.look.is_some() || self.fixing.is_some() || self.ask.is_some()
    }

    // Asks the server what would go out, main when `reference` is empty, and then the user.
    fn look(&mut self, env: DeployEnv, reference: String, cx: &mut Context<Self>) {
        if self.moved(cx) {
            return;
        }
        let (Some(s), Some(chat)) = (self.status.as_ref().filter(|_| !self.busy()), self.chat.clone()) else {
            return;
        };
        let (app, seen) = (s.app.clone(), s.head.sha.clone());
        self.press();
        let api = self.api.clone();
        let to = DeployTo {
            env: env.name.clone(),
            reference,
            seen,
        };
        self.look = Some(cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.deploy_version(&chat, &app, &to) })
                .await;
            let _ = this.update(cx, |d, cx| {
                d.look = None;
                match got {
                    Ok(v) => d.ask = Some(Ask::Deploy(env, v)),
                    Err(e) => d.refuse(e, cx),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    // The page shows why, over what is new since it was read.
    fn refuse(&mut self, why: String, cx: &mut Context<Self>) {
        self.refused = Some(why);
        self.read(cx);
    }

    // The question was answered with yes.
    fn send_asked(&mut self, cx: &mut Context<Self>) {
        // The question goes when it was about the project of another chat.
        self.moved(cx);
        if let Some(ask) = self.ask.take() {
            self.send(ask, cx);
        }
        cx.notify();
    }

    fn send(&mut self, ask: Ask, cx: &mut Context<Self>) {
        let app = self.status.as_ref().map(|s| s.app.clone()).filter(|_| !self.sending);
        let (Some(app), Some(chat)) = (app, self.chat.clone()) else {
            return;
        };
        self.press();
        self.sending = true;
        let back = matches!(ask, Ask::Rollback(_));
        let api = self.api.clone();
        let asked = (self.chat.clone(), self.app.clone());
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move {
                    match ask {
                        Ask::Deploy(env, v) => api.deploy_run(&chat, &app, &env.name, &v),
                        Ask::Rollback(env) => {
                            let sha = env.rollback_to.map(|r| r.sha).unwrap_or_default();
                            api.deploy_rollback(&chat, &app, &env.name, &sha)
                        }
                    }
                })
                .await;
            let _ = this.update(cx, |d, cx| {
                d.sending = false;
                cx.notify();
                // The page shows another project by now.
                if (&d.chat, &d.app) != (&asked.0, &asked.1) {
                    return;
                }
                match got {
                    Ok(()) => {
                        d.sent = AFTER_SEND;
                        d.read(cx);
                    }
                    Err(e) if back => {
                        d.not_back = true;
                        let why = e.strip_prefix("Nothing was put back.").unwrap_or(&e).trim().to_owned();
                        d.refuse(format!("Nothing was put back. {why}"), cx);
                    }
                    Err(e) => d.refuse(e, cx),
                }
            });
        })
        .detach();
        cx.notify();
    }

    // A chat that repairs the failed checks, in a folder of its own.
    fn fix(&mut self, cx: &mut Context<Self>) {
        if self.moved(cx) {
            return;
        }
        let app = self.status.as_ref().map(|s| s.app.clone()).filter(|_| !self.busy());
        let (Some(app), Some(chat)) = (app, self.chat.clone()) else {
            return;
        };
        self.press();
        let api = self.api.clone();
        self.fixing = Some(cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.deploy_fix(&chat, &app) }).await;
            let _ = this.update(cx, |d, cx| {
                d.fixing = None;
                match got {
                    Ok(PullChat { cwd, text }) => cx.emit(StartChat {
                        cwd,
                        text,
                        changes: false,
                    }),
                    Err(e) => d.refuse(format!("Could not start the chat: {e}"), cx),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn act(&mut self, act: LiveAct, cx: &mut Context<Self>) {
        let env = self.status.as_ref().and_then(words::live_env).map(|(_, e)| e.clone());
        match (act, env) {
            (LiveAct::Deploy, Some(env)) => self.look(env, String::new(), cx),
            (LiveAct::Fix, _) => self.fix(cx),
            _ => {}
        }
    }

    fn scroll_name(&self) -> &str {
        self.open.as_deref().unwrap_or_default()
    }

    // Which place shows and where it is scrolled to, for Back and Forward.
    pub fn place(&self) -> Spot {
        let name = self.scroll_name();
        let top = self.scroll.at(name);
        match &self.open {
            Some(name) => Spot::new(&[PLACE, name], top),
            None => Spot::new(&[], top),
        }
    }

    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let to = match spot.parts()[..] {
            [PLACE, name] => Some(name.to_owned()),
            _ => None,
        };
        // A place of another project is gone.
        if let (Some(name), Some(s)) = (&to, &self.status)
            && s.envs.iter().all(|e| e.name != *name)
        {
            return false;
        }
        self.show(to, window, cx);
        let name = self.scroll_name().to_owned();
        self.scroll.put(&name, spot.top);
        true
    }

    // What a chat reads of it.
    pub fn page_text(&self) -> PageText {
        let page = PageText::new(NAME);
        let Some(s) = &self.status else { return page };
        let (now, main) = (now_ms(), &s.head.branch);
        let page = page.on(&s.app);
        if let Some(env) = self.place_env() {
            let (title, under) = words::head(env, &s.envs, main, now);
            let page = page.fact("Open place", &title).fact("About it", &under);
            let Some(f) = &env.failed else { return page };
            let (failed, why) = words::failed(env, f, &s.envs, main, now);
            return page.fact("Newest deploy", format!("{failed}. {why}"));
        }
        let page = match words::live_env(s) {
            Some((live, env)) => page
                .fact("Now", env.running.as_ref().map_or(&live.title, |r| &r.title))
                .fact("Checks", &live.checks.text)
                .list("Not out yet", env.changes.iter().map(|k| k.title.clone())),
            None => page,
        };
        let row = |e: &DeployEnv| format!("{}: {}", e.place, words::runs(e, &s.envs, main, now));
        page.list("Places", s.envs.iter().map(row))
    }

    pub fn bridge_state(&self) -> Value {
        let s = self.status.as_ref();
        json!({
            "app": s.map(|s| &s.app),
            "envs": s.map(|s| s.envs.iter().map(|e| &e.name).collect::<Vec<_>>()),
            "place": self.open,
            "asking": self.ask.is_some(),
            "sending": self.sending || self.sent > 0,
            "running": s.map(|s| s.envs.iter().filter(|e| e.running.is_some()).map(|e| &e.name).collect::<Vec<_>>()),
            "refused": self.refused,
            "loading": s.is_none() && self.error.is_none(),
            "error": self.error,
        })
    }

    fn question(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let (title, text, act, careful) = match self.ask.as_ref()? {
            Ask::Deploy(_, v) => (v.question.clone(), v.detail.clone(), v.action.clone(), v.careful),
            Ask::Rollback(env) => {
                let now = now_ms();
                let text = [Some(words::leaving(env)), left_out(env, now)];
                let title = format!("{} on {}?", put_back(env, now)?, env.words);
                let text = text.into_iter().flatten().collect::<Vec<_>>().join("\n\n");
                (title, text, "Put it back".to_owned(), true)
            }
        };
        let ask = dialog::dialog(
            "dp-ask",
            title,
            text,
            act,
            cx.listener(|d, _, _, cx| d.send_asked(cx)),
            cx.listener(|d, _, _, cx| {
                d.ask = None;
                cx.notify();
            }),
        )
        .careful();
        Some(if careful { ask.for_good() } else { ask })
    }

    fn service_entry(s: &DeployStatus) -> Entry {
        let url = s.service_url.clone();
        Entry::new("Open the deploy service", "link-external", move |_, cx| {
            cx.open_url(&url)
        })
    }

    // Where the page is, its menu and what can be done now.
    fn head(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let path = Breadcrumbs::new("dp-path");
        let project = self.project(cx);
        let path = if project.is_empty() {
            path
        } else {
            path.step(project, on(cx, |_, _, cx| cx.emit(ShowFiles)))
        };
        let (path, entries, buttons) = match (self.status.clone(), self.place_env().cloned()) {
            (Some(s), Some(env)) => (
                path.step(NAME, on(cx, |d, window, cx| d.close(window, cx)))
                    .here(env.place.clone()),
                self.place_menu(&env),
                self.place_buttons(&s, &env, cx),
            ),
            (Some(s), None) => (path.here(NAME), self.live_menu(cx), self.live_buttons(&s, cx)),
            (None, _) => (path.here(NAME), self.live_menu(cx), vec![]),
        };
        page_head(c)
            .child(kit::icon("folder", tokens::ICON, c.fg_muted).flex_none())
            .child(div().min_w_0().child(path))
            .child(menu::more("dp-more", entries))
            .child(div().flex_1())
            .children(buttons)
    }

    fn project(&self, cx: &App) -> String {
        let store = self.store.read(cx);
        let row = store.chats.rows().find(|r| Some(&r.id) == self.chat.as_ref());
        let cwd = row.map(|r| r.cwd.clone()).unwrap_or_default();
        cwd.trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    // One pill for each app of the project, when there are several.
    fn apps(&self, cx: &Context<Self>) -> Option<Div> {
        let s = self
            .status
            .as_ref()
            .filter(|s| s.apps.len() > 1 && self.open.is_none())?;
        let (me, apps) = (cx.weak_entity(), s.apps.clone());
        let at = apps.iter().position(|a| *a == s.app);
        let tabs = Choices::pills("dp-apps", "Apps", apps.clone(), at).on_pick(move |i, _, cx| {
            let _ = me.update(cx, |d, cx| d.pick_app(apps[*i].clone(), cx));
        });
        Some(bar_row().child(tabs))
    }

    // Why the last press did nothing, and what is wrong with what the page shows.
    fn lines(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<Div> {
        let refused = self.refused.clone().map(|e| {
            let again = self.not_back.then(|| {
                pane::button("dp-back-again", "Retry", cx, |d: &mut Self, _, cx| {
                    d.press();
                    d.ask_back(cx);
                })
            });
            pane::failed(e, again, c)
        });
        let old = self.status.as_ref().and_then(|s| {
            let read = s.as_of.as_deref().map(|at| words::as_of(at, now_ms()));
            read.or_else(|| self.error.clone())
        });
        let old = old.map(|text| {
            let retry = pane::button("dp-retry", "Retry", cx, |d: &mut Self, _, cx| d.refresh(cx));
            pane::failed(text, [retry.disabled(self.reading.is_some())], c)
        });
        refused.into_iter().chain(old).collect()
    }

    // The page without a status: it is on its way, could not be read, or the project has no deploy file.
    fn none_el(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let Some(e) = &self.error else {
            return div()
                .p(tokens::SPACE_24)
                .child(kit::loading("dp-loading", 5))
                .into_any_element();
        };
        if let Some(repo) = no_file(e) {
            let write = Self::ask_button("dp-setup", "Let the agent write it", setup_prompt(repo), cx);
            let text = "A small file says how this project goes out. A session can write it.";
            return nothing("Not set up yet", text, Some(write.into_any_element()), c).into_any_element();
        }
        let retry = pane::button("dp-retry", "Retry", cx, |d: &mut Self, _, cx| d.refresh(cx));
        let text = format!("{}.", e.trim_end_matches('.'));
        pane::failed(crate::theme::reason(cx, text), [retry], c).into_any_element()
    }
}

// The project of a refusal that says it has no deploy file.
fn no_file(e: &str) -> Option<&str> {
    e.split_once(" has no deploy app").map(|(repo, _)| repo)
}

// The large title of what is so now, over one line.
fn title_el(title: impl Into<SharedString>, under: String, c: &Colors) -> AnyElement {
    let line = (!under.is_empty()).then(|| {
        div()
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING)
            .text_color(c.fg_muted)
            .child(under)
    });
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_4)
        .child(kit::item_title(title, c))
        .children(line)
        .into_any_element()
}

impl Render for Deploy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let body = match self.status.clone() {
            None => self.none_el(&c, cx),
            Some(s) => match self.place_env().cloned() {
                Some(env) => self.place_el(&s, &env, &c, cx),
                None => self.live_el(&s, &c, cx),
            },
        };
        let head = self.head(&c, cx);
        let (apps, lines) = (self.apps(cx), self.lines(&c, cx));
        let scroll = self.scroll.show(self.scroll_name(), self.status.is_some());
        let body = div()
            .id("deploy-scroll")
            .size_full()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(scroll)
            .child(body);
        keys::over(div().id("deploy-page"), CONTEXT, Some(scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::cancel))
            .flex()
            .flex_col()
            .size_full()
            .child(head)
            .children(lines)
            .children(apps)
            .child(div().flex_1().min_h_0().child(body))
            .children(self.question(cx))
    }
}
