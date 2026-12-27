// What the page keeps of the open pull request, how it goes from one of its pages to the next, and what it writes to your
// review. The server keeps the review and answers each write with all of it, in the words that both apps show.
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;
use serde_json::{Value, json};

use super::github;
use super::page::CONTEXT;
use super::read::{Reader, Writing};
use super::{AskReview, Pulls};
use crate::diff::split_diff;
use crate::ops::data::{PrCheck, PrFile, PullAct, PullChat, PullDetail, PullReview};
use crate::ops::pulls::StartChat;
use crate::page_text::PageText;
use crate::protocol::ReviewFindings;
use crate::shell::wake::{self, Scope};
use crate::sidebar::Page;
use crate::theme::keys;
use crate::workspace::changes::step::Step;

// How often the page looks for new commits.
const LOOK_EVERY: Duration = Duration::from_secs(30);
// How long after the last key the text of the review goes to the server.
const SAVE_AFTER: Duration = Duration::from_millis(800);

// The page of the pull request, or one behind it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum View {
    #[default]
    Top,
    File(String),
    Review,
    Checks,
    Comments,
    Commits,
    Found,
    // It was merged here, and what comes next.
    Merged(Step),
}

const NAMES: [(&str, View); 5] = [
    ("review", View::Review),
    ("checks", View::Checks),
    ("comments", View::Comments),
    ("commits", View::Commits),
    ("found", View::Found),
];

impl View {
    // Its name for Back and Forward. None is no place to come back to.
    pub fn parts(&self) -> Option<Vec<&str>> {
        match self {
            Self::Top => Some(vec![]),
            Self::File(path) => Some(vec!["file", path]),
            Self::Merged(_) => None,
            other => NAMES.iter().find(|(_, v)| v == other).map(|(n, _)| vec![*n]),
        }
    }

    pub fn of(parts: &[&str]) -> Self {
        match parts {
            ["file", path] => Self::File((*path).to_owned()),
            [name] => NAMES
                .iter()
                .find(|(n, _)| n == name)
                .map_or(Self::Top, |(_, v)| v.clone()),
            _ => Self::Top,
        }
    }
}

pub struct Loaded {
    pub checks: Vec<PrCheck>,
    pub detail: PullDetail,
    // The patch of each file that has one, by path.
    pub patches: HashMap<String, String>,
}

impl Loaded {
    pub fn new(mut detail: PullDetail) -> Self {
        let patches = split_diff(&std::mem::take(&mut detail.diff));
        Self {
            checks: github::checks_first(&detail.checks),
            patches: patches.into_iter().filter(|(_, p)| !p.is_empty()).collect(),
            detail,
        }
    }

    pub fn file(&self, path: &str) -> Option<(usize, &PrFile)> {
        self.detail.files.iter().enumerate().find(|(_, f)| f.path == path)
    }
}

// The text of your review, in its field.
pub struct Said {
    pub field: Entity<TextareaState>,
    // What the server has.
    saved: String,
    // What the server got meanwhile, from the phone or once it was sent. The next draw puts it in.
    pub put: Option<String>,
    later: Option<Task<()>>,
    _sub: Subscription,
}

