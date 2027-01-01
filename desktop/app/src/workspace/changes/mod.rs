// Source Control: a box that says what comes next, the commit's message, and the changed files with a tick on each that
// goes into the commit, in the side pane. The history graph with compare between refs is in the main area. A file opens
// as an inline diff against HEAD, where the editor leaves one change out of the commit, puts it in or reverts it.
// With the keys on the list ↑ and ↓ move over the files, Enter shows the diff, F7 steps through it, Space ticks and c goes
// to the message, where Escape returns to the list. ← folds the list and → opens it again. g has the message written,
// Delete undoes the file's changes, p pushes, u pulls and h shows the history.
// While git has stopped on conflicts the box says so, a takes it back, a tick means that the file is solved, and a file in
// conflict opens at its first marker. In a merge m keeps my side of it and t takes theirs. With none left ⌘Enter finishes.
// Otherwise a changes the last commit, and Escape gives that up. x opens the copy a pull left in Kept copies.
// After a push the form of a new pull request can take the place of all this: ⌘Enter opens it and Escape cancels.
mod amend;
mod beside;
pub(super) mod changed;
mod clash;
mod commit;
pub mod copies;
mod copy_words;
mod frame;
pub mod history;
mod pull;
mod push;
mod rules;
pub mod step;
mod step_view;
mod ticks;
mod view;

#[cfg(test)]
#[path = "chat_tests.rs"]
mod chat_tests;
#[cfg(test)]
mod copies_tests;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;
use serde_json::json;

use super::editor::{NextChange, PreviousChange};
use super::files::{OpenFile, fetch};
use crate::hub::setup::Setup;
use crate::net::{Api, Clash, ConflictSide, GitNext, GitStatus, NetResult, Picked, RecentCommit, Undone};
use crate::page_text::PageText;
use crate::shell::wake::Every;
use crate::theme::in_view::Reveal;
use amend::{Amending, LastCommit};
pub use push::Leads;
use rules::{Done, Marks, Refusal, Stopped};
pub use ticks::Tick;
use ticks::{Row, Ticks};

actions!(
    source_control,
    [
        NextFile,
        PrevFile,
        FoldList,
        OpenList,
        ShowDiff,
        TickFile,
        UndoFile,
        WriteMessage,
        GenerateMessage,
        CommitAndPush,
        PushBranch,
        PullBranch,
        KeepMine,
        TakeTheirs,
        AbortOrAmend,
        CancelAmend,
        FinishStopped,
        OpenKept,
        ViewHistory,
        PageUp,
        PageDown
    ]
);

const CONTEXT: &str = "SourceControl";
// The message box and the questions are inside the pane, so their keys are left to them.
const LIST_ONLY: &str = "SourceControl && !Input && !Question";
const NO_QUESTION: &str = "SourceControl && !Question";

pub fn init(cx: &mut App) {
    history::init(cx);
    copies::init(cx);
    pull::init(cx);
    cx.bind_keys([
        KeyBinding::new("down", NextFile, Some(LIST_ONLY)),
        KeyBinding::new("up", PrevFile, Some(LIST_ONLY)),
        KeyBinding::new("left", FoldList, Some(LIST_ONLY)),
        KeyBinding::new("right", OpenList, Some(LIST_ONLY)),
        KeyBinding::new("enter", ShowDiff, Some(LIST_ONLY)),
        KeyBinding::new("space", TickFile, Some(LIST_ONLY)),
        KeyBinding::new("c", WriteMessage, Some(LIST_ONLY)),
        KeyBinding::new("g", GenerateMessage, Some(LIST_ONLY)),
        KeyBinding::new("p", PushBranch, Some(LIST_ONLY)),
        KeyBinding::new("u", PullBranch, Some(LIST_ONLY)),
        KeyBinding::new("h", ViewHistory, Some(LIST_ONLY)),
        KeyBinding::new("m", KeepMine, Some(LIST_ONLY)),
        KeyBinding::new("t", TakeTheirs, Some(LIST_ONLY)),
        KeyBinding::new("a", AbortOrAmend, Some(LIST_ONLY)),
        KeyBinding::new("x", OpenKept, Some(LIST_ONLY)),
        KeyBinding::new("escape", CancelAmend, Some(LIST_ONLY)),
        KeyBinding::new("cmd-enter", FinishStopped, Some(LIST_ONLY)),
        KeyBinding::new("delete", UndoFile, Some(LIST_ONLY)),
        KeyBinding::new("backspace", UndoFile, Some(LIST_ONLY)),
        // Also from the message.
        KeyBinding::new("shift-cmd-enter", CommitAndPush, Some(NO_QUESTION)),
        KeyBinding::new("pageup", PageUp, Some(LIST_ONLY)),
        KeyBinding::new("pagedown", PageDown, Some(LIST_ONLY)),
        KeyBinding::new("f7", NextChange, Some(LIST_ONLY)),
        KeyBinding::new("shift-f7", PreviousChange, Some(LIST_ONLY)),
    ]);
}

