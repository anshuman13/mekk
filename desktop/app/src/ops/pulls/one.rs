// What the page keeps of the open pull request, how it goes from one of its pages to the next, and what it writes to your
// review. The server keeps the review and answers each write with all of it, in the words that both apps show.
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;
use serde_json::{Value, json};

use super::diff::{Under, Writing};
use super::edit::Editing;
use super::{AskReview, Pulls, StartChat, chat_pr, github};
use crate::diff::{Cards, split_diff};
use crate::ops::data::{CheckState, MergedPull, PrCheck, PrFile, PullAt, PullChat, PullDetail, PullReview, PullSide};
use crate::page_text::PageText;
use crate::protocol::{LiveChat, ReviewFindings};
use crate::shell::wake::{self, Scope};
use crate::sidebar::Page;

// How often the page looks for new commits.
const LOOK_EVERY: Duration = Duration::from_secs(30);
// How long after the last key the text of the review goes to the server.
const SAVE_AFTER: Duration = Duration::from_millis(800);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum View {
    #[default]
    Overview,
    Diff,
}

// Whose changes the Diff shows: all commits, or one of them by its hash with its patch once it is here.
#[derive(Clone, Default)]
pub enum Of {
    #[default]
    All,
    Commit(String, Option<Rc<HashMap<String, String>>>),
}

// A session that was asked for, and the button that waits for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asks {
    Fix,
    Solve,
    SolveSelf,
    Open,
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
    // With newer commits than what you read. It shows once you ask for it.
    pub coming: Option<Rc<Loaded>>,
    pub cards: Cards<Under>,
    pub of: Of,
    // The commit the cards were made from, and whose changes they show.
    pub carded: Option<(String, String)>,
    // Show this file, or a line of it, once the cards are here.
    pub shows: Option<(String, Option<(PullSide, usize)>)>,
    // The files that were told to be read or opened.
    pub marked: HashSet<String>,
    // One of those is on its way. The next waits, as each answer has all of the review.
    pub marking: bool,
    // The comments that are solved show, and the rows of the checks.
    pub solved: bool,
    pub checks: Option<bool>,
    pub field: Option<Writing>,
    // What was typed in fields that are closed, until you leave the page.
    pub kept: HashMap<String, String>,
    // The comment that goes out at once, at the foot of the overview.
    pub say: Option<(Entity<TextareaState>, Subscription)>,
    pub said: Option<Said>,
    // Your review stands open over the page.
    pub reviewing: bool,
    pub editing: Option<Editing>,
    // Closing it is asked about.
    pub closing: bool,
    pub found: Option<Result<Option<ReviewFindings>, String>>,
    // Who can be asked for a review.
    pub people: Option<Vec<String>>,
    // The commit the question before Approve is about, while it is open.
    pub asks: Option<String>,
    // The commit the question before a merge is about, while it is open.
    pub merging: Option<String>,
    pub merged: Option<MergedPull>,
    // Something goes to GitHub, or a comment to the server.
    pub sending: bool,
    pub saving: bool,
    // A chat is asked for.
    pub starting: Option<(Asks, Task<()>)>,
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
        page.fact("Your review", &r.summary)
    }

    pub fn bridge_state(&self) -> Value {
        let r = &self.review;
        json!({
            "view": if self.view == View::Diff { "diff" } else { "overview" },
            "stand": self.loaded().map(|d| &d.detail.stand.title),
            "line": r.line,
            "read": r.read,
            "comments": r.comments.iter().map(|k| json!([k.place, k.text, k.note])).collect::<Vec<_>>(),
            "newer": r.newer.as_ref().map(|n| &n.text),
            "failed": r.failed.as_ref().map(|f| &f.text),
            "refused": self.refused,
            "asks": self.asks.is_some(),
            "merging": self.merging.is_some(),
            "writing": self.field.is_some(),
            "sending": self.sending,
            "reviewing": self.reviewing,
            "starting": self.starting.is_some(),
        })
    }
}

impl Pulls {
    pub(super) fn scroll_name(&self) -> String {
        let at = self.open.as_ref().map(|at| format!("{}#{}", at.dir, at.number));
        format!("{}/{:?}", at.unwrap_or_default(), self.one.view)
    }

    // What an answer is about. One for another pull request changes nothing.
    pub(super) fn about(&self) -> Option<(PullAt, u64)> {
        Some((self.open.clone()?, self.one.era))
    }

