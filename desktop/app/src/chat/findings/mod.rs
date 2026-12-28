// What the chat's last review found, one at a time and the most serious first, in the place of the conversation, which
// stands at the right. All findings lists those that wait.
pub mod rules;
mod view;

pub use view::over_box;

use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use serde_json::{Value, json};

use rules::{key, next};

use crate::net::NetResult;
use crate::protocol::{Finding, ReviewFindings};
use crate::store::{Changed, Found, Store};

// How long "Finding left as it is" shows.
const UNDO_FOR: Duration = Duration::from_secs(8);

// The one that was left last, for Undo.
struct Left {
    target: String,
    key: String,
    _leaves: Task<()>,
}

pub struct Findings {
    store: Entity<Store>,
    chat: String,
    review: Option<ReviewFindings>,
    read: Option<Task<()>>,
    not_read: bool,
    open: bool,
    list: bool,
    // The search over the list shows.
    seeks: bool,
    // The weights whose findings are folded in the list.
    folded: Vec<&'static str>,
    // The key of the one on the page. None is the first that waits.
    at: Option<String>,
    // An answer is on its way to the server.
    going: Option<Task<()>>,
    failed: Option<String>,
    left: Option<Left>,
    field: Entity<InputState>,
    keys: FocusHandle,
    scroll: ScrollHandle,
    _subs: [Subscription; 3],
}