// The open pull request. Another one starts with a new one of these.
#[derive(Default)]
pub struct One {
    // Tells an answer for another one apart.
    pub era: u64,
    pub view: View,
    pub got: Option<Result<Rc<Loaded>, String>>,
    pub review: PullReview,
    // With newer commits than the file you read. It shows once you leave the file or ask for it.
    pub coming: Option<Rc<Loaded>>,
    pub reader: Option<Reader>,
    // Where you stopped in each file.
    pub tops: HashMap<String, ListOffset>,
    pub folders: HashSet<String>,
    // Shows the whole text of the pull request, and the comments that are solved.
    pub all_text: bool,
    pub solved: bool,
    pub field: Option<Writing>,
    // What was typed in fields that are closed, until you leave the page.
    pub kept: HashMap<String, String>,
    pub said: Option<Said>,
    pub found: Option<Result<Option<ReviewFindings>, String>>,
    // The commit the question before Approve is about, while it is open.
    pub asks: Option<String>,
    // The way to merge that is picked and the commit, while the question is open.
    pub merging: Option<(usize, String)>,
    // Something goes to GitHub, or a comment to the server.
    pub sending: bool,
    pub saving: bool,
    // The last file is read, so the next answer leads to the first one that is not.
    then_read: bool,
    // A chat is asked for.
    pub fixing: Option<Task<()>>,
    pub opening: Option<Task<()>>,
    // Why the last press did nothing.
    pub refused: Option<String>,
    // The number of the last write, and of the newest answer.
    wrote: u64,
    heard: u64,
    reading: Option<Task<()>>,
    watch: Option<Task<()>>,
}

impl One {
    pub fn new(era: u64) -> Self {
        Self { era, ..Self::default() }
    }

    pub fn loaded(&self) -> Option<&Rc<Loaded>> {
        self.got.as_ref()?.as_ref().ok()
    }

    pub fn is_read(&self, path: &str) -> bool {
        self.review.read.iter().any(|p| p == path)
    }

    // Read, or opened when it is too long to show whole.
    fn is_done(&self, f: &PrFile) -> bool {
        self.is_read(&f.path) || f.shown.is_some() && self.review.opened.contains(&f.path)
    }

    // The first file you have not read, after this one when it is given.
    pub fn next_unread(&self, after: Option<usize>) -> Option<String> {
        let files = &self.loaded()?.detail.files;
        let from = after.map_or(0, |i| i + 1);
        files
            .iter()
            .skip(from)
            .find(|f| !self.is_done(f))
            .map(|f| f.path.clone())
    }

    // It can still be reviewed and merged.
    pub fn is_open(&self) -> bool {
        self.loaded()
            .is_some_and(|d| matches!(d.detail.state.as_str(), "" | "OPEN"))
    }

    // What a chat reads of it.
    pub fn page_text(&self, page: PageText) -> PageText {
        let Some(d) = self.loaded() else { return page };
        let r = &self.review;
        let threads = d.detail.threads.iter().filter(|t| !t.solved);
        let page = page
            .fact("Now", &r.line)
            .fact("Description", &d.detail.body)
            .list("Checks", d.checks.iter().map(|c| format!("{}: {:?}", c.name, c.state)))
            .list(
                "Reviews",
                (d.detail.reviews.iter()).map(|r| format!("{}, {}: {}", r.author, r.state, r.body)),
            )
            .list(
                "Comments on lines",
                threads.flat_map(|t| {
                    t.comments
                        .iter()
                        .map(move |k| format!("{}:{}, {}: {}", t.path, t.line, k.author, k.text))
                }),
            )
            .list(
                "Files",
                d.detail.files.iter().map(|f| {
                    let read = if self.is_read(&f.path) { ", read" } else { "" };
                    format!("{} +{} -{}{read}", f.path, f.additions, f.deletions)
                }),
            )
            .list(
                "Your comments, not sent",
                r.comments.iter().map(|k| format!("{}: {}", k.place, k.text)),
            );
        match &self.view {
            View::File(path) => page.fact("Open file", path),
            View::Review => page.fact("Your review", &r.summary),
            _ => page,
        }
    }

    pub fn bridge_state(&self) -> Value {
        let r = &self.review;
        json!({
            "view": self.view.parts().map(|p| p.join(" ")),
            "line": r.line,
            "button": r.button.as_ref().map(|b| &b.label),
            "read": r.read,
            "comments": r.comments.iter().map(|k| json!([k.place, k.text, k.note])).collect::<Vec<_>>(),
            "newer": r.newer.as_ref().map(|n| &n.text),
            "failed": r.failed.as_ref().map(|f| &f.text),
            "refused": self.refused,
            "asks": self.asks.is_some(),
            "merging": self.merging.as_ref().map(|m| m.0),
            "writing": self.field.is_some(),
            "sending": self.sending,
            "fixing": self.fixing.is_some(),
        })
    }
}

