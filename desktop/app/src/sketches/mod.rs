// Sketches: the open chat's mockups (`.mekk/sketches`). The list by day with a search, and a sketch with its states, its width
// and light or dark (`view.rs`). An HTML sketch itself is HTML, so the
// guarded `design::preview` shows it; it is hidden whenever the page or the sketch is not shown. A `.sketch.json` is a
// description of a screen, which the page draws itself with the parts of the design system; one for the phone shows as the
// pictures the server has of it.
pub mod rules;
mod view;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};
use sketch::{For, Screen};

use crate::design::preview::{Doc, Preview};
use crate::net::Api;
use crate::net::SketchFile;
use crate::page_text::PageText;
use crate::shell::history::{Spot, Top};
use crate::store::{Changed, Store};
use crate::theme::Theme;
use rules::{LIVE, sketch_problem, sketch_rename, sketch_title, state_slug};

actions!(sketches, [Back, NewSketch]);

// Asks the session about a sketch, or shows its file.
pub enum Lead {
    Ask(String),
    File(String),
    Files,
}

impl EventEmitter<Lead> for Sketches {}

const CONTEXT: &str = "Sketches";

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Back, Some(CONTEXT))]);
}

enum Read {
    Problem(&'static str),
    Page(String),
    // A described one, with the page of its pictures when it is for the phone.
    Screen(Box<Screen>, Option<String>),
}

fn read(api: &Api, chat: &str, path: &str) -> Result<Read, String> {
    let f = api.read_file(chat, path).map_err(|e| e.to_string())?;
    if let Some(problem) = sketch_problem(f.content.encode_utf16().count(), f.mtime, f.binary) {
        return Ok(Read::Problem(problem));
    }
    if !path.ends_with(LIVE) {
        return Ok(Read::Page(f.content));
    }
    let screen = Screen::read(&f.content)?;
    let html = match screen.app {
        For::Phone => Some(api.sketch_page(chat, path).map_err(|e| e.to_string())?),
        For::Desktop => None,
    };
    Ok(Read::Screen(Box::new(screen), html))
}

// Asks the shell to go back to the place before the open sketch.
pub struct StepBack;

impl EventEmitter<StepBack> for Sketches {}

pub struct Sketches {
    api: Api,
    store: Entity<Store>,
    pub focus: FocusHandle,
    list: Option<Vec<SketchFile>>,
    error: Option<String>,
    pub query: Entity<InputState>,
    rename: Entity<InputState>,
    open: Option<SketchFile>,
    device: &'static str,
    theme: &'static str,
    html: Option<String>,
    // A described sketch and which of its states shows.
    screen: Option<Screen>,
    state: usize,
    problem: Option<&'static str>,
    // The reason of a "failed" one.
    why: String,
    preview: Entity<Preview>,
    renaming: Option<String>,
    // The sketch the question before a delete is about.
    deleting: Option<String>,
    folded: Vec<&'static str>,
    // The field of the search shows.
    searching: bool,
    // The one that was deleted last, for Undo.
    gone: Option<String>,
    // The menu of an open sketch shows, which the page of an HTML one would cover.
    menu: bool,
    note: Option<String>,
    shown: bool,
    chat: String,
    scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl Sketches {
    pub fn new(api: Api, store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search sketches..."));
        let rename = cx.new(|cx| InputState::new(window, cx).placeholder("Sketch name"));
        let subs = vec![
            cx.subscribe(&query, |_, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&rename, window, |s, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    s.do_rename(window, cx);
                }
            }),
            // Another chat has other sketches: the list reloads and an open sketch closes.
            cx.subscribe_in(&store, window, |s, store, _: &Changed, window, cx| {
                let chat = store.read(cx).chat_id().to_owned();
                if s.shown && chat != s.chat {
                    s.gone = None;
                    s.close(window, cx);
                    s.load(cx);
                }
            }),
        ];
        Self {
            api,
            store,
            focus: cx.focus_handle(),
            list: None,
            error: None,
            query,
            rename,
            open: None,
            device: "desktop",
            theme: "light",
            html: None,
            screen: None,
            state: 0,
            problem: None,
            why: String::new(),
            preview: cx.new(|_| Preview::default()),
            renaming: None,
            deleting: None,
            folded: vec![],
            searching: false,
            gone: None,
            menu: false,
            note: None,
            shown: false,
            chat: String::new(),
            scroll: ScrollHandle::new(),
            _subs: subs,
        }
    }

