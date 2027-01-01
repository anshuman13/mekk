// A review from the first file to Approve, against a small server that keeps it as the real one does.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::{Context, Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, WindowAppearance, px, size};
use serde_json::{Value, json};

use super::Pulls;
use super::diff::Under;
use super::one::View;
use crate::diff::{CardItem, Sifts};
use crate::net::Api;
use crate::protocol::parse_message;
use crate::shell::wake;
use crate::sidebar::Page;
use crate::store::{Changed, Store};
use crate::theme::Theme;

// The pull request as the server has it, the writes with their chat, and what goes wrong.
struct Repo {
    detail: Value,
    writes: Vec<(String, String, Value)>,
    away: bool,
}

type Shared = Arc<Mutex<Repo>>;

const LONG: usize = 200;

fn detail(sha: &str) -> Value {
    let long: String = (1..=LONG).map(|n| format!("+line {n}\n")).collect();
    let diff = format!(
        "diff --git a/src/pay.ts b/src/pay.ts\n--- a/src/pay.ts\n+++ b/src/pay.ts\n@@ -8,2 +8,3 @@\n one\n+two\n three\n\
         diff --git a/src/long.ts b/src/long.ts\n--- /dev/null\n+++ b/src/long.ts\n@@ -0,0 +1,{LONG} @@\n{long}"
    );
    json!({
        "sha": sha, "title": "Sell gift cards", "author": "Alan", "url": "https://github.com/o/r/pull/7", "base": "main",
        "state": "OPEN", "body": "Buy one.", "checks": [], "reviews": [], "commits": [], "diff": diff,
        "files": [
            { "path": "src/pay.ts", "additions": 1, "deletions": 0, "hash": "a" },
            { "path": "src/long.ts", "additions": LONG, "deletions": 0, "hash": "b" },
        ],
        "threads": [{
            "id": "T1", "path": "src/pay.ts", "line": 8, "side": "RIGHT", "solved": false, "outdated": false, "first": 1,
            "comments": [{ "author": "Grace", "text": "Why?", "at": "" }],
        }],
        "review": {
            "sha": sha, "changed": 1, "mine": false, "line": "Alan asks for your review", "button": { "act": "read", "label": "Read the changes" },
            "merge": { "stops": false, "text": "All checks passed.", "way": "squash" }, "also": null, "read": [], "opened": [], "newer": null, "text": "", "comments": [], "summary": "",
            "approve": { "title": "Approve without reading it?", "text": "You have opened none of the 2 files." },
            "failed": null, "sent": null, "rows": { "checks": "", "comments": "1", "agent": null },
        },
    })
}

fn keep(repo: &mut Repo, act: &str, body: &Value) {
    let away = std::mem::take(&mut repo.away);
    let review = &mut repo.detail["review"];
    match act {
        "mark" if body["as"] == "read" => {
            review["read"].as_array_mut().unwrap().push(body["path"].clone());
            if review["read"].as_array().unwrap().len() == 2 {
                review["approve"] = Value::Null;
            }
        }
        "comment" => {
            let mut new = body.clone();
            new["where"] = json!("pay.ts, line 9");
            new["note"] = json!("Not sent yet");
            review["comments"].as_array_mut().unwrap().push(new);
        }
        "text" => review["text"] = body["text"].clone(),
        "seen" => review["newer"] = Value::Null,
        "send" if away => {
            review["text"] = body["text"].clone();
            review["failed"] = json!({ "why": "away", "text": "GitHub does not answer.", "event": body["event"] });
        }
        "send" => {
            review["failed"] = Value::Null;
            review["text"] = json!("");
            review["comments"] = json!([]);
            review["sent"] = json!({ "event": body["event"], "at": 1, "sha": body["sha"] });
        }
        _ => {}
    }
}