    // Reads the pull request again. What shows of it stays until then.
    pub(super) fn read_one(&mut self, cx: &mut Context<Self>) {
        let Some((at, era)) = self.about() else {
            return;
        };
        if matches!(self.one.got, Some(Err(_))) {
            self.one.got = None;
        }
        let (api, wrote) = (self.api.clone(), self.one.wrote);
        // A read that is on its way is dropped, so an older answer never comes over a newer one.
        self.one.reading = Some(cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.gh_pr(&at).map(Loaded::new) })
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
        // What you read stays as it is until you ask for the new commits.
        let other = self.one.loaded().is_some_and(|d| d.detail.sha != new.detail.sha);
        if other {
            self.one.coming = Some(new);
            return;
        }
        self.put(new, cx);
        self.merge_wanted(cx);
    }

    // Shows this answer.
    pub(super) fn put(&mut self, new: Rc<Loaded>, cx: &mut Context<Self>) {
        self.one.coming = None;
        self.one.got = Some(Ok(new));
        if self.one.review.rows.agent.is_some() && self.one.found.is_none() {
            self.read_findings(cx);
        }
        self.lay_out(cx);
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
        let Some((at, era)) = self.about() else {
            return;
        };
        let api = self.api.clone();
        self.one.watch = Some(cx.spawn(async move |this, cx| {
            loop {
                wake::wait(LOOK_EVERY, Scope::Page(Page::GitHub), cx).await;
                let (api, at) = (api.clone(), at.clone());
                let head = cx.background_spawn(async move { api.gh_head(&at) }).await;
                let went = this.update(cx, |p, cx| {
                    if p.one.era != era {
                        return false;
                    }
                    let agent = p.one.review.rows.agent.as_ref();
                    let waits = agent.is_some_and(|a| a.text == READING);
                    let known = p.one.coming.as_ref().or(p.one.loaded()).map(|d| d.detail.sha.clone());
                    let changed = p.one.review.changed;
                    let news = |(sha, at): (String, u64)| at > changed || known.is_some_and(|k| k != sha);
                    // Checks and reviewers do not change the commit.
                    let runs = p
                        .one
                        .loaded()
                        .is_some_and(|d| d.checks.iter().any(|k| k.state == CheckState::Pending));
                    if waits || runs || head.is_ok_and(news) {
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

    // Goes to the other tab.
    pub(super) fn go(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if self.one.view == view {
            return;
        }
        if self.one.field.is_some() {
            self.close_field(window, cx);
        }
        self.one.view = view;
        self.one.refused = None;
        self.lay_out(cx);
        self.page_focus.focus(window, cx);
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
        let Some((at, era)) = self.about() else {
            return;
        };
        self.one.wrote += 1;
        let (api, nth) = (self.api.clone(), self.one.wrote);
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.gh_keep(&at, act, &body) }).await;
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
    pub(super) fn open_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    // Goes on with the commits that came while you read.
    pub(super) fn read_new(&mut self, cx: &mut Context<Self>) {
        let newest = self.one.coming.clone().or(self.one.loaded().cloned());
        let Some(new) = newest else { return };
        let sha = new.detail.sha.clone();
        let went = move |p: &mut Self, got: Result<(), String>, cx: &mut Context<Self>| match got {
            Ok(()) => {
                p.one.marked.clear();
                p.put(new, cx);
                // The changed files come first now.
                p.read_one(cx);
            }
            Err(e) => {
                p.one.refused = Some(e);
                p.read_one(cx);
            }
        };
        self.write("seen", json!({ "sha": sha }), went, cx);
    }

    // The page stays, and says that the agent reads. In another project than the open chat's a new one gets the words.
    pub(super) fn ask_agent(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.open.clone() else { return };
        if at.chat.is_empty() {
            let text = format!("/code-review {}", at.number);
            return cx.emit(StartChat {
                cwd: at.dir,
                text,
                changes: false,
            });
        }
        self.one.found = None;
        cx.emit(AskReview(at.number));
        self.write("asked", json!({}), Self::say_refused, cx);
    }

    pub(super) fn say_refused(&mut self, got: Result<(), String>, _: &mut Context<Self>) {
        self.one.refused = got.err();
    }

    // Something that goes to GitHub at once. `done` hears whether it got there.
    pub(super) fn act(
        &mut self,
        act: &'static str,
        body: Value,
        done: impl FnOnce(&mut Self, Result<(), String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some((at, era)) = self.about().filter(|_| !self.one.sending) else {
            return;
        };
        self.one.sending = true;
        self.one.refused = None;
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.gh_do(&at, act, &body) }).await;
            let _ = this.update(cx, |p, cx| {
                if p.one.era != era {
                    return;
                }
                p.one.sending = false;
                done(p, got, cx);
                p.read_one(cx);
            });
        })
        .detach();
        cx.notify();
    }

    // A session that repairs what failed, solves the conflicts or has the branch. Leaving the pull request drops it.
    pub(super) fn start(&mut self, asks: Asks, cx: &mut Context<Self>) {
        let (Some((at, _)), None) = (self.about(), &self.one.starting) else {
            return;
        };
        self.one.refused = None;
        let (act, body) = match asks {
            Asks::Fix => ("fix", json!({})),
            Asks::Solve => ("solve", json!({})),
            Asks::SolveSelf => ("solve", json!({ "self": true })),
            Asks::Open => ("open", json!({})),
        };
        let (api, about) = (self.api.clone(), at.clone());
        let task = cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.gh_chat(&at, act, &body) }).await;
            let _ = this.update(cx, |p, cx| {
                p.one.starting = None;
                match got {
                    Ok(PullChat { cwd, text }) => {
                        if matches!(asks, Asks::Fix | Asks::Solve) {
                            p.helped
                                .retain(|(at, _)| (&at.dir, at.number) != (&about.dir, about.number));
                            p.helped.push((about, cwd.clone()));
                        }
                        let changes = asks == Asks::SolveSelf;
                        cx.emit(StartChat { cwd, text, changes });
                    }
                    Err(e) => p.one.refused = Some(format!("Could not start the session: {e}")),
                }
                cx.notify();
            });
        });
        self.one.starting = Some((asks, task));
        cx.notify();
    }

    // The session at work on this pull request, after a press here.
    pub(super) fn helper(&self, cx: &App) -> Option<String> {
        let at = self.open.as_ref()?;
        let (_, cwd) = self
            .helped
            .iter()
            .find(|(a, _)| (&a.dir, a.number) == (&at.dir, at.number))?;
        let live = &self.store.read(cx).chats.live;
        let at_work = |c: &&LiveChat| c.cwd == *cwd && (c.running || c.pending > 0);
        live.iter().find(at_work).map(|c| c.id.clone())
    }

    // The session that made it.
    pub(super) fn maker(&self, cx: &App) -> Option<String> {
        let row = self.row_of(self.open.as_ref()?)?;
        github::pr_chat(&self.store.read(cx).chats.live, row, chat_pr).map(|c| c.id.clone())
    }
}

// What the server says while the chat reads it.
pub const READING: &str = "Reading";