// What a write that went through left for the user.
enum After {
    // Nothing, and the page says this instead of what it would have.
    Done(Done),
    // A step after it was refused, with the server's text.
    Refused(&'static str, String),
    Clash(Clash),
    // The copy that can be brought back, and whether that is what was just done.
    Undone(Undone, bool),
    // These files changed after the undo that is to be brought back, so nothing was written.
    Changed(Vec<String>),
}

// Asks to show a changed file as a diff. With `stay` the list keeps the keys.
pub struct OpenDiff {
    pub path: String,
    pub stay: bool,
}
// Asks to show the history graph in the main area.
pub struct ShowHistory {
    // With the question which two versions to compare.
    pub compare: bool,
}
// Asks to show the kept copies in the main area, with the one of this id open.
pub struct ShowCopies(pub Option<String>);

// A write that waits for a yes in the dialog.
#[derive(Clone)]
enum AskRun {
    // Undoes all changes.
    Undo(Vec<String>),
    // Brings the last undo back over files that changed since.
    BringBack,
    // Takes one side of the file, over what was edited by hand.
    Take(String, &'static str),
    // Stages files with a conflict still in their text.
    StageMarked(Vec<String>),
    Abort,
    // Commits what is staged with the marks of a conflict in it.
    CommitMarked,
}

#[derive(Clone)]
struct Ask {
    title: String,
    text: SharedString,
    action: &'static str,
    run: AskRun,
}

// The files and what comes next, read together. `at` counts the reads, so that an older one does not replace a newer.
struct Read {
    at: u64,
    status: GitStatus,
    next: GitNext,
}

fn read(api: &Api, chat: &str, reads: &AtomicU64) -> Result<Read, String> {
    let at = reads.fetch_add(1, Ordering::Relaxed) + 1;
    let next = api.git_next(chat).map_err(|e| e.to_string())?;
    let status = api.git_status(chat).map_err(|e| e.to_string())?;
    Ok(Read { at, status, next })
}

// Text the next render puts in the message box, and where the keys go with it.
struct Draft {
    text: String,
    keys: Keys,
}

#[derive(Clone, Copy, PartialEq)]
enum Keys {
    // They stay where they are.
    Stay,
    // To the end of the text, unless they went to another part of the window meanwhile.
    End,
    // To the end of the first line, so that a long message shows from its start.
    Title,
}

// A git write finished, so files on disk and HEAD may differ from what is shown.
pub struct Wrote;

pub struct Changes {
    pub focus: FocusHandle,
    reveal: Reveal,
    api: Api,
    chat: String,
    // The name of the chat's folder.
    pub folder: String,
    beside: beside::Beside,
    places: clash::Places,
    clash_scroll: ScrollHandle,
    pub status: Option<GitStatus>,
    next: Option<GitNext>,
    reads: Arc<AtomicU64>,
    read_at: u64,
    // The lines each file gained and lost.
    lines: HashMap<String, (usize, usize)>,
    // By chat, which files go into the next commit, once the user chose any.
    ticks: HashMap<String, Ticks>,
    // The name of the Mac the files are on.
    pub mac: Box<dyn Fn(&App) -> String>,
    // Asks how a push goes and what comes after it, how often, and whether an answer is on its way.
    poll: Option<(Duration, Entity<Every>)>,
    asks: bool,
    last_fetch: Option<f64>,
    message: Entity<TextareaState>,
    // The last refused write, shown until the next one.
    error: Option<Refusal>,
    // Git's text in it, which opens at its end: there it says why.
    error_scroll: ScrollHandle,
    tail_scroll: ScrollHandle,
    // The last pull or other write that went through, shown until the next one.
    done: Option<Done>,
    // Why the status could not be read, until it can be.
    unread: Option<String>,
    // The merge, rebase, cherry-pick or revert git has stopped in.
    stopped: Option<Stopped>,
    // Git has just stopped, so the next status puts the keys on the first file in conflict.
    just_stopped: bool,
    // What the next write asks when it is refused for the user's sake.
    or_ask: Option<Ask>,
    // By chat, the stash entries that its pulls left after a clash, the newest last.
    kept: HashMap<String, Vec<String>>,
    // By chat, the files of the undo made last and whether it was of all changes, for when it is tried again.
    undoing: HashMap<String, (Vec<String>, bool)>,
    // By chat, the copy of the last undo until the next write, and whether it was brought back.
    undone: HashMap<String, (Undone, bool)>,
    // The running write: stage, commit, fetch, pull, push...
    busy: Option<&'static str>,
    // The commit whose message is in the box to be changed.
    amend: Option<Amending>,
    last: LastCommit,
    // Messages of an amend that was cancelled, by the commit's hash.
    edits: HashMap<String, String>,
    // Why the message could not be written, until the box has a text.
    unwritten: Option<String>,
    // The message of the running commit, and the hash it amends.
    sending: Option<(String, Option<String>)>,
    // The list is not folded.
    open: bool,
    ask: Option<Ask>,
    // The path of the row the keys act on, also the one whose diff was opened last. Empty is the folded list's heading.
    selected: Option<String>,
    // A commit went through, so the next render takes the keys out of the message.
    committed: bool,
    drafted: Option<Draft>,
    // By chat, the message that stood in the box when another chat was shown.
    texts: HashMap<String, String>,
    // By chat, why its write was refused while another chat was shown.
    refusals: HashMap<String, Refusal>,
    // Whether a push followed the commit made last, for when it is made again after a refusal.
    sent_push: bool,
    // By chat, the form of its pull request.
    pulls: pull::Forms,
    // Who can be asked for a review there.
    reviewers: Vec<String>,
    // Signs in to GitHub.
    setup: Option<Entity<Setup>>,
    setup_subs: Vec<Subscription>,
    _sub: Subscription,
}

impl EventEmitter<OpenDiff> for Changes {}
impl EventEmitter<ShowHistory> for Changes {}
impl EventEmitter<ShowCopies> for Changes {}
impl EventEmitter<Wrote> for Changes {}
impl EventEmitter<OpenFile> for Changes {}

impl Changes {
    pub fn new(api: Api, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 10)
                .placeholder("What you changed")
        });
        let sub = cx.subscribe(&message, |c, _, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { secondary: true, .. } => c.commit(cx),
            InputEvent::Change => {
                if !c.message.read(cx).value().is_empty() {
                    c.unwritten = None;
                }
                cx.notify();
            }
            _ => {}
        });
        Self {
            focus: cx.focus_handle(),
            reveal: Reveal::default(),
            api,
            chat: String::new(),
            folder: String::new(),
            beside: Default::default(),
            places: Default::default(),
            clash_scroll: ScrollHandle::new(),
            status: None,
            next: None,
            reads: Arc::default(),
            read_at: 0,
            lines: HashMap::new(),
            ticks: HashMap::new(),
            mac: Box::new(|_| "this Mac".into()),
            poll: None,
            asks: false,
            last_fetch: None,
            message,
            error: None,
            error_scroll: ScrollHandle::new(),
            tail_scroll: ScrollHandle::new(),
            done: None,
            unread: None,
            stopped: None,
            just_stopped: false,
            or_ask: None,
            kept: HashMap::new(),
            undoing: HashMap::new(),
            undone: HashMap::new(),
            busy: None,
            amend: None,
            last: LastCommit::default(),
            edits: HashMap::new(),
            unwritten: None,
            sending: None,
            open: true,
            ask: None,
            selected: None,
            committed: false,
            drafted: None,
            texts: HashMap::new(),
            refusals: HashMap::new(),
            sent_push: false,
            pulls: HashMap::new(),
            reviewers: vec![],
            setup: None,
            setup_subs: vec![],
            _sub: sub,
        }
    }

    // Whoever shows another chat also has it read.
    pub fn set_chat(&mut self, chat: &str, cx: &mut Context<Self>) {
        self.end_amend(cx);
        let left = std::mem::replace(&mut self.chat, chat.to_owned());
        self.texts.insert(left, self.text(cx));
        self.drafted = Some(Draft {
            text: self.texts.remove(chat).unwrap_or_default(),
            keys: Keys::Stay,
        });
        self.unwritten = None;
        self.sent_push = false;
        self.last = LastCommit::default();
        self.status = None;
        self.next = None;
        self.selected = None;
        self.beside = Default::default();
        self.places = Default::default();
        self.lines.clear();
        self.poll = None;
        self.last_fetch = None;
        let refusal = self.refusals.remove(chat);
        self.refuse(refusal);
        self.done = None;
        self.unread = None;
        self.stopped = None;
        self.just_stopped = false;
        self.ask = None;
        cx.notify();
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.chat.is_empty() {
            return;
        }
        let (api, chat, reads) = (self.api.clone(), self.chat.clone(), self.reads.clone());
        let asked = chat.clone();
        fetch(
            cx,
            move || read(&api, &chat, &reads),
            move |c, r, cx| {
                if c.chat == asked {
                    c.take_read(r, cx);
                }
            },
        );
        self.refresh_rest(cx);
    }

    fn take_read(&mut self, r: Result<Read, String>, cx: &mut Context<Self>) {
        match r {
            Ok(r) if r.at < self.read_at => return,
            Ok(r) => {
                self.read_at = r.at;
                let ran = self.pushing().is_some();
                self.stopped = r.next.operation.as_deref().and_then(rules::stopped);
                (self.status, self.next) = (Some(r.status), Some(r.next));
                self.unread = None;
                if ran && self.pushing().is_none() {
                    self.push_ended(cx);
                }
                self.tail_scroll.scroll_to_bottom();
                self.follow_conflicts();
                self.follow_push(cx);
                self.read_places(cx);
                self.read_beside(cx);
            }
            Err(e) => self.unread = Some(e),
        }
        cx.notify();
    }

    // The lines of each file, and whether the last commit can be changed.
    fn refresh_rest(&mut self, cx: &mut Context<Self>) {
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let asked = chat.clone();
        fetch(
            cx,
            // Before the first commit there is nothing to compare with.
            move || api.compare(&chat, "HEAD", "WORKTREE", false).unwrap_or_default(),
            move |c, r, cx| {
                if c.chat == asked {
                    let lines = |f: crate::net::DiffFile| (f.path, (f.additions, f.deletions));
                    c.lines = r.files.into_iter().map(lines).collect();
                    cx.notify();
                }
            },
        );
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let (asked, known) = (chat.clone(), self.last.known());
        fetch(
            cx,
            move || {
                let g = api.graph(&chat, 0, 1, true).ok()?;
                let parents = amend::parents(&api, &chat, &g, known);
                Some((g, parents))
            },
            move |c, r, cx| {
                if c.chat != asked {
                    return;
                }
                c.last = r
                    .as_ref()
                    .map(|(g, parents)| LastCommit::new(g, *parents))
                    .unwrap_or_default();
                if let Some((g, _)) = r {
                    c.last_fetch = g.last_fetch;
                    cx.notify();
                }
            },
        );
    }

    // Runs a git write, then reads the status again. `done` is what the page says once it went through. A refusal shows its
    // text, and so does what is left after a write that went through. All of that belongs to the chat it was started in.
    fn write(
        &mut self,
        what: &'static str,
        mut done: Option<Done>,
        work: impl FnOnce(&Api, &str) -> NetResult<Option<After>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let or_ask = self.or_ask.take();
        if self.busy.is_some() || self.chat.is_empty() {
            return;
        }
        let (api, chat, reads) = (self.api.clone(), self.chat.clone(), self.reads.clone());
        let asked = chat.clone();
        self.busy = Some(what);
        self.error = None;
        self.done = None;
        self.ask = None;
        if !matches!(what, "bring back" | "push" | "stop") {
            self.undone.remove(&chat);
        }
        cx.notify();
        fetch(
            cx,
            move || {
                let done = work(&api, &chat).map_err(|e| e.to_string());
                (done, read(&api, &chat, &reads))
            },
            move |c, (r, now), cx| {
                c.busy = None;
                if let Ok(Some(After::Clash(Clash { kept: Some(hash), .. }))) = &r {
                    c.kept.entry(asked.clone()).or_default().push(hash.clone());
                }
                if let Ok(Some(After::Undone(copy, back))) = &r {
                    c.undone.insert(asked.clone(), (copy.clone(), *back));
                }
                if matches!(what, "commit" | "continue" | "abort") && r.is_ok() {
                    c.ticks.remove(&asked);
                }
                if c.chat != asked {
                    return c.end_elsewhere(what, asked, r, or_ask.is_some(), cx);
                }
                let error = match r {
                    Ok(after) => {
                        if what == "commit" {
                            c.committed = true;
                            c.clear_sent(&asked, cx);
                            c.last = LastCommit::default();
                        }
                        c.just_stopped = match &after {
                            Some(After::Clash(_)) => true,
                            Some(After::Refused(_, e)) => rules::hit_conflicts(e),
                            Some(After::Done(_) | After::Undone(..) | After::Changed(_)) | None => false,
                        };
                        match after {
                            Some(After::Done(said)) => {
                                done = Some(said);
                                None
                            }
                            Some(After::Clash(clash)) => Some(rules::clashed(what, &clash)),
                            Some(After::Refused(step, e)) => Some(rules::unsent(step, &e)),
                            Some(After::Changed(files)) => {
                                let (title, text) = rules::changed_ask(&files);
                                c.ask = Some(Ask {
                                    title,
                                    text: text.into(),
                                    action: "Replace",
                                    run: AskRun::BringBack,
                                });
                                None
                            }
                            Some(After::Undone(..)) | None => None,
                        }
                    }
                    Err(e) if or_ask.is_some() && rules::needs_yes(&e) => {
                        c.ask = or_ask;
                        None
                    }
                    Err(e) if rules::hit_conflicts(&e) => {
                        c.just_stopped = true;
                        c.done = matches!(done, Some(Done::PulledKeeping(_))).then_some(Done::SetAside);
                        cx.emit(Wrote);
                        c.take_read(now, cx);
                        return c.refresh_rest(cx);
                    }
                    Err(e) => Some(rules::refused(what, &e)),
                };
                c.done = done.filter(|_| error.is_none() && c.ask.is_none());
                c.refuse(error);
                cx.emit(Wrote);
                c.take_read(now, cx);
                c.refresh_rest(cx);
            },
        );
    }

    // The answer to a write of a chat that is no longer shown. A question it would ask is dropped.
    fn end_elsewhere(
        &mut self,
        what: &'static str,
        chat: String,
        r: Result<Option<After>, String>,
        asks: bool,
        cx: &mut Context<Self>,
    ) {
        if what == "commit" && r.is_ok() {
            self.clear_sent(&chat, cx);
        }
        let refusal = match r {
            Ok(Some(After::Clash(clash))) => Some(rules::clashed(what, &clash)),
            Ok(Some(After::Refused(step, e))) => Some(rules::unsent(step, &e)),
            Ok(_) => None,
            // Its files say so once they are read.
            Err(e) if rules::hit_conflicts(&e) => None,
            Err(e) if asks && rules::needs_yes(&e) => None,
            Err(e) => Some(rules::refused(what, &e)),
        };
        if let Some(refusal) = refusal {
            self.refusals.insert(chat, refusal);
        }
        cx.emit(Wrote);
        self.refresh(cx);
    }

    fn refuse(&mut self, error: Option<Refusal>) {
        self.error = error;
        self.error_scroll.scroll_to_bottom();
    }

    fn post(&mut self, route: &'static str, paths: Vec<String>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        self.write(
            route,
            None,
            move |api, chat| api.git_post(chat, route, json!({ "paths": paths })).map(|()| None),
            cx,
        );
    }

    // Staging a file in conflict tells git it is solved, so one with a marker left is asked about.
    fn stage(&mut self, paths: Vec<String>, on: bool, cx: &mut Context<Self>) {
        let torn: Vec<String> = self.conflicts().filter(|p| paths.contains(p)).cloned().collect();
        if !on || torn.is_empty() {
            return self.post(if on { "stage" } else { "unstage" }, paths, cx);
        }
        self.or_ask = Some(Ask {
            title: match torn.as_slice() {
                [one] => format!("Is {one} solved?"),
                _ => "Are the files solved?".to_owned(),
            },
            text: "The lines git put in, such as <<<<<<<, are still there.".into(),
            action: "Mark as solved",
            run: AskRun::StageMarked(paths.clone()),
        });
        self.write(
            "stage",
            None,
            move |api, chat| {
                // One that is gone from disk has no marker.
                let marked = |p: &String| api.read_file(chat, p).is_ok_and(|f| rules::has_marker(&f.content));
                if torn.iter().any(marked) {
                    return Err(rules::MARKED.into());
                }
                api.stage(chat, &paths, true).map(|()| None)
            },
            cx,
        );
    }

    fn conflicts(&self) -> impl Iterator<Item = &String> {
        self.status
            .iter()
            .flat_map(|s| &s.files)
            .filter(|f| f.conflict)
            .map(|f| &f.path)
    }

    // The files in conflict, also outside the chat's folder.
    fn left(&self) -> usize {
        self.status.as_ref().map_or(0, rules::files_left)
    }

    // The files staged outside the chat's folder.
    fn staged_outside(&self) -> &[String] {
        self.status.as_ref().map_or(&[], |s| &s.outside.staged)
    }

    fn also_commits(&self) -> Option<String> {
        rules::also_commits(self.staged_outside(), self.stopped.is_some())
    }

    fn is_torn(&self, path: &str) -> bool {
        self.conflicts().any(|p| p == path)
    }

    // Puts the keys on a file in conflict when git has just stopped, or when the row they were on is solved.
    fn follow_conflicts(&mut self) {
        let stops = std::mem::take(&mut self.just_stopped);
        if stops {
            self.open = true;
        }
        if stops || (self.stopped.is_some() && self.selected.is_some() && self.picked().is_none()) {
            let next = self.conflicts().next().cloned();
            self.selected = next.or_else(|| self.rows().into_iter().next());
            self.reveal.ask();
        }
    }

    // Opens the file where its first conflict is, to be edited.
    fn open_torn(&mut self, path: String, cx: &mut Context<Self>) {
        let (api, chat, p) = (self.api.clone(), self.chat.clone(), path.clone());
        fetch(
            cx,
            move || api.read_file(&chat, &p).ok(),
            move |_, file, cx| {
                let line = file.and_then(|f| rules::first_marker(&f.content));
                cx.emit(OpenFile { path, line });
            },
        );
    }

    // Takes one side of a file in a stopped merge. The server refuses it over edits made by hand until `force`.
    fn take(&mut self, path: String, side: &'static str, force: bool, cx: &mut Context<Self>) {
        if !self.stopped.is_some_and(|s| s.sides) || !self.is_torn(&path) {
            return;
        }
        let (word, action) = if side == "ours" {
            ("Keep my", "Keep mine")
        } else {
            ("Take their", "Take theirs")
        };
        self.or_ask = (!force).then(|| Ask {
            title: format!("{word} side of {path}?"),
            text: "You have edited this file since the merge stopped. Those edits are lost.".into(),
            action,
            run: AskRun::Take(path.clone(), side),
        });
        self.write(
            "resolve",
            None,
            move |api, chat| api.resolve_file(chat, &path, side, force).map(|()| None),
            cx,
        );
    }

    // The row the keys are on, and what stands beside the list for it.
    pub(super) fn choose(&mut self, path: String, cx: &mut Context<Self>) {
        self.selected = Some(path);
        self.read_places(cx);
        self.read_beside(cx);
        cx.notify();
    }

    fn take_picked(&mut self, side: &'static str, picks: ConflictSide, cx: &mut Context<Self>) {
        if self.pick_all(picks, cx) {
            return;
        }
        if let Some(path) = self.picked() {
            self.take(path, side, false, cx);
        }
    }

    fn ask_abort(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.stopped.filter(|_| self.busy.is_none()) else {
            return;
        };
        let push = self.next.as_ref().and_then(|n| n.push.as_ref());
        let (title, action) = if push.is_some_and(|p| p.state == "conflict") {
            ("Take the pull back?".to_owned(), "Take the pull back")
        } else if s.sides {
            ("Stop the merge and go back?".to_owned(), s.abort)
        } else {
            (format!("Abort the {}?", s.name.to_lowercase()), s.abort)
        };
        self.ask = Some(Ask {
            title,
            text: "The files go back to how they were before it. What you did to solve the conflicts is lost.".into(),
            action,
            run: AskRun::Abort,
        });
        cx.notify();
    }

    // Goes to the line the server refused a commit for.
    fn open_marked(&mut self, m: Marks, cx: &mut Context<Self>) {
        cx.emit(OpenFile {
            path: m.file,
            line: Some(m.line),
        });
    }

    fn ask_marked(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.ask = Some(Ask {
            title: "Commit with the marks of a conflict?".to_owned(),
            text: "Do this only when the text just looks like such marks, as in a manual.".into(),
            action: "Commit Anyway",
            run: AskRun::CommitMarked,
        });
        cx.notify();
    }

    // Ends the stopped operation: `abort` takes it back, `continue` goes on with it once no conflict is left. `force` is
    // the yes to a text with the marks of a conflict in it.
    fn end(&mut self, how: &'static str, force: bool, cx: &mut Context<Self>) {
        let Some(s) = self.stopped else { return };
        let goes_on = how == "continue";
        // The places you chose are written first.
        let places = goes_on && self.all_chosen();
        if goes_on && self.left() > 0 && !places {
            return;
        }
        let done = if goes_on { Done::Continued } else { Done::Aborted };
        let route = format!("{}-{how}", s.op);
        self.write(
            how,
            Some(done(s.name)),
            move |api, chat| {
                Ok(api
                    .git_post_back(chat, &route, json!({ "force": force, "places": places }))?
                    .map(After::Clash))
            },
            cx,
        );
    }

    // The stash entry that a clash left, once no file is in conflict any more.
    fn left_over(&self) -> Option<&String> {
        // Before the status is read, no conflict is known.
        let read = self.status.is_some() && !self.just_stopped;
        let solved = read && self.stopped.is_none() && self.left() == 0;
        self.kept.get(&self.chat)?.last().filter(|_| solved)
    }

    fn open_kept(&mut self, cx: &mut Context<Self>) {
        if let Some(hash) = self.left_over() {
            cx.emit(ShowCopies(Some(format!("stash:{hash}"))));
        }
    }

    // Kept copies says that this one is gone.
    pub fn copy_gone(&mut self, id: &str, cx: &mut Context<Self>) {
        if let (Some(hash), Some(kept)) = (id.strip_prefix("stash:"), self.kept.get_mut(&self.chat)) {
            kept.retain(|k| k != hash);
            cx.notify();
        }
    }

    // Kept copies wrote files, so the line about the last undo is over.
    pub fn copies_wrote(&mut self, cx: &mut Context<Self>) {
        self.undone.remove(&self.chat);
        self.refresh(cx);
    }

    // The files whose changes can be undone, and which of them git has to let go of first, as they are staged whole. Git
    // goes back on nothing in a file with a conflict, and what a stopped merge staged is not the user's.
    fn can_undo(&self) -> (Vec<Row>, Vec<String>) {
        let halts = self.halts();
        let whole = |r: &Row| r.file.staged && !r.half;
        let can = |r: &Row| !r.file.conflict && (!whole(r) || (!halts && r.file.status != "R"));
        let rows: Vec<Row> = self.list().into_iter().filter(can).collect();
        let staged = rows.iter().filter(|r| whole(r)).map(|r| r.file.path.clone()).collect();
        (rows, staged)
    }

    fn ask_undo_all(&mut self, cx: &mut Context<Self>) {
        let (rows, _) = self.can_undo();
        if rows.is_empty() || self.busy.is_some() {
            return;
        }
        let new = rows.iter().any(|r| matches!(r.file.status.as_str(), "?" | "A"));
        let (title, text) = rules::undo_all_ask(rows.len(), new);
        self.ask = Some(Ask {
            title,
            text: text.into(),
            action: "Undo All",
            run: AskRun::Undo(rows.into_iter().map(|r| r.file.path).collect()),
        });
        cx.notify();
    }

    fn undo(&mut self, mut paths: Vec<String>, all: bool, cx: &mut Context<Self>) {
        let (rows, mut staged) = self.can_undo();
        paths.retain(|p| rows.iter().any(|r| r.file.path == *p));
        staged.retain(|p| paths.contains(p));
        if paths.is_empty() || self.busy.is_some() {
            return;
        }
        self.undoing.insert(self.chat.clone(), (paths.clone(), all));
        self.write(
            "undo",
            None,
            move |api, chat| {
                if !staged.is_empty() {
                    api.stage(chat, &staged, false)?;
                }
                let said = api.undo_changes(chat, &paths, all)?;
                Ok(said.undone.map(|copy| After::Undone(copy, false)))
            },
            cx,
        );
    }

    // `force` is the yes to replacing the text of files that changed since.
    fn bring_back(&mut self, force: bool, cx: &mut Context<Self>) {
        let Some((copy, back)) = self.undone.get(&self.chat).cloned() else {
            return;
        };
        self.write(
            "bring back",
            None,
            move |api, chat| {
                let said = api.bring_back(chat, &copy.id, force)?;
                if !said.changed.is_empty() {
                    return Ok(Some(After::Changed(said.changed)));
                }
                Ok(said.undone.map(|copy| After::Undone(copy, !back)))
            },
            cx,
        );
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.ask.take() else { return };
        match ask.run {
            AskRun::Undo(paths) => self.undo(paths, true, cx),
            AskRun::BringBack => self.bring_back(true, cx),
            AskRun::Take(path, side) => self.take(path, side, true, cx),
            AskRun::StageMarked(paths) => self.post("stage", paths, cx),
            AskRun::Abort => self.end("abort", false, cx),
            AskRun::CommitMarked if self.stopped.is_some() => self.end("continue", true, cx),
            AskRun::CommitMarked => self.commit_now(self.sent_push, true, cx),
        }
    }

    // Whether there is something to write a message for: a file with a tick, or the last commit.
    fn can_write(&self) -> bool {
        let git = self.next.as_ref().is_some_and(|n| n.git);
        git && self.busy.is_none() && !self.halts() && (self.amend.is_some() || !self.ticked().is_empty())
    }

    // Puts a message in the box, unless something was typed there meanwhile.
    fn generate(&mut self, cx: &mut Context<Self>) {
        if !self.can_write() {
            return;
        }
        let (api, chat, picked) = (self.api.clone(), self.chat.clone(), self.sends());
        let (asked, amends, before) = (chat.clone(), self.amends(), self.text(cx));
        let amend = amends.is_some();
        self.busy = Some("message");
        self.error = None;
        self.done = None;
        self.unwritten = None;
        cx.notify();
        fetch(
            cx,
            move || api.commit_message(&chat, &picked, amend).map_err(|e| e.to_string()),
            move |c, r, cx| {
                c.busy = None;
                match r {
                    // Written for a box that is gone.
                    _ if c.chat != asked || c.amends() != amends => {}
                    _ if c.text(cx) != before => {}
                    Ok(text) => c.drafted = Some(Draft { text, keys: Keys::End }),
                    Err(e) => c.unwritten = Some(e),
                }
                cx.notify();
            },
        );
    }

    fn text(&self, cx: &App) -> String {
        match &self.drafted {
            Some(d) => d.text.clone(),
            None => self.message.read(cx).value().to_string(),
        }
    }

    // The hash of the commit that is being amended.
    fn amends(&self) -> Option<String> {
        self.amend.as_ref().map(|a| a.hash.clone())
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        self.commit_then(false, cx);
    }

    // Without a message it is written first, and the next press commits.
    fn commit_then(&mut self, push: bool, cx: &mut Context<Self>) {
        if !self.can_write() {
            return;
        }
        if self.text(cx).trim().is_empty() {
            return self.generate(cx);
        }
        self.commit_now(push, false, cx);
    }

    // `force` is the yes to a text with the marks of a conflict in it.
    fn commit_now(&mut self, push: bool, force: bool, cx: &mut Context<Self>) {
        if !self.can_write() {
            return;
        }
        let (text, amend, picked) = (self.text(cx), self.amends(), self.sends());
        let sending = (text.clone(), amend.clone());
        let push = push && self.next.as_ref().is_some_and(|n| n.remote);
        self.sent_push = push;
        self.write(
            "commit",
            None,
            move |api, chat| {
                if let Some(hash) = &amend {
                    amend::still_last(api, chat, hash)?;
                }
                api.commit(chat, &text, &picked, amend.is_some(), force)?;
                let refused = push.then(|| api.start_push(chat, false).err()).flatten();
                Ok(refused.map(|e| After::Refused("push", e.to_string())))
            },
            cx,
        );
        self.sending = Some(sending);
    }

    // The changed files, each once, with those in conflict first.
    fn list(&self) -> Vec<Row> {
        let mut rows = self.status.as_ref().map_or(vec![], |s| ticks::rows(&s.files));
        rows.sort_by_key(|r| !r.file.conflict);
        rows
    }

    // Those of them that show. A file in conflict always does.
    fn listed(&self) -> Vec<Row> {
        let sift = &self.beside.cards.sift;
        let mut rows = self.list();
        rows.retain(|r| r.file.conflict || sift.shows(&r.file.path));
        rows
    }

    fn ticks_of(&self, rows: &[Row]) -> Vec<Tick> {
        let untouched = Ticks::default();
        let ticks = self.ticks.get(&self.chat).unwrap_or(&untouched);
        ticks.some(rows, &self.list(), self.halts())
    }

    fn sends(&self) -> Picked {
        let rows = self.list();
        ticks::sent(&rows, &self.ticks_of(&rows))
    }

    // The paths that go into the commit.
    fn ticked(&self) -> Vec<String> {
        let Picked { files, parts } = self.sends();
        files.into_iter().chain(parts).collect()
    }

    // The tick of a changed file. While git waits for conflicts it is git's own staging, so a part of one counts.
    // The lines a file gained and lost.
    pub fn lines_of(&self, path: &str) -> (usize, usize) {
        self.lines.get(path).copied().unwrap_or_default()
    }

    // The commits of the branch, else its latest.
    pub fn recent(&self) -> &[RecentCommit] {
        self.next.as_ref().map_or(&[], |n| &n.recent)
    }

    // As a click on its row.
    pub fn open_file(&mut self, path: String, cx: &mut Context<Self>) {
        self.beside.cards.sift.reveal(&path);
        self.choose(path.clone(), cx);
        if self.is_torn(&path) && !self.by_places() {
            self.open_torn(path, cx);
        }
    }

    pub fn tick_of(&self, path: &str) -> Option<Tick> {
        if self.halts() {
            return Some(Tick::Half);
        }
        let rows = self.list();
        let at = rows.iter().position(|r| r.file.path == path)?;
        self.ticks_of(&rows).get(at).copied()
    }

    // A change of the file was left out or put in, so git's staging says what goes in. Called before that is read.
    pub fn part_changed(&mut self, path: &str) {
        if !self.halts() {
            let rows = self.list();
            self.ticks.entry(self.chat.clone()).or_default().part(path, &rows);
        }
    }

    // While git waits for conflicts a tick tells it that the file is solved.
    fn tick(&mut self, path: String, cx: &mut Context<Self>) {
        let rows = self.list();
        if self.halts() {
            let on = rows.iter().any(|r| r.file.path == path && r.file.staged && !r.half);
            return self.stage(vec![path], !on, cx);
        }
        self.ticks.entry(self.chat.clone()).or_default().flip(&path, &rows);
        cx.notify();
    }

    // The files that show. The others keep their ticks.
    fn tick_all(&mut self, cx: &mut Context<Self>) {
        let (rows, shown) = (self.list(), self.listed());
        if self.halts() {
            let on = ticks::heading(&self.ticks_of(&shown)) == Tick::On;
            return self.stage(shown.into_iter().map(|r| r.file.path).collect(), !on, cx);
        }
        let ticks = self.ticks.entry(self.chat.clone()).or_default();
        if shown.len() == rows.len() {
            ticks.flip_all(&rows);
        } else {
            ticks.flip_some(&shown, &rows);
        }
        cx.notify();
    }

    // The rows in screen order. A folded list is one row, its heading, which has no path.
    fn rows(&self) -> Vec<String> {
        let paths: Vec<String> = self.listed().into_iter().map(|r| r.file.path).collect();
        if self.open || paths.is_empty() {
            paths
        } else {
            vec![String::new()]
        }
    }

    fn fold(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        if self.selected.is_some() {
            self.selected = self.rows().into_iter().next();
            self.reveal.ask();
        }
        cx.notify();
    }

    fn fold_list(&mut self, _: &FoldList, _: &mut Window, cx: &mut Context<Self>) {
        if self.open && self.picked().is_some() {
            self.fold(false, cx);
        }
    }

    fn open_list(&mut self, _: &OpenList, _: &mut Window, cx: &mut Context<Self>) {
        if !self.open && self.picked().is_some() {
            self.fold(true, cx);
        }
    }

    fn step_row(&mut self, by: isize, cx: &mut Context<Self>) {
        let rows = self.rows();
        let at = self.selected.as_ref().and_then(|s| rows.iter().position(|r| r == s));
        let Some(next) = rules::step_to(rows.len(), at, by) else {
            return;
        };
        self.reveal.ask();
        self.choose(rows[next].clone(), cx);
    }

    // The row the keys act on, while it is still in the list.
    fn picked(&self) -> Option<String> {
        self.selected.clone().filter(|s| self.rows().contains(s))
    }

    fn show_diff(&mut self, _: &ShowDiff, _: &mut Window, cx: &mut Context<Self>) {
        match self.picked() {
            Some(path) if path.is_empty() => self.fold(true, cx),
            Some(path) if self.is_torn(&path) && !self.by_places() => self.open_torn(path, cx),
            // The change shows already, and the editor has it with a button at each part.
            Some(path) if !self.halts() => cx.emit(OpenDiff { path, stay: false }),
            Some(_) => {}
            None => {}
        }
    }

    // Ticks the row, or takes the tick away, and goes on to the next one.
    fn tick_file(&mut self, _: &TickFile, _: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.picked().filter(|_| self.busy.is_none()) else {
            return;
        };
        if path.is_empty() {
            return self.tick_all(cx);
        }
        // The keys stay on it while a question may come.
        if !self.is_torn(&path) {
            self.step_row(1, cx);
        }
        self.tick(path, cx);
    }

    fn undo_file(&mut self, _: &UndoFile, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.picked() {
            self.undo(vec![path], false, cx);
        }
    }

    fn write_message(&mut self, _: &WriteMessage, window: &mut Window, cx: &mut Context<Self>) {
        // Without changes the box does not show.
        if self.message.focus_handle(cx).is_rendered(window) {
            self.message.update(cx, |m, cx| m.focus(window, cx));
        }
    }

    fn abort_or_amend(&mut self, _: &AbortOrAmend, window: &mut Window, cx: &mut Context<Self>) {
        if self.stopped.is_some() {
            self.ask_abort(cx);
        } else if self.amend.is_some() {
            self.write_message(&WriteMessage, window, cx);
        } else {
            self.start_amend(cx);
        }
    }

    // Escape on the list, which means nothing here without an amend.
    fn escape(&mut self, _: &CancelAmend, window: &mut Window, cx: &mut Context<Self>) {
        if self.amend.is_some() {
            self.cancel_amend(window, cx);
        } else {
            cx.propagate();
        }
    }

    // Why the status could not be read.
    fn unread(&self) -> Option<String> {
        self.unread.as_ref().map(|e| format!("Could not read the changes: {e}"))
    }

    #[cfg(test)]
    pub fn message_box(&self) -> Entity<TextareaState> {
        self.message.clone()
    }

    #[cfg(test)]
    pub fn put_change(&mut self, path: &str, cx: &mut Context<Self>) {
        let file = json!({ "path": path, "status": "M", "staged": false });
        self.status = serde_json::from_value(json!({ "branch": "main", "files": [file] })).ok();
        self.next = serde_json::from_value(json!({ "git": true })).ok();
        cx.notify();
    }

    // What a chat reads of it.
    pub fn page_text(&self, cx: &App) -> String {
        let ticked = self.ticked();
        let mut left = self.rows_paths();
        left.retain(|p| !ticked.contains(p));
        let form = self.form_state(cx);
        let wrote = |k: &str| {
            let text = form.as_ref().and_then(|f| f[k].as_str());
            text.unwrap_or_default().to_owned()
        };
        let step = self.step(cx).filter(|_| form.is_none());
        let said = step.map_or(String::new(), |s| {
            [Some(s.title), s.under]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(". ")
        });
        PageText::new("Source control")
            .fact("Branch", self.status.as_ref().map_or("", |s| &s.branch))
            .fact("Next step", said)
            .fact("New pull request", wrote("title"))
            .fact("What it does", wrote("text"))
            .fact("Refused", wrote("refused"))
            .fact("Selected file", self.selected.as_deref().unwrap_or_default())
            .fact("Commit message", self.text(cx))
            .list("Goes into the commit", ticked)
            .list("Left out", left)
            .text
    }

    fn rows_paths(&self) -> Vec<String> {
        self.list().into_iter().map(|r| r.file.path).collect()
    }

    pub fn bridge_state(&self, cx: &App) -> serde_json::Value {
        let sends = self.sends();
        let step = self.step(cx);
        json!({
            "branch": self.status.as_ref().map(|s| &s.branch),
            "files": self.rows_paths(),
            "ticked": sends.files,
            "half": sends.parts,
            "box": step.as_ref().map(|s| &s.title),
            "under": step.as_ref().and_then(|s| s.under.as_ref()),
            "buttons": step.map(|s| [s.main, s.second].into_iter().flatten().map(|p| p.0).collect::<Vec<_>>()),
            "also": self.also(cx).map(|a| [a.title, a.press.0.to_owned()]),
            "pull": self.form_state(cx),
            "selected": self.selected,
            "open": self.open,
            "error": self.error.as_ref().map(|e| e.line.clone()).or_else(|| self.unread()),
            "errorText": self.error.as_ref().and_then(|e| e.raw.as_deref()),
            "done": self.done.map(rules::done_text),
            "busy": self.busy,
            "amend": self.amend.as_ref().map(|a| &a.title),
            "noAmend": self.last.blocked,
            "message": self.text(cx),
            "unwritten": self.unwritten,
            "kept": self.left_over(),
            "alsoCommits": self.also_commits(),
            "ask": self.ask.as_ref().map(|a| &a.title),
            "unpushed": self.next.as_ref().map(|n| n.unpushed),
            "lastFetch": self.last_fetch,
        })
    }
}