fn answer(stream: TcpStream, repo: &Shared) {
    let mut from = BufReader::new(stream);
    let mut first = String::new();
    from.read_line(&mut first).unwrap();
    let mut length = 0;
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).unwrap_or_default() == 0 || line.trim().is_empty() {
            break;
        }
        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).unwrap();
    let url = first.split_whitespace().nth(1).unwrap_or_default().to_owned();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let mut repo = repo.lock().unwrap();
    let reply = match path.strip_prefix("/api/gh/pr/7").unwrap_or(path) {
        "/api/gh/pulls" => json!({ "pulls": [{
            "number": 7, "title": "Sell gift cards", "author": "Alan", "branch": "b", "draft": false, "review": "",
            "checks": "none", "updatedAt": "", "url": "", "reviewRequested": true, "dir": "/repo", "group": "review",
        }] }),
        "" => repo.detail.clone(),
        "/head" => json!({ "sha": repo.detail["sha"], "changed": repo.detail["review"]["changed"] }),
        act => {
            let act = act.trim_start_matches('/').to_owned();
            let body: Value = serde_json::from_slice(&body).unwrap_or_default();
            keep(&mut repo, &act, &body);
            let chat = query
                .split('&')
                .find_map(|q| q.strip_prefix("chat="))
                .unwrap_or_default();
            repo.writes.push((act, chat.to_owned(), body));
            repo.detail["review"].clone()
        }
    };
    let reply = reply.to_string();
    let head = format!(
        "HTTP/1.1 200 X\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
        reply.len()
    );
    let _ = from.get_mut().write_all((head + &reply).as_bytes());
}

fn opened(s: &mut Store, chat: &str, cx: &mut Context<Store>) {
    let live = json!({ "type": "live", "chats": [{ "id": chat, "cwd": "/repo" }] });
    s.chats.apply(parse_message(&live.to_string()).expect("message"));
    let init = json!({ "type": "init", "state": { "session": { "id": chat }, "events": [] } });
    s.chats.apply(parse_message(&init.to_string()).expect("message"));
    cx.emit(Changed::all());
}

