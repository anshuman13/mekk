// The push, which the server runs by itself while the page asks how it goes, and what the buttons of the box do.
use std::time::Duration;

use gpui_kit::*;

use super::super::files::fetch;
use super::step::{self, Also, Does, Step};
use super::{Changes, Wrote, rules};
use crate::net::{GitNext, GitPush, GraphCommit, UnpushedCommit};
use crate::shell::wake::{self, Scope};
use crate::sidebar::Page;

const ASK_EVERY: Duration = Duration::from_secs(1);
// The server asks GitHub no more often.
const LOOK_EVERY: Duration = Duration::from_secs(30);

// Where the page leads to.
#[derive(Clone)]
pub enum Leads {
    // Sends this to the chat.
    Say(String),
    Chat,
    Pull(u64),
    // What can go to customers.
    Live,
    Commit(GraphCommit),
    // The files of the folder.
    Files,
    // Puts the change of this file in the box of the chat, not sent.
    Show(String),
    // Puts the file itself there.
    Ask(String),
}

impl EventEmitter<Leads> for Changes {}

impl Changes {
    // The box, or none when there is only something to commit or nothing at all.
    pub(super) fn step(&self, cx: &App) -> Option<Step> {
        let next = self.next.as_ref()?;
        step::next_step(next, self.list().len(), self.left(), &(self.mac)(cx))
    }

    pub(super) fn pushing(&self) -> Option<&GitPush> {
        self.next.as_ref()?.push.as_ref().filter(|p| p.state == "running")
    }

    // The quiet line under a commit. Its button is the one that goes on while the last commit is changed.
    pub(super) fn also(&self, cx: &App) -> Option<Also> {
        let next = self.next.as_ref().filter(|_| self.amend.is_none())?;
        let above = self.step(cx).is_some();
        step::also(next, step::commit_box(next, self.list().len(), self.left(), above))
    }

    // Whether there is something to send and nothing in its way.
    fn can_push(&self) -> bool {
        let sends = self.next.as_ref().is_some_and(|n| n.remote && n.unpushed > 0);
        sends && !self.halts() && self.pushing().is_none()
    }

    // With `pull` what others pushed comes in first.
    pub(super) fn push(&mut self, pull: bool, cx: &mut Context<Self>) {
        if self.can_push() {
            self.write(
                "push",
                None,
                move |api, chat| api.start_push(chat, pull).map(|()| None),
                cx,
            );
        }
    }

    // Asks each second how the push of the shown chat goes while the page shows, until it has ended. After one that went
    // through it asks what comes next, as GitHub may have changed.
    pub(super) fn follow_push(&mut self, cx: &mut Context<Self>) {
        let every = match self.next.as_ref().and_then(|n| n.push.as_ref()) {
            Some(p) if p.state == "running" => ASK_EVERY,
            Some(p) if p.state == "done" => LOOK_EVERY,
            _ => return self.poll = None,
        };
        if self.poll.as_ref().is_none_or(|p| p.0 != every) {
            self.asks = false;
            let page = Scope::Page(Page::Changes);
            self.poll = Some((every, wake::every(every, page, cx, |c, cx| c.ask_push(cx))));
        }
    }

    fn ask_push(&mut self, cx: &mut Context<Self>) {
        let Some(before) = self.next.clone() else { return };
        let Some((id, runs)) = before.push.as_ref().map(|p| (p.id, p.state == "running")) else {
            return;
        };
        if std::mem::replace(&mut self.asks, true) {
            return;
        }
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let asked = chat.clone();
        fetch(
            cx,
            // Nothing else changes while it runs.
            move || match runs {
                true => api.push_now(&chat).ok().map(|push| GitNext { push, ..before }),
                false => api.git_next(&chat).ok(),
            },
            move |c, next, cx| {
                if c.chat != asked {
                    return;
                }
                c.asks = false;
                let (Some(next), Some(before)) = (next, &c.next) else {
                    return;
                };
                let push = |n: &GitNext| n.push.as_ref().map(|p| (p.id, p.state == "running"));
                let Some((_, ran)) = push(before).filter(|p| p.0 == id) else {
                    return;
                };
                // Anything else may have changed the files too.
                if push(&next) != Some((id, ran)) || next.unpushed != before.unpushed && !ran {
                    return c.refresh(cx);
                }
                if next != *before {
                    c.next = Some(next);
                    cx.notify();
                }
            },
        );
    }

