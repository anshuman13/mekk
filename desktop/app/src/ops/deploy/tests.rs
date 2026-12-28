// The page and the question before a deploy, against a small server.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use gpui_kit::{Context, Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, WindowAppearance};
use serde_json::{Value, json};

use super::{Ask, Deploy, words};
use crate::net::Api;
use crate::ops::data::{DeployChange, DeployEnv, DeployFailed, DeployRecord, DeployRunning, DeployStatus, DeployTaken};
use crate::protocol::parse_message;
use crate::shell::wake;
use crate::sidebar::Page;
use crate::store::{Changed, Store};
use crate::theme::Theme;
use crate::time::{day_word, parse};

// What was deployed, and for which chat.
type Sent = Arc<Mutex<Vec<(String, Value)>>>;

// The checks of main, and whether it gets another change once a deploy was looked at.
#[derive(Clone, Copy)]
struct Repo {
    checks: &'static str,
    moves: bool,
    out: bool,
}

const FINE: Repo = Repo {
    checks: "passed",
    moves: false,
    out: false,
};

fn status(repo: Repo, moved: bool) -> Value {
    let old = json!({ "sha": "old", "branch": "main", "state": "success", "at": "2026-01-06T09:00:00Z" });
    let change = |title: &str| json!({ "title": title, "by": "ada", "at": "" });
    let mut changes = vec![change("Fix the login")];
    if moved {
        changes.insert(0, change("Print a label"));
    }
    let behind = if repo.out { 0 } else { changes.len() };
    let place = |name: &str, production: bool| {
        json!({ "name": format!("shop/{name}"), "place": name, "words": name, "production": production, "deployed": old,
            "rollbackTo": null, "behind": behind, "changes": changes })
    };
    let act = match (repo.out, repo.checks) {
        (true, _) | (_, "running") => Value::Null,
        (_, "failed") => json!("fix"),
        _ => json!("deploy"),
    };
    let checks = json!({ "state": repo.checks, "text": "Checks", "failed": [] });
    let live = json!({ "env": "shop/prod", "title": "Not out", "checks": checks, "act": act, "button": "Go" });
    let head = json!({ "sha": if moved { "newer" } else { "new" }, "branch": "main" });
    json!({ "app": "shop", "serviceUrl": "", "head": head, "live": live, "envs": [place("prod", true), place("test", false)] })
}

fn answer(stream: TcpStream, repo: Repo, sent: &Sent, moved: &Mutex<bool>) {
    let mut from = BufReader::new(stream);
    let (mut head, mut line) = (String::new(), String::new());
    while from.read_line(&mut line).unwrap() > 2 {
        head.push_str(&line.to_lowercase());
        line.clear();
    }
    let size = head.split("content-length: ").nth(1).and_then(|s| s.lines().next());
    let mut body = vec![0; size.map_or(0, |n| n.trim().parse().unwrap())];
    from.read_exact(&mut body).unwrap();
    let url = head.split(' ').nth(1).unwrap();
    let route = url.split('?').next().unwrap().rsplit('/').next().unwrap();
    let mut moved = moved.lock().unwrap();
    let refusal = json!({ "error": "Nothing was sent. A new change came in." });
    let (code, reply) = match route {
        "status" => (200, status(repo, *moved)),
        "branches" => (
            200,
            json!({ "branches": [{ "ref": "feat", "title": "feat", "at": "" }] }),
        ),
        "version" => {
            *moved |= repo.moves;
            let feat = url.contains("ref=feat");
            if !feat && *moved && url.contains("seen=new") && !url.contains("seen=newer") {
                (500, refusal)
            } else {
                let careful = !feat && matches!(repo.checks, "failed" | "running");
                let sha = if feat { "feat-shown" } else { "main-shown" };
                (
                    200,
                    json!({ "ref": if feat { "feat" } else { "main" }, "sha": sha, "question": "Deploy?", "detail": "",
                        "action": "Deploy", "careful": careful, "checks": repo.checks }),
                )
            }
        }
        "run" => {
            let chat = url.split("chat=").nth(1).and_then(|s| s.split('&').next());
            let body = serde_json::from_slice(&body).unwrap();
            sent.lock().unwrap().push((chat.unwrap_or_default().to_owned(), body));
            (200, json!({ "ok": true }))
        }
        _ => (404, json!({ "error": "Not here" })),
    };
    let reply = reply.to_string();
    let head = format!(
        "HTTP/1.1 {code} X\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
        reply.len()
    );
    from.get_mut().write_all((head + &reply).as_bytes()).unwrap();
}

// The server answers that the window shows this chat now.
fn opened(s: &mut Store, chat: &str, cx: &mut Context<Store>) {
    let init = json!({ "type": "init", "state": { "session": { "id": chat }, "events": [] } });
    s.chats.apply(parse_message(&init.to_string()).expect("message"));
    cx.emit(Changed::all());
}