    // The page shows (`on`) or another page does; the preview follows.
    pub fn set_shown(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.shown, on) == on {
            return;
        }
        if on {
            if self.open.is_none() {
                self.theme = if Theme::of(cx).dark { "dark" } else { "light" };
            }
            self.load(cx);
        }
        self.sync_preview(window, cx);
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let chat = self.store.read(cx).chat_id().to_owned();
        self.chat.clone_from(&chat);
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.sketches(&chat) }).await;
            let _ = this.update(cx, |s, cx| {
                match got {
                    Ok(list) => {
                        s.list = Some(list);
                        s.error = None;
                    }
                    Err(e) => s.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // Shows the sketch a chat opened, also one the list does not have.
    pub fn open_path(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The list, the chat to read from and the theme are the ones of now.
        if self.shown {
            self.load(cx);
        } else {
            self.set_shown(true, window, cx);
        }
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        let file = SketchFile {
            name,
            path: path.to_owned(),
            mtime: 0.,
        };
        self.open_sketch(file, window, cx);
    }

    fn open_sketch(&mut self, file: SketchFile, window: &mut Window, cx: &mut Context<Self>) {
        self.open = Some(file.clone());
        self.html = None;
        self.screen = None;
        self.state = 0;
        self.problem = None;
        self.sync_preview(window, cx);
        let (api, chat, path) = (self.api.clone(), self.chat.clone(), file.path.clone());
        cx.spawn_in(window, async move |this, cx| {
            let got = cx.background_spawn(async move { read(&api, &chat, &path) }).await;
            let _ = this.update_in(cx, |s, window, cx| {
                if s.open.as_ref().is_none_or(|o| o.path != file.path) {
                    return;
                }
                match got {
                    Ok(Read::Problem(p)) => s.problem = Some(p),
                    Ok(Read::Page(html)) => s.html = Some(html),
                    Ok(Read::Screen(screen, html)) => {
                        s.screen = Some(*screen);
                        s.html = html;
                    }
                    Err(e) => {
                        s.problem = Some("failed");
                        s.why = e;
                    }
                }
                s.sync_preview(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = None;
        self.html = None;
        self.screen = None;
        self.sync_preview(window, cx);
        cx.notify();
    }

    // Loads the shown sketch into the preview, or hides it.
    fn sync_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        // Only one for the phone has both: its pictures are the page.
        let device = if self.screen.is_some() { "phone" } else { self.device };
        let state = self
            .screen
            .as_ref()
            .and_then(|s| s.states().get(self.state).map(|name| state_slug(name)));
        let html = self
            .html
            .as_deref()
            .filter(|_| self.shown && self.open.is_some() && self.problem.is_none())
            // It would cover what is asked over it.
            .filter(|_| !self.menu && self.renaming.is_none() && self.deleting.is_none());
        let loaded = self.preview.update(cx, |p, cx| {
            p.device = device;
            let Some(html) = html else {
                p.hide(cx);
                return Ok(());
            };
            let doc = Doc {
                html,
                theme,
                state: state.as_deref(),
            };
            p.load(&doc, window, cx)
        });
        if let Err(e) = loaded {
            eprintln!("sketch preview: {e}");
            self.problem = Some("failed");
            self.why = e.to_string();
        }
        cx.notify();
    }

    fn start_rename(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.deleting = None;
        self.note = None;
        self.rename
            .update(cx, |i, cx| i.set_value(sketch_title(&name).to_string(), window, cx));
        self.rename.read(cx).focus_handle(cx).focus(window, cx);
        self.renaming = Some(name);
        self.sync_preview(window, cx);
    }

    // Nothing is asked over the page any more.
    fn answered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.renaming = None;
        self.deleting = None;
        self.sync_preview(window, cx);
        self.focus.focus(window, cx);
    }

    fn do_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.renaming.clone() else {
            return;
        };
        let to = self.rename.read(cx).value().to_string();
        let Some(file) = sketch_rename(&to, &name) else {
            self.note = Some("Not a valid sketch name".to_string());
            cx.notify();
            return;
        };
        self.note = None;
        if file == name {
            return self.answered(window, cx);
        }
        let (api, chat) = (self.api.clone(), self.chat.clone());
        // The field stays until the server took the name.
        let old = name.clone();
        self.run(
            move || api.rename_sketch(&chat, &name, &to),
            "Not renamed",
            window,
            cx,
            move |s, window, cx| {
                if let Some(open) = s.open.as_mut().filter(|f| f.name == old) {
                    open.path = open.path.replace(&old, &file);
                    open.name = file;
                }
                s.answered(window, cx);
            },
        );
    }

    fn do_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.deleting.clone() else {
            return;
        };
        self.answered(window, cx);
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let gone = name.clone();
        self.run(
            move || api.delete_sketch(&chat, &name),
            "Not deleted",
            window,
            cx,
            move |s, window, cx| {
                if s.open.as_ref().is_some_and(|f| f.name == gone) {
                    s.close(window, cx);
                }
                s.gone = Some(gone);
            },
        );
    }

    fn undo_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.gone.take() else { return };
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let run = move || api.restore_sketch(&chat, &name);
        self.run(run, "Not brought back", window, cx, |_, _, _| {});
    }

    fn run(
        &mut self,
        call: impl FnOnce() -> Result<(), String> + Send + 'static,
        fail: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let got = cx.background_spawn(async move { call() }).await;
            let _ = this.update_in(cx, |s, window, cx| {
                match got {
                    Ok(()) => {
                        s.note = None;
                        done(s, window, cx);
                        s.load(cx);
                    }
                    Err(e) => s.note = Some(format!("{fail}: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.searching && self.open.is_none() {
            self.end_search(window, cx);
        } else if self.open.is_some() {
            cx.emit(StepBack);
        }
    }

    // What shows, for Back and Forward.
    pub fn place(&self) -> Spot {
        match &self.open {
            Some(f) => Spot::new(&["sketch", &f.path], Top::default()),
            None => Spot::new(&[], Top::of(&self.scroll)),
        }
    }

    // Shows that again; false when it is gone.
    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match spot.parts().as_slice() {
            [] => {
                if self.open.is_some() {
                    self.close(window, cx);
                }
                spot.top.put(&self.scroll);
            }
            ["sketch", path] => {
                if self.open.as_ref().is_some_and(|f| f.path == *path) {
                    return true;
                }
                let file = self.list.iter().flatten().find(|f| f.path == *path);
                let Some(file) = file.cloned() else {
                    return false;
                };
                self.open_sketch(file, window, cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    // What a chat reads of it.
    pub fn page_text(&self, cx: &App) -> PageText {
        let page = PageText::new("Sketches");
        match &self.open {
            Some(f) => page.on(&f.name).fact("Open sketch", &f.path),
            None => page
                .fact("Search", self.query.read(cx).value())
                .list("Sketches", self.list.iter().flatten().map(|f| f.path.clone())),
        }
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        json!({
            "sketches": self.list.as_ref().map(|l| l.iter().map(|f| &f.name).collect::<Vec<_>>()),
            "query": self.query.read(cx).value().to_string(),
            "open": self.open.as_ref().map(|f| &f.name),
            "device": self.device,
            "theme": self.theme,
            "loaded": self.html.is_some() || self.screen.is_some(),
            "states": self.screen.as_ref().map(Screen::states),
            "state": self.state,
            "problem": self.problem,
            "zoom": self.preview.read(cx).zoom(),
            "page": self.preview.read(cx).probe(cx),
            "renaming": self.renaming,
            "deleting": self.deleting,
            "error": self.error,
            "note": self.note,
        })
    }
}