    // The push that ran has ended, and the pull before it may have changed the files.
    pub(super) fn push_ended(&mut self, cx: &mut Context<Self>) {
        let push = self.next.as_ref().and_then(|n| n.push.clone()).unwrap_or_default();
        self.just_stopped = push.state == "conflict";
        if let Some(hash) = push.kept {
            self.kept.entry(self.chat.clone()).or_default().push(hash);
        }
        cx.emit(Wrote);
    }

    pub(super) fn act(&mut self, does: Does, window: &mut Window, cx: &mut Context<Self>) {
        match does {
            Does::Init => self.write("init", None, |api, chat| api.start_git(chat).map(|()| None), cx),
            Does::Push => self.push(false, cx),
            Does::PullThenPush => self.push(true, cx),
            Does::Stop => {
                let Some(id) = self.pushing().map(|p| p.id) else { return };
                self.write(
                    "stop",
                    None,
                    move |api, chat| api.stop_push(chat, id).map(|()| None),
                    cx,
                );
            }
            Does::Fix | Does::Solve | Does::Publish => {
                let Some(next) = &self.next else { return };
                if let Some(text) = step::chat_text(does, next, &self.torn()) {
                    cx.emit(Leads::Say(text));
                }
            }
            Does::Finish => self.end("continue", false, cx),
            Does::Abort => self.ask_abort(cx),
            Does::Pr => {
                let number = self.next.as_ref().and_then(|n| n.push.as_ref()?.pr);
                cx.emit(number.map_or(Leads::Chat, Leads::Pull));
            }
            Does::OpenPr => self.show_form(window, cx),
            Does::Live => cx.emit(Leads::Live),
            Does::SignIn => self.sign_in(window, cx),
            Does::Chat => cx.emit(Leads::Chat),
        }
    }

    pub(super) fn show_commit(&mut self, c: &UnpushedCommit, cx: &mut Context<Self>) {
        cx.emit(Leads::Commit(GraphCommit {
            hash: c.hash.clone(),
            parents: vec![],
            author: c.author.clone(),
            at: c.at,
            subject: c.subject.clone(),
            refs: vec![],
        }));
    }

    // Every file in conflict, also those outside the chat's folder.
    fn torn(&self) -> Vec<String> {
        let outside = self.status.iter().flat_map(|s| &s.outside.conflicts);
        self.conflicts().chain(outside).cloned().collect()
    }

    // By git's own staging, as long as conflicts wait to be solved.
    pub(super) fn halts(&self) -> bool {
        self.stopped.is_some() || self.left() > 0
    }

    pub(super) fn pull(&mut self, cx: &mut Context<Self>) {
        if self.halts() || self.pushing().is_some() {
            return;
        }
        let keeps = self
            .error
            .as_ref()
            .is_some_and(|e| e.next == Some(rules::Next::PullKeeping));
        let done = if keeps {
            rules::Done::PulledKeeping
        } else {
            rules::Done::Pulled
        };
        let body = serde_json::json!({ "autostash": keeps });
        let route = rules::pull_route(self.next.as_ref().map_or(0, |n| n.unpushed as i64));
        self.write(
            "pull",
            Some(done(None)),
            move |api, chat| {
                let (clash, count) = api.pull(chat, route, body)?;
                Ok(Some(
                    clash.map_or_else(|| super::After::Done(done(count)), super::After::Clash),
                ))
            },
            cx,
        );
    }
}