fn page(repo: Repo, cx: &mut TestAppContext) -> (Sent, Entity<Deploy>, &mut VisualTestContext) {
    cx.executor().allow_parking();
    let sent = Sent::default();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let api = Api::new(&format!("http://{}", listener.local_addr().unwrap()));
    let seen = sent.clone();
    std::thread::spawn(move || {
        let moved = Mutex::new(false);
        for stream in listener.incoming() {
            answer(stream.unwrap(), repo, &seen, &moved);
        }
    });
    let store = cx.update(|cx| {
        gpui_kit::init(cx);
        super::init(cx);
        Theme::follow(WindowAppearance::Dark, cx);
        Store::connect(Api::new("http://127.0.0.1:9"), "", cx)
    });
    cx.update(|cx| {
        wake::stand(true, true, cx);
        wake::showing(Page::Deploy, false, cx);
    });
    store.update(cx, |s, cx| {
        s.unplug();
        opened(s, "c1", cx);
    });
    let (page, cx) = cx.add_window_view(|window, cx| Deploy::new(api, store, window, cx));
    page.update(cx, |d, cx| d.load(cx));
    cx.run_until_parked();
    (sent, page, cx)
}

fn asked(page: &Entity<Deploy>, cx: &mut VisualTestContext) -> Option<String> {
    page.read_with(cx, |d, _| match &d.ask {
        Some(Ask::Deploy(_, v)) => Some(v.sha.clone()),
        _ => None,
    })
}

fn look(page: &Entity<Deploy>, cx: &mut VisualTestContext) {
    page.update(cx, |d, cx| {
        let env = d.status.as_ref().unwrap().envs[0].clone();
        d.look(env, String::new(), cx);
    });
    cx.run_until_parked();
}