impl Pulls {
    pub(super) fn scroll_name(&self) -> String {
        let number = self.open.map(|n| n.to_string()).unwrap_or_default();
        let parts = self.one.view.parts().unwrap_or_default();
        std::iter::once(number.as_str())
            .chain(parts)
            .collect::<Vec<_>>()
            .join("/")
    }

    // What an answer is about. One for another pull request changes nothing.
    pub(super) fn about(&self) -> Option<(String, u64, u64)> {
        Some((self.chat.clone()?, self.open?, self.one.era))
    }

    // Reads the pull request again. What shows of it stays until then.
    pub(super) fn read_one(&mut self, cx: &mut Context<Self>) {
        let Some((chat, number, era)) = self.about() else {
            return;
        };
        if matches!(self.one.view, View::Merged(_)) {
            return;
        }
        if matches!(self.one.got, Some(Err(_))) {
            self.one.got = None;
        }
        let (api, wrote) = (self.api.clone(), self.one.wrote);
        // A read that is on its way is dropped, so an older answer never comes over a newer one.
        self.one.reading = Some(cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.gh_pr(&chat, number).map(Loaded::new) })
                .await;
            let _ = this.update(cx, |p, cx| {
                if p.one.era == era {
                    p.one.reading = None;
                    p.took(got, wrote, cx);
                }
            });
        }));
        cx.notify();
    }

    fn took(&mut self, got: Result<Loaded, String>, wrote: u64, cx: &mut Context<Self>) {
        cx.notify();
        let new = match got {
            Ok(new) => Rc::new(new),
            Err(e) => {
                if self.one.loaded().is_none() {
                    self.one.got = Some(Err(e));
                }
                return;
            }
        };
        // The answer of a write that was sent since knows more than this.
        if self.one.wrote == wrote {
            self.took_review(new.detail.review.clone(), cx);
        }
        let same = |d: &Rc<Loaded>| d.detail.sha == new.detail.sha;
        let reads = matches!(self.one.view, View::File(_));
        if reads && self.one.loaded().is_some_and(|d| !same(d)) && !self.one.then_read {
            self.one.coming = Some(new);
            return;
        }
        self.one.coming = None;
        self.one.got = Some(Ok(new));
        if std::mem::take(&mut self.one.then_read)
            && let Some(path) = self.one.next_unread(None)
        {
            self.enter(View::File(path), cx);
        } else {
            self.lay_out(cx);
        }
    }

    pub(super) fn took_review(&mut self, review: PullReview, cx: &mut Context<Self>) {
        if let Some(said) = &mut self.one.said
            && said.field.read(cx).value().as_ref() == said.saved
            && said.saved != review.text
        {
            said.saved.clone_from(&review.text);
            said.put = Some(review.text.clone());
        }
        self.one.review = review;
        self.lay_out(cx);
        cx.notify();
    }

    // Looks for new commits, for what you did on the phone, and for the answer of the chat that reads it.
    pub(super) fn watch(&mut self, cx: &mut Context<Self>) {
        let Some((chat, number, era)) = self.about() else {
            return;
        };
        let api = self.api.clone();
        self.one.watch = Some(cx.spawn(async move |this, cx| {
            loop {
                wake::wait(LOOK_EVERY, Scope::Page(Page::GitHub), cx).await;
                let (api, chat) = (api.clone(), chat.clone());
                let head = cx.background_spawn(async move { api.gh_head(&chat, number) }).await;
                let went = this.update(cx, |p, cx| {
                    if p.one.era != era {
                        return false;
                    }
                    let agent = p.one.review.rows.agent.as_ref();
                    let waits = agent.is_some_and(|a| a.text == READING);
                    let known = p.one.coming.as_ref().or(p.one.loaded()).map(|d| d.detail.sha.clone());
                    let changed = p.one.review.changed;
                    let news = |(sha, at): (String, u64)| at > changed || known.is_some_and(|k| k != sha);
                    if waits || head.is_ok_and(news) {
                        p.read_one(cx);
                    }
                    true
                });
                if !went.unwrap_or_default() {
                    return;
                }
            }
        }));
    }

    // Goes to another page of the pull request.
    pub(super) fn go(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if self.one.view == view {
            return;
        }
        if self.one.view == View::Top {
            keys::leave(CONTEXT, window, cx);
        }
        let back = view == View::Top;
        if view == View::Review {
            self.open_text(window, cx);
        }
        self.enter(view, cx);
        self.page_focus.focus(window, cx);
        if back {
            keys::again(CONTEXT, window, cx);
        }
    }

    pub(super) fn enter(&mut self, view: View, cx: &mut Context<Self>) {
        self.save_text(cx);
        self.leave_file();
        self.one.field = None;
        self.one.kept.clear();
        self.one.refused = None;
        self.one.asks = None;
        if !matches!(view, View::File(_))
            && let Some(new) = self.one.coming.take()
        {
            self.one.got = Some(Ok(new));
        }
        self.one.view = view;
        match &self.one.view {
            View::File(path) => {
                let path = path.clone();
                self.open_file(&path, cx);
            }
            View::Found => self.read_findings(cx),
            _ => {}
        }
        cx.notify();
    }

    // Changes one thing in the review that the server keeps.
    pub(super) fn write(
        &mut self,
        act: &'static str,
        body: Value,
        done: impl FnOnce(&mut Self, Result<(), String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some((chat, number, era)) = self.about() else {
            return;
        };
        self.one.wrote += 1;
        let (api, nth) = (self.api.clone(), self.one.wrote);
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.gh_keep(&chat, number, act, &body) })
                .await;
            let _ = this.update(cx, |p, cx| {
                if p.one.era != era {
                    return;
                }
                let newest = nth > p.one.heard;
                p.one.heard = p.one.heard.max(nth);
                let done_with = match got {
                    Ok(review) => {
                        let known = p.one.coming.as_ref().or(p.one.loaded()).map(|d| d.detail.sha.clone());
                        let moved = known.is_some_and(|k| k != review.sha);
                        if newest {
                            p.took_review(review, cx);
                        }
                        if moved {
                            p.read_one(cx);
                        }
                        Ok(())
                    }
                    Err(e) => Err(e),
                };
                done(p, done_with, cx);
                cx.notify();
            });
        })
        .detach();
    }

    // The commit that shows.
    pub(super) fn sha(&self) -> String {
        self.one.loaded().map(|d| d.detail.sha.clone()).unwrap_or_default()
    }

    // The field for the text of your review, with what the server kept.
    fn open_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.one.said.is_some() {
            return;
        }
        let text = self.one.review.text.clone();
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 12)
                .default_value(text.clone())
        });
        let sub = cx.subscribe(&field, |p: &mut Self, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                p.save_later(cx);
                cx.notify();
            }
        });
        self.one.said = Some(Said {
            field,
            saved: text,
            put: None,
            later: None,
            _sub: sub,
        });
    }

    fn save_later(&mut self, cx: &mut Context<Self>) {
        let era = self.one.era;
        let later = cx.spawn(async move |this, cx| {
            wake::tick(SAVE_AFTER, cx).await;
            let _ = this.update(cx, |p, cx| {
                if p.one.era == era {
                    p.save_text(cx);
                }
            });
        });
        if let Some(said) = &mut self.one.said {
            said.later = Some(later);
        }
    }

    // Your text goes to the server when it is another one than it has, so the phone has it too.
    pub(super) fn save_text(&mut self, cx: &mut Context<Self>) {
        let sha = self.sha();
        let Some(said) = self.one.said.as_mut().filter(|s| s.put.is_none()) else {
            return;
        };
        let text = said.field.read(cx).value().to_string();
        // What is being sent goes with the review.
        if text == said.saved || self.one.sending {
            return;
        }
        let before = std::mem::replace(&mut said.saved, text.clone());
        let failed = move |p: &mut Self, got: Result<(), String>, _: &mut Context<Self>| {
            if let (Err(_), Some(said)) = (got, &mut p.one.said) {
                said.saved = before;
            }
        };
        self.write("text", json!({ "text": text, "sha": sha }), failed, cx);
    }

    pub(super) fn text(&self, cx: &App) -> String {
        match &self.one.said {
            Some(Said { put: Some(text), .. }) => text.clone(),
            Some(said) => said.field.read(cx).value().to_string(),
            None => self.one.review.text.clone(),
        }
    }

    // What a button of the server's leads to.
    pub(super) fn act(&mut self, act: PullAct, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            PullAct::Read | PullAct::On => {
                let first = || Some(self.one.loaded()?.detail.files.first()?.path.clone());
                if let Some(path) = self.one.next_unread(None).or_else(first) {
                    self.go(View::File(path), window, cx);
                }
            }
            PullAct::New => self.read_new(cx),
            PullAct::Finish => self.go(View::Review, window, cx),
            PullAct::Merge => self.ask_merge(cx),
        }
    }

    // Goes on with the commits that came while you read.
    pub(super) fn read_new(&mut self, cx: &mut Context<Self>) {
        let newest = self.one.coming.as_ref().or(self.one.loaded());
        let Some(sha) = newest.map(|d| d.detail.sha.clone()) else {
            return;
        };
        let went = |p: &mut Self, got: Result<(), String>, cx: &mut Context<Self>| {
            match got {
                Ok(()) => p.one.then_read = true,
                Err(e) => p.one.refused = Some(e),
            }
            // The changed files come first now.
            p.read_one(cx);
        };
        self.write("seen", json!({ "sha": sha }), went, cx);
    }

    // The page stays, and its row says that the agent reads.
    pub(super) fn ask_agent(&mut self, cx: &mut Context<Self>) {
        let Some(number) = self.open else { return };
        self.one.found = None;
        cx.emit(AskReview(number));
        self.write("asked", json!({}), Self::say_refused, cx);
    }

    pub(super) fn say_refused(&mut self, got: Result<(), String>, _: &mut Context<Self>) {
        self.one.refused = got.err();
    }

    // A chat that repairs what failed and does what reviewers ask for. Leaving the pull request drops the answer.
    pub(super) fn fix(&mut self, cx: &mut Context<Self>) {
        let (Some((chat, number, _)), None) = (self.about(), &self.one.fixing) else {
            return;
        };
        self.one.refused = None;
        let api = self.api.clone();
        self.one.fixing = Some(cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.gh_fix(&chat, number) }).await;
            let _ = this.update(cx, |p, cx| {
                p.one.fixing = None;
                p.start(got, cx);
            });
        }));
        cx.notify();
    }

    // The branch in a new chat with a folder of its own, so no other chat's folder changes its branch.
    pub(super) fn open_branch(&mut self, cx: &mut Context<Self>) {
        let (Some((chat, number, _)), None) = (self.about(), &self.one.opening) else {
            return;
        };
        self.one.refused = None;
        let api = self.api.clone();
        self.one.opening = Some(cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.gh_open(&chat, number) }).await;
            let _ = this.update(cx, |p, cx| {
                p.one.opening = None;
                p.start(got, cx);
            });
        }));
        cx.notify();
    }

    fn start(&mut self, got: Result<PullChat, String>, cx: &mut Context<Self>) {
        match got {
            Ok(PullChat { cwd, text }) => cx.emit(StartChat { cwd, text }),
            Err(e) => self.one.refused = Some(format!("Could not start the chat: {e}")),
        }
        cx.notify();
    }
}

// What the server says while the chat reads it.
pub const READING: &str = "Reading";
