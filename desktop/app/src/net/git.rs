// The `/api/git/` routes: blame for the editor, and status, stage, commit, the graph and compare for Source Control.
use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::api::{reply_text, wrote};
use super::{Api, NetResult};

// A message and a commit take longer than other requests: a model writes the one, and hooks run in the other.
const SLOW: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BlameHunk {
    pub hash: String,
    pub start: usize,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BlameCommit {
    pub author: String,
    #[serde(default)]
    pub email: String,
    pub at: f64,
    #[serde(default)]
    pub subject: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GitBlame {
    pub hunks: Vec<BlameHunk>,
    pub commits: HashMap<String, BlameCommit>,
    pub me: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GitFile {
    pub path: String,
    pub status: String,
    pub staged: bool,
    #[serde(default)]
    pub conflict: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GitStatus {
    pub branch: String,
    #[serde(default)]
    pub ahead: i64,
    #[serde(default)]
    pub behind: i64,
    pub files: Vec<GitFile>,
    pub prepared: Option<String>,
    #[serde(default)]
    pub outside: GitOutside,
    // The files that are staged in part.
    #[serde(default)]
    pub parts: HashMap<String, GitPart>,
}

// How many changes of a file go into a commit, and how many it has.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct GitPart {
    #[serde(rename = "in")]
    pub goes: usize,
    pub of: usize,
}

// A push the server runs: `running`, `done`, `stopped`, or why nothing was sent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GitPush {
    pub id: u64,
    pub state: String,
    pub commits: usize,
    pub branch: String,
    // What was printed: the last line while it runs, the last ones once it failed.
    pub line: Option<String>,
    pub tail: Option<String>,
    // Others' commits that are in the way, and the first name when all are from one person.
    pub theirs: Option<usize>,
    pub by: Option<String>,
    // The stash entry with the changes that did not fit after the pull.
    pub kept: Option<String>,
    // What comes after it: `pr`, `open-pr`, `live`, `signin` or `chat`.
    pub leads: Option<String>,
    pub pr: Option<u64>,
    // `pr` is merged into `base`, which is the default branch otherwise.
    pub merged: bool,
    pub base: Option<String>,
}

// The title and text the server wrote for a pull request of the branch.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PullText {
    pub title: String,
    pub body: String,
    pub branch: String,
    #[serde(default)]
    pub base: String,
}

// The number of the open pull request, or why GitHub refused it and whether signing in helps.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct OpenedPull {
    pub pr: Option<u64>,
    pub why: String,
    pub signin: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UnpushedCommit {
    pub hash: String,
    pub subject: String,
    pub at: f64,
    pub author: String,
    pub mine: bool,
    pub files: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RecentCommit {
    pub hash: String,
    pub subject: String,
    pub at: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GitNext {
    // False in a folder without git.
    pub git: bool,
    pub remote: bool,
    pub operation: Option<String>,
    pub unpushed: usize,
    // The newest of them.
    pub commits: Vec<UnpushedCommit>,
    // What the branch has over the default one, else its latest commits.
    pub recent: Vec<RecentCommit>,
    pub push: Option<GitPush>,
}

// What goes into a commit: `files` whole, and `parts` as they are staged.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picked {
    pub files: Vec<String>,
    pub parts: Vec<String>,
}

// Files outside the chat's folder that are staged or in conflict, named from the folder (`../a.ts`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GitOutside {
    #[serde(default)]
    pub staged: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GitRevFile {
    pub exists: bool,
    #[serde(default)]
    pub binary: bool,
    #[serde(default)]
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GraphRef {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GraphCommit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub at: f64,
    pub subject: String,
    #[serde(default)]
    pub refs: Vec<GraphRef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GraphPage {
    pub commits: Vec<GraphCommit>,
    // Older ones follow.
    #[serde(default)]
    pub more: bool,
    #[serde(default)]
    pub head: String,
    #[serde(default)]
    pub upstream: Option<String>,
    #[serde(default, rename = "lastFetch")]
    pub last_fetch: Option<f64>,
    // The address of the remote `origin`.
    #[serde(default)]
    pub origin: Option<String>,
    // The current branch's commits that no remote branch has.
    #[serde(default)]
    pub local: Vec<String>,
    // A merge, rebase, cherry-pick or revert that stopped halfway, under git's name for it.
    #[serde(default)]
    pub operation: Option<String>,
}

// Which side of a place in a stopped merge is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConflictSide {
    Ours,
    Theirs,
    Both,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum ConflictPart {
    Place {
        place: usize,
        ours: Vec<String>,
        theirs: Vec<String>,
        at: usize,
        pick: Option<ConflictSide>,
    },
    Lines {
        lines: Vec<String>,
        at: usize,
    },
}

// places: it is solved place by place. whole: one side removed it or it is no text. edited: solved by hand. odd: only the
// editor can show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConflictKind {
    Places,
    Whole,
    Edited,
    Odd,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ConflictFile {
    pub path: String,
    pub ours: String,
    pub theirs: String,
    // Of the text the places are in. A choice for another text is refused.
    pub hash: String,
    pub parts: Vec<ConflictPart>,
    pub kind: ConflictKind,
    pub pick: Option<ConflictSide>,
    // The side that removed it.
    pub gone: Option<ConflictSide>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ConflictRow {
    pub path: String,
    pub left: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ConflictState {
    pub ours: String,
    pub theirs: String,
    pub files: Vec<ConflictRow>,
    pub outside: usize,
}

// A file of a commit against its first parent.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CommitFile {
    pub path: String,
    // Its old name when the commit renamed it.
    pub from: Option<String>,
    // Git's letter, and `?` for a file a stash holds that git did not track.
    pub status: String,
    pub add: usize,
    pub del: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CommitDetails {
    // The whole message, its title included.
    pub message: String,
    #[serde(default)]
    pub parents: Vec<String>,
    pub files: Vec<CommitFile>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DiffFile {
    pub path: String,
    pub additions: usize,
    pub deletions: usize,
    // The older side does not have it.
    #[serde(default)]
    pub new: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Compared {
    pub files: Vec<DiffFile>,
    // The patch of all of them; empty for the files on disk.
    #[serde(default)]
    pub diff: String,
    // The merge base a three-dot compare started from.
    pub from: Option<String>,
    // The commit `b` names; none for the files on disk.
    pub to: Option<String>,
}

// The user's own changes that git set aside for a pull and could not put back without conflicts.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Clash {
    // What git said.
    #[serde(rename = "clash")]
    pub said: String,
    // The hash of the stash entry that still has them, when the files have them too.
    pub kept: Option<String>,
}

// A copy the server kept before an undo, and the files in it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Undone {
    pub id: String,
    pub files: Vec<String>,
}

// What an undo, or bringing one back, answers. `undone` is missing when no file changed. `changed` names the files that
// have other text by now, and then nothing was written.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UndoReply {
    pub undone: Option<Undone>,
    pub changed: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyKind {
    Undo,
    Chat,
    Pull,
    Terminal,
}

// A kept copy as the list has it, with how many files. Without `until` it stays until it is removed.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct KeptCopy {
    pub id: String,
    pub kind: CopyKind,
    pub title: String,
    pub at: f64,
    pub until: Option<f64>,
    pub files: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyState {
    // As the undo left it, so it can come back.
    Ready,
    // It has other text since.
    Changed,
    // The text of the copy is in it already.
    There,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CopyFile {
    pub path: String,
    pub state: CopyState,
    #[serde(default)]
    pub add: usize,
    #[serde(default)]
    pub del: usize,
    #[serde(default)]
    pub binary: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CopyPage {
    pub kind: CopyKind,
    pub title: String,
    pub at: f64,
    pub until: Option<f64>,
    // The chat or folder its files go back to, when that is not this one.
    #[serde(rename = "where")]
    pub place: Option<String>,
    // How many files have text that is only in the copy.
    pub lost: usize,
    pub files: Vec<CopyFile>,
}

// The file now and in the copy; once the text is there, the last commit and the copy.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CopyText {
    pub old: String,
    pub new: String,
    pub binary: bool,
}

impl Api {
    fn git_get<T: for<'de> Deserialize<'de>>(&self, chat: &str, route: &str, query: &[(&str, &str)]) -> NetResult<T> {
        let mut q = vec![("chat", chat)];
        q.extend_from_slice(query);
        let url = self.url(&format!("/api/git/{route}"), &q);
        Ok(serde_json::from_str(&self.get_text(&url)?)?)
    }

    // What the form of a new pull request starts with. A model writes it.
    pub fn pull_text(&self, chat: &str) -> NetResult<PullText> {
        let url = self.url("/api/git/pull-text", &[("chat", chat)]);
        let config = self.agent.get(&url).config().http_status_as_error(false);
        let got = config.timeout_global(Some(SLOW)).build().call()?;
        Ok(serde_json::from_str(&reply_text(got)?)?)
    }

    pub fn open_pull(&self, chat: &str, body: Value) -> NetResult<OpenedPull> {
        Ok(serde_json::from_value(self.git_post_for(
            Some(SLOW),
            chat,
            "open-pull",
            body,
        )?)?)
    }

    // A git write; a refusal answers with the server's error text.
    pub fn git_post(&self, chat: &str, route: &str, body: Value) -> NetResult<()> {
        self.git_post_value(chat, route, body).map(|_| ())
    }

    // A pull, with how many commits came in. A server from before 23 Dec 2026 does not say.
    pub fn pull(&self, chat: &str, route: &str, body: Value) -> NetResult<(Option<Clash>, Option<i64>)> {
        let said = self.git_post_value(chat, route, body)?;
        let count = said["pulled"].as_i64();
        Ok((serde_json::from_value(said).ok(), count))
    }

    // The end of a merge.
    pub fn git_post_back(&self, chat: &str, route: &str, body: Value) -> NetResult<Option<Clash>> {
        Ok(serde_json::from_value(self.git_post_value(chat, route, body)?).ok())
    }

    fn git_post_value(&self, chat: &str, route: &str, body: Value) -> NetResult<Value> {
        self.git_post_for(None, chat, route, body)
    }

    fn git_post_for(&self, wait: Option<Duration>, chat: &str, route: &str, body: Value) -> NetResult<Value> {
        let url = self.url(&format!("/api/git/{route}"), &[("chat", chat)]);
        let mut config = self.agent.post(&url).config().http_status_as_error(false);
        if wait.is_some() {
            config = config.timeout_global(wait);
        }
        let sent = config
            .build()
            .header("content-type", "application/json")
            .send(body.to_string());
        let text = reply_text(wrote(sent)?)?;
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    // Undoes the changes of these files. The server keeps a copy first, which `all` names.
    pub fn undo_changes(&self, chat: &str, paths: &[String], all: bool) -> NetResult<UndoReply> {
        let said = self.git_post_value(chat, "discard", json!({ "paths": paths, "all": all }))?;
        Ok(serde_json::from_value(said)?)
    }

    pub fn bring_back(&self, chat: &str, id: &str, force: bool) -> NetResult<UndoReply> {
        let said = self.git_post_value(chat, "bring-back", json!({ "id": id, "force": force }))?;
        Ok(serde_json::from_value(said)?)
    }

    pub fn git_status(&self, chat: &str) -> NetResult<GitStatus> {
        self.git_get(chat, "status", &[])
    }

    pub fn git_next(&self, chat: &str) -> NetResult<GitNext> {
        self.git_get(chat, "next", &[])
    }

    // How the push goes, which costs the server no run of git.
    pub fn push_now(&self, chat: &str) -> NetResult<Option<GitPush>> {
        #[derive(Deserialize)]
        struct Now {
            push: Option<GitPush>,
        }
        self.git_get::<Now>(chat, "push", &[]).map(|n| n.push)
    }

    // Starts a push, which the server runs by itself. With `pull` what others pushed comes in first.
    pub fn start_push(&self, chat: &str, pull: bool) -> NetResult<()> {
        self.git_post(chat, "push", json!({ "start": true, "pull": pull }))
    }

    pub fn stop_push(&self, chat: &str, id: u64) -> NetResult<()> {
        self.git_post(chat, &format!("output/stop?id={id}"), json!({}))
    }

    pub fn start_git(&self, chat: &str) -> NetResult<()> {
        self.git_post(chat, "init", json!({}))
    }

    pub fn copies(&self, chat: &str) -> NetResult<Vec<KeptCopy>> {
        #[derive(Deserialize)]
        struct Listed {
            copies: Vec<KeptCopy>,
        }
        Ok(self.git_get::<Listed>(chat, "copies", &[])?.copies)
    }

    pub fn copy(&self, chat: &str, id: &str) -> NetResult<CopyPage> {
        self.git_get(chat, "copy", &[("id", id)])
    }

    pub fn copy_text(&self, chat: &str, id: &str, path: &str) -> NetResult<CopyText> {
        self.git_get(chat, "copy-file", &[("id", id), ("path", path)])
    }

    // `over` are the files that changed since and are to be replaced.
    pub fn copy_back(&self, chat: &str, id: &str, paths: &[String], over: &[String]) -> NetResult<UndoReply> {
        let body = json!({ "id": id, "paths": paths, "over": over });
        Ok(serde_json::from_value(self.git_post_value(chat, "copy-back", body)?)?)
    }

    pub fn copy_remove(&self, chat: &str, id: &str) -> NetResult<()> {
        self.git_post(chat, "copy-remove", json!({ "id": id }))
    }

    // The file at a commit, or at `INDEX` for its staged text.
    pub fn rev_file(&self, chat: &str, rev: &str, path: &str) -> NetResult<GitRevFile> {
        self.git_get(chat, "file", &[("rev", rev), ("path", path)])
    }

    // The file's commits, newest first, following renames.
    pub fn file_log(&self, chat: &str, path: &str, limit: usize) -> NetResult<GraphPage> {
        let limit = limit.to_string();
        self.git_get(chat, "log", &[("path", path), ("limit", &limit)])
    }

    // `all` has the commits of every branch, else those of the current one.
    pub fn graph(&self, chat: &str, skip: usize, limit: usize, all: bool) -> NetResult<GraphPage> {
        let (skip, limit) = (skip.to_string(), limit.to_string());
        let scope = if all { "all" } else { "current" };
        self.git_get(chat, "graph", &[("skip", &skip), ("limit", &limit), ("scope", scope)])
    }

    // The files a merge has stopped on, and one of them with its places.
    pub fn conflicts(&self, chat: &str) -> NetResult<ConflictState> {
        self.git_get(chat, "conflicts", &[])
    }

    pub fn conflict(&self, chat: &str, path: &str) -> NetResult<ConflictFile> {
        self.git_get(chat, "conflict", &[("path", path)])
    }

    // Keeps a side of one place, or of all of them without a place. No side takes the choice back.
    pub fn pick_side(
        &self,
        chat: &str,
        f: &ConflictFile,
        place: Option<usize>,
        side: Option<ConflictSide>,
    ) -> NetResult<ConflictFile> {
        let mut body = json!({ "path": f.path, "hash": f.hash, "side": side });
        if let Some(place) = place {
            body["place"] = json!(place);
        }
        Ok(serde_json::from_value(self.git_post_value(chat, "pick-side", body)?)?)
    }

    // The commits whose message has the words, newest first; `author:`, `file:` and `sha:` look elsewhere.
    pub fn search_commits(&self, chat: &str, words: &str, skip: usize, limit: usize) -> NetResult<GraphPage> {
        let (skip, limit) = (skip.to_string(), limit.to_string());
        self.git_get(chat, "search", &[("q", words), ("skip", &skip), ("limit", &limit)])
    }

    // A commit's whole message and its files. `rev` is a hash, of four letters or more.
    pub fn commit_details(&self, chat: &str, rev: &str) -> NetResult<CommitDetails> {
        self.git_get(chat, "details", &[("hash", rev)])
    }

    // The files changed from `a` to `b`; `three` compares from their merge base.
    pub fn compare(&self, chat: &str, a: &str, b: &str, three: bool) -> NetResult<Compared> {
        let mode = if three { "3" } else { "2" };
        self.git_get(chat, "compare", &[("a", a), ("b", b), ("mode", mode)])
    }

    pub fn stage(&self, chat: &str, paths: &[String], on: bool) -> NetResult<()> {
        self.git_post(chat, if on { "stage" } else { "unstage" }, json!({ "paths": paths }))
    }

    // Takes one side of a file in conflict, `ours` or `theirs`, and stages it.
    pub fn resolve_file(&self, chat: &str, path: &str, side: &str, force: bool) -> NetResult<()> {
        self.git_post(
            chat,
            "resolve-file",
            json!({ "path": path, "side": side, "force": force }),
        )
    }

    pub fn commit(&self, chat: &str, message: &str, picked: &Picked, amend: bool, force: bool) -> NetResult<()> {
        let body = json!({
            "message": message, "files": picked.files, "parts": picked.parts, "amend": amend, "force": force,
        });
        self.git_post_for(Some(SLOW), chat, "commit", body).map(|_| ())
    }

    // A commit message the server writes for what is picked, with `amend` for the last commit together with it.
    pub fn commit_message(&self, chat: &str, picked: &Picked, amend: bool) -> NetResult<String> {
        let body = json!({ "files": picked.files, "parts": picked.parts, "amend": amend });
        let v = self.git_post_for(Some(SLOW), chat, "commit-message", body)?;
        Ok(v["message"].as_str().unwrap_or_default().to_owned())
    }

    // Writes `content` as the file's staged text.
    pub fn stage_hunk(&self, chat: &str, path: &str, content: &str, stage: bool) -> NetResult<()> {
        let route = if stage { "stage-hunk" } else { "unstage-hunk" };
        self.git_post(chat, route, json!({ "path": path, "content": content }))
    }

    pub fn blame(&self, chat: &str, path: &str) -> NetResult<GitBlame> {
        let url = self.url("/api/git/blame", &[("chat", chat), ("path", path)]);
        Ok(serde_json::from_str(&self.get_text(&url)?)?)
    }
}