struct Desk<'a> {
    repo: Shared,
    store: Entity<Store>,
    page: Entity<Pulls>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Desk<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let repo = Arc::new(Mutex::new(Repo {
            detail: detail("one"),
            writes: vec![],
            away: false,
        }));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let api = Api::new(&format!("http://{}", listener.local_addr().unwrap()));
        let served = repo.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                answer(stream.unwrap(), &served);
            }
        });
        let store = cx.update(|cx| {
            gpui_kit::init(cx);
            super::init(cx);
            cx.set_global(crate::settings::prefs::Prefs::default());
            Theme::follow(WindowAppearance::Dark, cx);
            Store::connect(Api::new("http://127.0.0.1:9"), "", cx)
        });
        cx.update(|cx| {
            wake::stand(true, true, cx);
            wake::showing(Page::GitHub, false, cx);
        });
        store.update(cx, |s, cx| {
            s.unplug();
            opened(s, "c1", cx);
        });
        let held = store.clone();
        let (page, cx) = cx.add_window_view(|_, cx| Pulls::new(api, held, cx));
        cx.simulate_resize(size(px(1000.), px(700.)));
        page.update(cx, |p, cx| p.load(false, cx));
        cx.run_until_parked();
        // As a press on its row.
        cx.update(|window, cx| {
            page.update(cx, |p, cx| {
                let at = p.at("/repo", 7, cx);
                p.read(at, window, cx)
            })
        });
        cx.run_until_parked();
        Self { repo, store, page, cx }
    }

    fn go(&mut self, view: View) {
        let page = self.page.clone();
        self.cx
            .update(|window, cx| page.update(cx, |p, cx| p.go(view, window, cx)));
        self.cx.run_until_parked();
    }

    fn review(&mut self) {
        let page = self.page.clone();
        self.cx
            .update(|window, cx| page.update(cx, |p, cx| p.open_review(window, cx)));
        self.cx.run_until_parked();
    }

    fn click(&mut self, what: &'static str) {
        let at = self.cx.debug_bounds(what).expect(what).center();
        self.cx.simulate_click(at, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn state(&mut self, key: &str) -> Value {
        self.page.read_with(self.cx, |p, _| p.bridge_state())[key].clone()
    }

    fn sent(&self, act: &str) -> Vec<Value> {
        let repo = self.repo.lock().unwrap();
        (repo.writes.iter())
            .filter(|w| w.0 == act)
            .map(|w| w.2.clone())
            .collect()
    }
}

#[gpui_kit::test]
fn a_comment_stands_under_its_line(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.keys("enter");
    assert_eq!(desk.state("view"), "diff");
    desk.click("line-0-9");
    assert_eq!(desk.state("writing"), true);
    desk.cx.simulate_input("In one step");
    desk.keys("escape");
    assert_eq!((desk.state("writing"), desk.sent("comment").len()), (json!(false), 0));
    // What was typed is still there.
    desk.click("line-0-9");
    desk.keys("cmd-enter");
    let sent = desk.sent("comment").pop().expect("a comment");
    let of = |k: &str| sent[k].clone();
    assert_eq!(
        [of("path"), of("line"), of("side"), of("quote"), of("text"), of("sha")],
        [
            json!("src/pay.ts"),
            json!(9),
            json!("RIGHT"),
            json!("two"),
            json!("In one step"),
            json!("one")
        ]
    );
    let id = of("id").as_str().unwrap().to_owned();
    let items = desk.page.read_with(desk.cx, |p, _| p.one.cards.items.clone());
    let own: Vec<_> = items
        .iter()
        .filter(|i| matches!(i, CardItem::Line(0, _) | CardItem::Own(..)))
        .collect();
    let want = [
        CardItem::Line(0, 0),
        CardItem::Own(0, Under::Thread("T1".into())),
        CardItem::Line(0, 1),
        CardItem::Own(0, Under::Mine(id)),
        CardItem::Line(0, 2),
    ];
    assert_eq!(own, want.iter().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_file_is_read_only_at_its_end(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.go(View::Diff);
    // The end of the first file shows, and not that of the long one.
    assert_eq!(desk.state("read"), json!(["src/pay.ts"]));
    desk.keys("pagedown pagedown");
    assert_eq!(desk.state("read"), json!(["src/pay.ts"]));
    for _ in 0..20 {
        desk.keys("pagedown");
    }
    assert_eq!(desk.state("read"), json!(["src/pay.ts", "src/long.ts"]));
    let marks = desk.sent("mark");
    assert_eq!(marks.iter().filter(|m| m["as"] == "read").count(), 2);
}

#[gpui_kit::test]
fn a_file_without_its_lines_on_screen_is_not_read(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.page.update(desk.cx, |p, _| {
        p.one.cards.sift.take(Sifts::Fold("src/pay.ts".into()));
        p.one.cards.sift.take(Sifts::Hide("src/long.ts".into()));
    });
    desk.go(View::Diff);
    assert_eq!(desk.state("read"), json!([]));
    desk.page.update(desk.cx, |p, cx| p.sift(Sifts::UnfoldAll, cx));
    desk.cx.run_until_parked();
    assert_eq!(desk.state("read"), json!(["src/pay.ts"]));
}

#[gpui_kit::test]
fn new_commits_change_nothing_until_the_button(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.keys("enter");
    {
        let mut repo = desk.repo.lock().unwrap();
        let review = repo.detail["review"].clone();
        repo.detail = detail("two");
        repo.detail["review"] = review;
        repo.detail["review"]["sha"] = json!("two");
        repo.detail["review"]["newer"] = json!({ "text": "Alan added 1 commit after you read it.", "files": [] });
        repo.detail["review"]["button"] = json!({ "act": "new", "label": "Read the new changes" });
    }
    desk.cx.executor().advance_clock(Duration::from_secs(31));
    desk.cx.run_until_parked();
    let sha = |desk: &mut Desk| desk.page.read_with(desk.cx, |p, _| p.sha());
    assert_eq!((sha(&mut desk), desk.state("newer").is_null()), ("one".into(), false));
    assert!(desk.sent("seen").is_empty());
    // Nothing goes out for what you have not seen.
    desk.review();
    desk.click("pull-approve");
    assert_eq!((desk.state("asks"), desk.sent("send").len()), (json!(false), 0));
    desk.page.update(desk.cx, |p, cx| p.read_new(cx));
    desk.cx.run_until_parked();
    assert_eq!(desk.sent("seen"), [json!({ "sha": "two" })]);
    assert_eq!(sha(&mut desk), "two");
}

#[gpui_kit::test]
fn an_open_page_shows_what_you_did_on_the_phone(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    {
        let mut repo = desk.repo.lock().unwrap();
        repo.detail["review"]["read"] = json!(["src/pay.ts"]);
        repo.detail["review"]["changed"] = json!(2);
    }
    assert_eq!(desk.state("read"), json!([]));
    desk.cx.executor().advance_clock(Duration::from_secs(31));
    desk.cx.run_until_parked();
    assert_eq!(desk.state("read"), json!(["src/pay.ts"]));
}

#[gpui_kit::test]
fn a_review_that_is_not_sent_stays_with_retry(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.review();
    // Without a text or a comment there is nothing to send.
    desk.click("pull-comment");
    assert!(desk.sent("send").is_empty());
    let field = desk
        .page
        .read_with(desk.cx, |p, _| p.one.said.as_ref().unwrap().field.clone());
    desk.cx.update(|window, cx| field.focus_handle(cx).focus(window, cx));
    desk.cx.simulate_input("Fix one thing");
    desk.repo.lock().unwrap().away = true;
    desk.click("pull-changes");
    assert_eq!(
        (desk.state("reviewing"), desk.state("failed")),
        (json!(true), json!("GitHub does not answer."))
    );
    assert_eq!(desk.page.read_with(desk.cx, |p, cx| p.text(cx)), "Fix one thing");
    let retry = desk.page.clone();
    desk.cx.update(|window, cx| {
        retry.update(cx, |p, cx| {
            let event = p.one.review.failed.as_ref().unwrap().event;
            p.send(event, window, cx);
        });
    });
    desk.cx.run_until_parked();
    let want = json!({ "event": "request_changes", "sha": "one", "text": "Fix one thing" });
    assert_eq!(desk.sent("send"), [want.clone(), want]);
    assert_eq!(desk.state("reviewing"), false);
}

#[gpui_kit::test]
fn approve_asks_when_a_file_is_not_read(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.review();
    desk.click("pull-approve");
    assert_eq!((desk.state("asks"), desk.sent("send").len()), (json!(true), 0));
    // Enter is Cancel.
    desk.keys("enter");
    assert_eq!((desk.state("asks"), desk.sent("send").len()), (json!(false), 0));
    desk.click("pull-approve");
    desk.click("question-act");
    assert_eq!(
        desk.sent("send"),
        [json!({ "event": "approve", "sha": "one", "text": "" })]
    );
}

// The question used to approve, and merge, what came in while it was open.
#[gpui_kit::test]
fn an_open_question_stays_about_its_commit(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let arrives = |desk: &mut Desk, sha: &str| {
        desk.repo.lock().unwrap().detail = detail(sha);
        desk.cx.executor().advance_clock(Duration::from_secs(31));
        desk.cx.run_until_parked();
    };
    desk.page.update(desk.cx, |p, _| p.one.asks = Some(p.sha()));
    arrives(&mut desk, "two");
    desk.click("question-act");
    assert_eq!(desk.sent("send")[0]["sha"], "one");
    desk.page.update(desk.cx, |p, cx| p.ask_merge(cx));
    arrives(&mut desk, "three");
    desk.click("pull-merge");
    assert_eq!(desk.sent("merge"), [json!({ "method": "squash", "sha": "one" })]);
}

// A press on a notification opened the pull request in the project of the chat before.
#[gpui_kit::test]
fn a_link_waits_for_its_chat(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.store.update(desk.cx, |s, _| s.chats.open());
    let page = desk.page.clone();
    desk.cx
        .update(|window, cx| page.update(cx, |p, cx| p.show_pull(7, window, cx)));
    desk.cx.run_until_parked();
    assert_eq!(desk.state("open"), Value::Null);
    desk.store.update(desk.cx, |s, cx| opened(s, "c2", cx));
    desk.cx.run_until_parked();
    assert_eq!(
        (desk.state("open"), desk.state("line")),
        (json!(7), json!("Alan asks for your review"))
    );
    desk.go(View::Diff);
    assert!(desk.repo.lock().unwrap().writes.iter().all(|w| w.1 == "c2"));
}
