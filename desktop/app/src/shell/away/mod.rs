// What does not answer now, and the one line over every page that says it: the Mac in use, or Mordin's on the pages with
// Mordin's rows. The shell sets it, and every view reads it.
mod now_on;
mod page;
pub mod words;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Global, Role, Task, Window, div};
pub(super) use now_on::NowOn;
use tilework_gpui::{Banner, Button, Tone};

use super::{Shell, ShowAway, TryNow};
use crate::chat::above;
use crate::net::unreached;
use crate::settings::prefs::{self, Prefs};
use crate::sidebar::Page;
use crate::store::AWAY_AFTER;
use crate::theme::{Colors, kit, tokens};
use crate::time::now_ms;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum Away {
    #[default]
    No,
    // Each with the name of the Mac.
    Mac(String),
    Mordin(String),
}

impl Global for Away {}

pub fn now(cx: &App) -> Away {
    cx.try_global::<Away>().cloned().unwrap_or_default()
}

// The Mac in use does not answer.
pub fn is(cx: &App) -> bool {
    matches!(cx.try_global(), Some(Away::Mac(_)))
}

// Why you can't answer a request now, None when you can.
pub fn answer_wait(cx: &App) -> Option<String> {
    match cx.try_global()? {
        Away::Mac(mac) => Some(words::answer_line(mac)),
        _ => None,
    }
}

// The same for an answer that goes to Mordin.
pub fn mordin_wait(cx: &App) -> Option<String> {
    match cx.try_global()? {
        Away::Mac(mac) | Away::Mordin(mac) => Some(words::answer_line(mac)),
        Away::No => None,
    }
}

// Whether Mordin's Mac is away while the Mac in use answers, which gets its own seconds before it is said.
#[derive(Default)]
pub(super) struct Mordins {
    gone: Option<Task<()>>,
    away: bool,
}

impl Page {
    // It shows Mordin's rows, so his Mac counts too.
    fn is_mordins(self) -> bool {
        matches!(
            self,
            Page::Home
                | Page::Tasks
                | Page::Meetings
                | Page::Wiki
                | Page::Memory
                | Page::Board
                | Page::Projects
                | Page::Jobs
                | Page::HubSearch
                | Page::Summary
        )
    }
}

