// The window's content: the `Shell` of the Mac in use. Picking another Mac puts a new one in its place, since every view
// holds its Mac's address, with what was typed saved first as on a quit.
use std::path::PathBuf;

use gpui_kit::*;

use super::Shell;
use super::quick::QuickEntry;
use crate::hub::home::OpenElsewhere;
use crate::net::{Api, server_of};
use crate::settings::UseMac;
use crate::settings::prefs::Prefs;
use crate::store::Store;

pub struct Root {
    pub shell: Entity<Shell>,
    dir: PathBuf,
    _picked: [Subscription; 3],
}

impl Root {
    pub fn new(quick: QuickEntry, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shell = Self::open(quick, "", dir.clone(), window, cx);
        Self {
            _picked: Self::follow(&shell, window, cx),
            shell,
            dir,
        }
    }

    fn open(quick: QuickEntry, chat: &str, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Entity<Shell> {
        let store = Store::connect(Api::new(server_of(&Prefs::of(cx).mac)), chat, cx);
        cx.new(|cx| Shell::new(store, quick, dir, window, cx))
    }

    fn follow(shell: &Entity<Shell>, window: &mut Window, cx: &mut Context<Self>) -> [Subscription; 3] {
        let (settings, home) = (shell.read(cx).settings.clone(), shell.read(cx).home.clone());
        let board = shell.read(cx).board.clone();
        [
            cx.subscribe_in(&settings, window, |r, _, _: &UseMac, window, cx| r.switch(window, cx)),
            cx.subscribe_in(&home, window, |r, _, chat: &OpenElsewhere, window, cx| {
                r.visit(chat, window, cx)
            }),
            cx.subscribe_in(&board, window, |r, _, chat: &OpenElsewhere, window, cx| {
                r.visit(chat, window, cx)
            }),
        ]
    }

    // A chat of another Mac: that Mac comes in the window first.
    fn visit(&mut self, chat: &OpenElsewhere, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.shell.read(cx).settings.clone();
        settings.update(cx, |s, cx| s.use_mac(&chat.mac, window, cx));
        let (id, run) = (chat.chat.clone(), chat.run.clone());
        cx.defer_in(window, move |r, _, cx| {
            let sidebar = r.shell.read(cx).sidebar.clone();
            if !run.is_empty() {
                r.shell
                    .read(cx)
                    .transcript
                    .clone()
                    .update(cx, |t, cx| t.open_build(&id, &run, cx));
            }
            sidebar.update(cx, |b, cx| b.open_chat(&id, cx));
        });
    }

    fn switch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (quick, side, from, back) = self.shell.update(cx, |s, cx| {
            s.close_overlay(window, cx);
            s.save_typed(cx);
            s.send_held(cx);
            let from = s.leaving(cx);
            let back = std::mem::take(&mut s.returns).then(|| s.now_on.take()).flatten();
            (std::mem::take(&mut s.quick), s.sidebar.read(cx).shown, from, back)
        });
        let chat = back.as_ref().map_or("", |b| b.chat.as_str());
        self.shell = Self::open(quick, chat, self.dir.clone(), window, cx);
        self._picked = Self::follow(&self.shell, window, cx);
        self.shell.update(cx, |s, cx| {
            s.sidebar.update(cx, |b, _| b.shown = side);
            match back {
                Some(first) => s.come_back(first, window, cx),
                None => s.arrive(from, window, cx),
            }
        });
        cx.notify();
    }
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.shell.clone()
    }
}
