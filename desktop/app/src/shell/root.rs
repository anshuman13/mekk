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

#[cfg(test)]
mod tests {
    use gpui_kit::{TestAppContext, VisualTestContext, WindowAppearance};
    use serde_json::json;

    use super::super::open_file_tests::{go, say};
    use super::{Prefs, QuickEntry, Root};
    use crate::settings::prefs;
    use crate::shell::{FocusComposer, wake};
    use crate::sidebar::Page;
    use crate::theme::Theme;

    #[gpui_kit::test]
    fn another_mac_takes_the_window_and_the_old_one_is_let_go(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        let dir = std::env::temp_dir().join(format!("agentview-root-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_global(crate::held::Unsaved::open(&dir));
            prefs::apply(Prefs::load(&dir), cx);
            Theme::follow(WindowAppearance::Dark, cx);
            wake::stand(true, true, cx);
        });
        let at = dir.clone();
        let (root, cx) = cx.add_window_view(|window, cx| Root::new(QuickEntry::default(), at, window, cx));
        let state = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                let shell = root.read(cx).shell.clone();
                let s = shell.read(cx).state(window, cx);
                json!([s["page"], s["settings"]["server"], s["composer"]])
            })
        };
        let first = root.read_with(cx, |r, _| r.shell.clone());
        first.update_in(cx, |s, window, cx| s.focus_composer(&FocusComposer, window, cx));
        cx.simulate_input("half a thought");
        go(&first, Page::Settings, cx);
        let (old, store) = first.read_with(cx, |s, _| (first.downgrade(), s.store.downgrade()));
        let settings = first.read_with(cx, |s, _| s.settings.clone());
        drop(first);
        settings.update_in(cx, |s, window, cx| s.use_mac("http://0.0.0.0:9", window, cx));
        drop(settings);
        cx.run_until_parked();
        assert_eq!(state(cx), json!(["settings", "http://0.0.0.0:9", "half a thought"]));
        assert_eq!(Prefs::load(&dir).mac, "http://0.0.0.0:9");
        assert!(old.upgrade().is_none(), "the old window content still runs");
        assert!(store.upgrade().is_none(), "the old Mac's stream is still open");

        // The way back leads to the page of the first Mac, and an open chat to the chats of the other.
        assert!(cx.debug_bounds("now-on").is_some());
        let shell = |cx: &mut VisualTestContext| root.read_with(cx, |r, _| r.shell.clone());
        shell(cx).update_in(cx, |s, window, cx| s.back_to_first(window, cx));
        cx.run_until_parked();
        assert_eq!(state(cx)[0], "settings");
        assert_eq!(Prefs::load(&dir).mac, "");
        assert!(cx.debug_bounds("now-on").is_none());

        // The first Mac is still away on the way back: its chat, request, list and text show all the same.
        let store = shell(cx).read_with(cx, |s, _| s.store.clone());
        store.update(cx, |s, _| s.unplug());
        drop(store);
        go(&shell(cx), Page::Chat, cx);
        for msg in [
            json!({ "type": "init", "seq": 1, "state": {
                "session": { "id": "c1", "sessionId": "s1" }, "status": "", "pending": [],
                "events": [{ "id": "e1", "kind": "user", "text": "Let customers book on Saturdays too", "at": 1 }],
            } }),
            json!({ "type": "pending", "request": {
                "kind": "permission", "id": "p1", "toolName": "Bash", "title": "Run a command",
                "input": { "command": "ls" }, "canAlwaysAllow": true,
            } }),
        ] {
            say(&shell(cx), &msg, cx);
        }
        let saved = json!([{ "sessionId": "s1", "title": "Online booking", "cwd": "/repo", "lastModified": 1 }]);
        shell(cx).update_in(cx, |s, window, cx| {
            let saved = serde_json::from_value(saved).unwrap();
            s.sidebar.update(cx, |b, cx| b.answer(saved, cx));
            s.focus_composer(&FocusComposer, window, cx);
        });
        cx.simulate_input("More of ");
        let shows = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                let shell = root.read(cx).shell.clone();
                let s = shell.read(cx);
                let chats = &s.store.read(cx).chats;
                let chat = json!([chats.session.id, chats.events.len(), chats.pending.len(), chats.settled]);
                let list = s.sidebar.read(cx).bridge_state(cx)["saved"][0]["title"].clone();
                json!([s.state(window, cx)["page"], chat, list, s.state(window, cx)["composer"]])
            })
        };
        let left = shows(cx);
        assert_eq!(
            left,
            json!(["chat", ["c1", 1, 1, true], "Online booking", "More of half a thought"])
        );
        for page in [Page::Chat, Page::Settings] {
            go(&shell(cx), page, cx);
            let settings = shell(cx).read_with(cx, |s, _| s.settings.clone());
            settings.update_in(cx, |s, window, cx| s.use_mac("http://0.0.0.0:9", window, cx));
            drop(settings);
            cx.run_until_parked();
            assert_eq!(shows(cx)[1], json!(["", 0, 0, false]), "the other Mac has the chat too");
            shell(cx).update_in(cx, |s, window, cx| s.back_to_first(window, cx));
            cx.run_until_parked();
            let back = shows(cx);
            assert_eq!((&back[0], &back[1]), (&json!(page.name()), &left[1]));
            assert_eq!((&back[2], &back[3]), (&left[2], &left[3]));
        }
        go(&shell(cx), Page::Chat, cx);
        // A message without an answer goes back in the box, so it is not on its way in the chat as well.
        let store = shell(cx).read_with(cx, |s, _| s.store.clone());
        store.update(cx, |s, _| s.chats.send("m1", "Close at 13", false, 2));
        drop(store);
        assert_eq!(shows(cx)[1][1], 2);
        let settings = shell(cx).read_with(cx, |s, _| s.settings.clone());
        settings.update_in(cx, |s, window, cx| s.use_mac("http://0.0.0.0:9", window, cx));
        drop(settings);
        cx.run_until_parked();
        assert_eq!(state(cx)[0], "all-chats");
        shell(cx).update_in(cx, |s, window, cx| s.back_to_first(window, cx));
        cx.run_until_parked();
        assert_eq!(shows(cx)[1], left[1]);
        let settings = shell(cx).read_with(cx, |s, _| s.settings.clone());
        settings.update_in(cx, |s, window, cx| s.use_mac("http://0.0.0.0:9", window, cx));
        drop(settings);
        cx.run_until_parked();
        go(&shell(cx), Page::Travel, cx);
        assert!(cx.debug_bounds("now-on").is_none(), "it goes with the next page");
    }
}