impl Shell {
    // After the link or the sync changed.
    pub(super) fn follow_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (linked, off) = {
            let store = self.store.read(cx);
            (store.linked, store.away)
        };
        let gone = linked && self.unsynced.as_deref().is_some_and(unreached);
        if !gone {
            self.mordins = Mordins::default();
        } else if self.mordins.gone.is_none() {
            self.mordins.gone = Some(Self::watch_mordin(window, cx));
        }
        let was = now(cx);
        let is = if off {
            Away::Mac(self.settings.read(cx).mac_name(cx))
        } else if self.mordins.away {
            Away::Mordin(self.home.read(cx).mac().to_owned())
        } else {
            Away::No
        };
        if was == is {
            return;
        }
        if matches!(is, Away::Mac(_)) {
            self.keep_seen(cx);
        }
        cx.set_global(is);
        // Every view that shows it draws again.
        window.refresh();
        if self.page == Page::Away && !self.travel(true, window, cx) {
            self.sidebar.update(cx, |b, cx| b.open_page(Page::Chat, cx));
        }
        if matches!(was, Away::Mac(_)) && linked {
            self.hub.update(cx, |h, cx| h.sync(cx));
            self.load_again(window, cx);
        }
    }

    fn watch_mordin(window: &Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(AWAY_AFTER).await;
            let _ = this.update_in(cx, |s, window, cx| {
                s.mordins.away = true;
                s.follow_link(window, cx);
            });
        })
    }

    // What could not load while the Mac was away. The chat reads its own again.
    fn load_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_page(window, cx);
        self.sidebar.update(cx, |s, cx| s.load_saved(cx));
        match self.page {
            Page::Memory => self.memory.update(cx, |p, cx| p.load(cx)),
            Page::Sketches => self.sketches.update(cx, |p, cx| p.load(cx)),
            Page::Review | Page::Files | Page::Search | Page::Changes | Page::Terminal => {
                let work = self.workspace.read(cx);
                let (files, changes) = (work.explorer.clone(), work.changes.clone());
                files.update(cx, |p, cx| p.refresh(cx));
                changes.update(cx, |p, cx| p.refresh(cx));
            }
            _ => {}
        }
    }

    // When the Mac in use last sent anything, also in an earlier run of the app.
    pub(super) fn seen_at(&self, cx: &App) -> Option<i64> {
        let store = self.store.read(cx);
        store.seen_at().max(Prefs::of(cx).seen(store.api().base()))
    }

    pub(super) fn keep_seen(&self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let Some(at) = store.seen_at() else { return };
        let (base, name) = (store.api().base().to_owned(), self.settings.read(cx).mac_name(cx));
        let mut prefs = Prefs::of(cx).clone();
        prefs.saw(&base, &name, at);
        prefs.save(&self.dir);
        prefs::apply(prefs, cx);
    }

    pub(super) fn show_away(&mut self, _: &ShowAway, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |b, cx| b.open_page(Page::Away, cx));
    }

    pub(super) fn try_now(&mut self, _: &TryNow, _: &mut Window, cx: &mut Context<Self>) {
        self.look_again(cx);
    }

    pub(super) fn look_again(&self, cx: &mut Context<Self>) {
        self.store.read(cx).retry();
        self.hub.update(cx, |h, cx| h.sync(cx));
    }

    // Over the page and the chat beside it. The page of what is wrong says it itself.
    pub(super) fn line_el(&self, cx: &mut Context<Self>) -> Option<Div> {
        // An open session says it over its box.
        let session = self.page == Page::Chat && self.store.read(cx).fresh().is_none() && is(cx);
        if self.page == Page::Away || session {
            return None;
        }
        self.away_el(cx).or_else(|| self.now_on_el(cx))
    }

    fn away_el(&self, cx: &mut Context<Self>) -> Option<Div> {
        let mordins = self.page.is_mordins();
        let synced = self.hub.read(cx).synced_at;
        let (mac, seen) = match now(cx) {
            Away::Mac(mac) => (mac, if mordins { synced } else { self.seen_at(cx) }),
            Away::Mordin(mac) if mordins => (mac, synced),
            _ => return None,
        };
        let retry = cx.listener(|s, _, _, cx| {
            // The line under it opens the page.
            cx.stop_propagation();
            s.look_again(cx);
        });
        let open = cx.listener(|s, _, _, cx| s.sidebar.update(cx, |b, cx| b.open_page(Page::Away, cx)));
        let text = words::away_line(&mac, seen, now_ms());
        let banner =
            Banner::new("away", Tone::Warn, text.clone()).button(Button::new("away-retry", "Retry").on_click(retry));
        let opens = div()
            .id("away-open")
            .role(Role::Button)
            .aria_label(text)
            .tab_index(0)
            .cursor_pointer()
            .on_click(open)
            .child(banner);
        Some(line("away").child(opens))
    }
}

// Over the box of the open session. A press on the words opens the page of what is wrong.
pub fn line_over_box(c: &Colors, cx: &App) -> Option<Div> {
    let Away::Mac(mac) = now(cx) else { return None };
    let says = above::says(format!("{mac} does not answer. Trying again"), c);
    let opens = div()
        .id("away-open")
        .debug_selector(|| "away".into())
        .cursor_pointer()
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowAway), cx))
        .child(
            says.child(
                kit::button("away-retry", "Try now", c)
                    .debug_selector(|| "away-retry".into())
                    .on_click(|_, window, cx| {
                        cx.stop_propagation();
                        window.dispatch_action(Box::new(TryNow), cx);
                    }),
            ),
        );
    Some(above::over_box(opens))
}

// The place of a line over the page.
fn line(name: &'static str) -> Div {
    div()
        .debug_selector(|| name.into())
        .flex_none()
        .px(tokens::SPACE_16)
        .pt(tokens::SPACE_8)
}