impl Findings {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Search the findings"));
        let subs = [
            cx.subscribe(&store, |w: &mut Self, _, changed: &Changed, cx| {
                if changed.chat() || changed.link {
                    // A server that just started may have refused the first time.
                    w.follow(changed.link || changed.all && w.not_read, cx);
                }
            }),
            cx.subscribe(&store, |w: &mut Self, _, found: &Found, cx| w.took(found.0.clone(), cx)),
            cx.subscribe(&field, |_, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            store,
            chat: String::new(),
            review: None,
            read: None,
            not_read: false,
            open: false,
            list: false,
            seeks: false,
            folded: Vec::new(),
            at: None,
            going: None,
            failed: None,
            left: None,
            field,
            keys: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _subs: subs,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    // Opens the most serious one that waits.
    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.set_value("", window, cx));
        (self.open, self.left, self.seeks) = (true, None, false);
        self.go(None, cx);
        self.load(cx);
        self.keys.focus(window, cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        (self.open, self.list, self.at) = (false, false, None);
        (self.failed, self.left) = (None, None);
        cx.notify();
    }

    fn follow(&mut self, again: bool, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        if !store.chats.settled {
            return;
        }
        let moved = store.chat_id() != self.chat;
        if moved {
            self.chat = store.chat_id().to_owned();
            (self.review, self.not_read, self.going) = (None, false, None);
            self.close(cx);
        }
        if (moved || again) && !self.chat.is_empty() {
            self.load(cx);
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let (api, chat) = (self.store.read(cx).api(), self.chat.clone());
        self.read = Some(cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.chat_findings(&chat) }).await;
            let _ = this.update(cx, |w, cx| {
                w.read = None;
                w.not_read = got.is_err();
                if let Ok(review) = got {
                    w.review = review;
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    // A list the server sent: after a review, or an answer in this or another app.
    fn took(&mut self, review: ReviewFindings, cx: &mut Context<Self>) {
        let old = self.review.as_ref().is_some_and(|r| r.at > review.at);
        if review.chat.as_deref() != Some(&self.chat) || old {
            return;
        }
        // What is being read is older.
        (self.review, self.read, self.not_read) = (Some(review), None, false);
        cx.notify();
    }

    fn waiting(&self) -> &[Finding] {
        self.review.as_ref().map_or(&[], |r| &r.findings)
    }

    fn one(&self) -> Option<&Finding> {
        let all = self.waiting();
        let at = |f: &&Finding| self.at.as_ref() == Some(&key(f));
        all.iter().find(at).or(all.first())
    }

    fn can(&self, cx: &App) -> bool {
        self.store.read(cx).chats.session.read_only != Some(true)
    }

    fn go(&mut self, at: Option<String>, cx: &mut Context<Self>) {
        (self.at, self.list, self.failed) = (at, false, None);
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn go_all(&mut self, cx: &mut Context<Self>) {
        (self.list, self.failed) = (true, None);
        cx.notify();
    }

    // Sends an answer and goes on once the server has it. What it could not do is said, and you stay.
    fn send(
        &mut self,
        action: &'static str,
        target: String,
        on: String,
        done: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.going.is_some() || !self.can(cx) {
            return;
        }
        let (api, chat) = (self.store.read(cx).api(), self.chat.clone());
        self.failed = None;
        self.going = Some(cx.spawn(async move |this, cx| {
            let got: NetResult<Option<ReviewFindings>> = cx
                .background_spawn(async move { api.answer_finding(&chat, action, &target, &on) })
                .await;
            let _ = this.update(cx, |w, cx| {
                w.going = None;
                match got {
                    Ok(review) => {
                        if let Some(review) = review {
                            w.took(review, cx);
                        }
                        done(w, cx);
                    }
                    Err(why) => w.failed = Some(why.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    // The one on the page with the review it is in.
    fn place(&self) -> Option<(String, String)> {
        Some((self.review.as_ref()?.target.clone(), key(self.one()?)))
    }

    // Leads to the next one. After the last you are back in the chat, whose line says so and has Undo.
    fn leave(&mut self, cx: &mut Context<Self>) {
        let Some((target, on)) = self.place() else { return };
        let to = next(self.waiting(), &on).map(key);
        let (of, left) = (target.clone(), on.clone());
        self.send(
            "dismiss",
            target,
            on,
            move |w, cx| {
                match to {
                    Some(to) => w.go(Some(to), cx),
                    None => w.close(cx),
                }
                w.say(of, left, cx);
            },
            cx,
        );
    }

    fn say(&mut self, target: String, key: String, cx: &mut Context<Self>) {
        let leaves = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO_FOR).await;
            let _ = this.update(cx, |w, cx| {
                w.left = None;
                cx.notify();
            });
        });
        self.left = Some(Left {
            target,
            key,
            _leaves: leaves,
        });
    }

    fn take_back(&mut self, cx: &mut Context<Self>) {
        let Some(left) = &self.left else { return };
        let (target, on) = (left.target.clone(), left.key.clone());
        let to = on.clone();
        self.send(
            "restore",
            target,
            on,
            move |w, cx| {
                w.left = None;
                w.open = true;
                w.go(Some(to), cx);
            },
            cx,
        );
    }

    // The chat starts on it, and the line over its box offers the next one.
    fn fix(&mut self, cx: &mut Context<Self>) {
        let Some((target, on)) = self.place() else { return };
        self.send("fix", target, on, |w, cx| w.close(cx), cx);
    }

    // The chat starts on all that wait.
    fn fix_all(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.review.as_ref().map(|r| r.target.clone()) else {
            return;
        };
        self.send("fix", target, String::new(), |w, cx| w.close(cx), cx);
    }

    // The lines of one in a pull request need not be those of the file on this Mac.
    fn open_file(&self, f: &Finding, cx: &mut Context<Self>) {
        let cwd = self.store.read(cx).chats.session.cwd.clone().unwrap_or_default();
        let path = std::path::Path::new(&cwd).join(&f.file);
        let path = path.to_string_lossy().into_owned();
        self.store.update(cx, |s, cx| s.show_file(path, cx));
    }

    // "2 of 3", with those that were answered before it.
    fn step(&self, f: &Finding) -> String {
        let done = self.review.as_ref().map_or(0, |r| r.done);
        let all = self.waiting();
        let at = all.iter().position(|x| key(x) == key(f)).unwrap_or_default();
        format!("{} of {}", done + at + 1, done + all.len())
    }

    // Every one was answered, the last of them just now.
    fn all_left(&self) -> bool {
        self.left.is_some() && !self.open && self.waiting().is_empty()
    }

    pub fn bridge_state(&self) -> Value {
        json!({
            "open": self.open,
            "list": self.list,
            "line": self.review.as_ref().and_then(rules::line),
            "at": self.one().map(|f| &f.summary),
            "findings": self.waiting().iter().map(|f| json!([f.summary, f.file, rules::weight(f)])).collect::<Vec<_>>(),
            "failed": self.failed,
            "notRead": self.not_read,
            "left": self.left.as_ref().map(|l| &l.key),
        })
    }
}