fn press(button: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(button).expect("the button").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn enter_on_a_branch_asks_and_never_answers(cx: &mut TestAppContext) {
    let (sent, page, cx) = page(FINE, cx);
    cx.update(|window, cx| {
        page.update(cx, |d, cx| {
            d.show(Some("shop/test".into()), window, cx);
            d.finder.field.focus_handle(cx).focus(window, cx);
        });
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(asked(&page, cx).as_deref(), Some("feat-shown"));
    cx.simulate_keystrokes("enter enter");
    cx.run_until_parked();
    assert_eq!(asked(&page, cx).as_deref(), Some("feat-shown"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!((asked(&page, cx), sent.lock().unwrap().len()), (None, 0));
    // Asked again and answered with the button.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(asked(&page, cx).as_deref(), Some("feat-shown"));
    press("question-act", cx);
    let want = json!({ "app": "shop", "env": "shop/test", "ref": "feat", "sha": "feat-shown", "checks": "passed" });
    assert_eq!(*sent.lock().unwrap(), [("c1".to_owned(), want)]);
}

// A deploy notification opened Going live for the project of the chat before, and its question sent that one.
#[gpui_kit::test]
fn the_page_and_its_question_are_only_about_the_open_chat(cx: &mut TestAppContext) {
    let (sent, page, cx) = page(FINE, cx);
    let store = page.read_with(cx, |d, _| d.store.clone());
    let about = |cx: &mut VisualTestContext| page.read_with(cx, |d, _| (d.chat.clone(), d.status.is_some()));
    look(&page, cx);
    assert_eq!(asked(&page, cx).as_deref(), Some("main-shown"));
    // Another chat is asked for, and the server has not answered: the button of the old question sends nothing.
    store.update(cx, |s, _| s.chats.open());
    press("question-act", cx);
    assert_eq!((asked(&page, cx), sent.lock().unwrap().len()), (None, 0));
    assert_eq!(about(cx), (None, false));
    store.update(cx, |s, cx| opened(s, "c2", cx));
    cx.run_until_parked();
    assert_eq!(about(cx), (Some("c2".to_owned()), true));
    look(&page, cx);
    press("question-act", cx);
    assert_eq!(sent.lock().unwrap()[0].0, "c2");
    // The chat changes under an open question.
    page.update(cx, |d, cx| {
        d.sent = 0;
        d.read(cx);
    });
    cx.run_until_parked();
    look(&page, cx);
    assert!(asked(&page, cx).is_some());
    store.update(cx, |s, cx| opened(s, "c3", cx));
    cx.run_until_parked();
    assert_eq!((asked(&page, cx), about(cx)), (None, (Some("c3".to_owned()), true)));
}

#[gpui_kit::test]
fn a_main_that_moved_shows_the_new_changes_and_no_question(cx: &mut TestAppContext) {
    let (sent, page, cx) = page(Repo { moves: true, ..FINE }, cx);
    look(&page, cx);
    assert_eq!((asked(&page, cx), sent.lock().unwrap().len()), (None, 0));
    page.read_with(cx, |d, _| {
        assert_eq!(d.refused.as_deref(), Some("Nothing was sent. A new change came in."));
        assert_eq!(d.status.as_ref().unwrap().envs[0].changes[0].title, "Print a label");
    });
    // The next press is about the new list.
    look(&page, cx);
    assert_eq!(asked(&page, cx).as_deref(), Some("main-shown"));
    assert!(page.read_with(cx, |d, _| d.refused.is_none()));
}

#[gpui_kit::test]
fn enter_on_deploy_anyway_is_cancel(cx: &mut TestAppContext) {
    for checks in ["failed", "running"] {
        let (sent, page, cx) = page(Repo { checks, ..FINE }, cx);
        look(&page, cx);
        assert!(asked(&page, cx).is_some());
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!((asked(&page, cx), sent.lock().unwrap().len()), (None, 0), "{checks}");
    }
}

#[gpui_kit::test]
fn a_button_shows_only_when_there_is_something_to_do(cx: &mut TestAppContext) {
    let cases = [
        (FINE, true),
        (
            Repo {
                checks: "failed",
                ..FINE
            },
            true,
        ),
        (
            Repo {
                checks: "running",
                ..FINE
            },
            false,
        ),
        (Repo { out: true, ..FINE }, false),
    ];
    for (repo, shows) in cases {
        let (_, page, cx) = page(repo, cx);
        assert!(page.read_with(cx, |d, _| d.status.is_some()));
        assert_eq!(cx.debug_bounds("dp-act").is_some(), shows, "{}", repo.checks);
    }
}

fn read<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

#[test]
fn going_live_fixture() {
    let path = format!("{}/../../shared/fixtures/going-live.json", env!("CARGO_MANIFEST_DIR"));
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let at = |v: &Value| parse(v.as_str().unwrap()).unwrap();
    let list = |name: &str| fx[name].as_array().unwrap().clone();
    let (now, main) = (at(&fx["now"]), fx["main"].as_str().unwrap());
    for c in list("days") {
        assert_eq!(day_word(at(&c[0]), now), c[1]);
    }
    for c in list("changes") {
        assert_eq!(words::change(&read::<DeployChange>(&c), now), c["expected"]);
    }
    // The place of a case, and all places with it.
    let place = |c: &Value| {
        let env: DeployEnv = read(&c["env"]);
        let others = read::<Vec<DeployRecord>>(&c["others"]).into_iter().map(|d| DeployEnv {
            deployed: Some(d),
            ..Default::default()
        });
        let all: Vec<_> = others.chain([env.clone()]).collect();
        (env, all)
    };
    for c in list("places") {
        let (env, all) = place(&c);
        assert_eq!(words::runs(&env, &all, main, now), c["runs"], "{}", c["name"]);
        let (title, under) = words::head(&env, &all, main, now);
        assert_eq!(
            (json!(title), json!(under)),
            (c["title"].clone(), c["under"].clone()),
            "{}",
            c["name"]
        );
    }
    for c in list("started") {
        assert_eq!(words::started(&read::<DeployRunning>(&c), now), c["expected"]);
    }
    for c in list("since") {
        assert_eq!(json!(words::out_since(c[0].as_str().unwrap(), now)), c[1]);
    }
    for c in list("asOf") {
        assert_eq!(words::as_of(c[0].as_str().unwrap(), now), c[1]);
    }
    for c in list("failed") {
        let (env, all) = place(&fx["places"][c["place"].as_u64().unwrap() as usize]);
        let f: DeployFailed = read(&c["failed"]);
        let failures = c["failures"].as_u64().unwrap_or(1) as usize;
        let env = DeployEnv { failures, ..env };
        let (title, under) = words::failed(&env, &f, &all, main, now);
        assert_eq!(
            (json!(title), json!(under)),
            (c["title"].clone(), c["under"].clone()),
            "{}",
            c["name"]
        );
        if let Some(ask) = c["ask"].as_str() {
            assert_eq!(words::failed_ask(&env, &f), ask);
        }
    }
    let env: DeployEnv = read(&fx["versions"]["env"]);
    assert_eq!(words::runs_short(&env, main, now), fx["versions"]["short"]);
    let rows = words::versions(&env, main, now).into_iter();
    let rows: Vec<_> = rows
        .map(|v| json!({ "when": v.when, "by": v.by, "now": v.now, "back": v.back }))
        .collect();
    assert_eq!(json!(rows), fx["versions"]["expected"]);
    let ask = &fx["takenAsk"];
    let changes = ask["changes"].as_array().unwrap().iter();
    let changes: Vec<_> = changes.map(|t| json!({ "title": t })).collect();
    let env: DeployEnv = read(&json!({ "words": ask["words"] }));
    assert_eq!(
        words::taken_ask(&env, &read(&json!({ "changes": changes }))),
        ask["expected"]
    );
    for c in list("taken") {
        assert_eq!(words::taken(&read::<DeployTaken>(&c), now), c["expected"]);
    }
    for c in list("leaving") {
        let env: DeployEnv = read(&json!({ "leaves": c["leaves"] }));
        assert_eq!(words::leaving(&env), c["expected"]);
    }
    for c in list("anyway") {
        let running = (c["running"] == true).then(|| json!({ "title": "" }));
        let status: DeployStatus = read(&json!({
            "head": { "sha": "new", "branch": main },
            "live": { "env": "p", "checks": { "state": c["checks"] } },
            "envs": [{ "name": "p", "deployed": { "sha": "old" }, "behind": c["behind"], "running": running }],
            "asOf": (c["offline"] == true).then_some("2026-01-14T09:12:00"),
        }));
        assert_eq!(words::can_go_anyway(&status), c["expected"], "{}", c["name"]);
    }
}
