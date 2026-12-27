// What the page Kept copies sends, against a small server.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, WindowAppearance};
use serde_json::{Value, json};

use super::copies::Copies;
use crate::net::Api;
use crate::settings::prefs::Prefs;
use crate::theme::Theme;

// The writes that came in: the route and the body.
type Writes = Arc<Mutex<Vec<(String, Value)>>>;

// Every chat has one copy. The one of c1 has a file that can come back and one that has changed since.
fn answer(stream: TcpStream, writes: &Writes) {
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
    let chat = url.split("chat=").nth(1).unwrap().split('&').next().unwrap();
    if head.starts_with("post") {
        let body = serde_json::from_slice(&body).unwrap();
        writes.lock().unwrap().push((route.to_owned(), body));
    }
    let copy = json!({
        "id": "undo:a", "kind": "undo", "title": format!("Copy of {chat}"), "at": 1, "until": 2, "files": 2,
    });
    let reply = match route {
        "copies" => json!({ "copies": [copy] }),
        "copy" => {
            let files = json!([
                { "path": "a.ts", "state": "ready", "add": 1, "del": 0 },
                { "path": "b.ts", "state": "changed", "add": 1, "del": 1 },
            ]);
            let mut page = copy;
            (page["files"], page["lost"]) = (files, 2.into());
            page
        }
        "copy-file" => json!({ "old": "one\n", "new": "two\n" }),
        "copy-back" => json!({ "undone": { "id": "n", "files": ["a.ts"] } }),
        _ => Value::Null,
    };
    let reply = reply.to_string();
    let head = format!(
        "HTTP/1.1 200 X\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
        reply.len()
    );
    from.get_mut().write_all((head + &reply).as_bytes()).unwrap();
}

struct Page<'a> {
    writes: Writes,
    copies: Entity<Copies>,
    cx: &'a mut VisualTestContext,
}

impl Page<'_> {
    // With the copy of chat c1 open.
    fn new(cx: &mut TestAppContext) -> Page<'_> {
        cx.executor().allow_parking();
        let writes = Writes::default();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let api = Api::new(&format!("http://{}", listener.local_addr().unwrap()));
        let seen = writes.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                answer(stream.unwrap(), &seen);
            }
        });
        cx.update(|cx| {
            gpui_kit::init(cx);
            Theme::follow(WindowAppearance::Dark, cx);
            cx.set_global(Prefs::default());
            super::init(cx);
        });
        let (copies, cx) = cx.add_window_view(|_, cx| Copies::new(api, cx));
        let mut page = Page { writes, copies, cx };
        page.chat("c1");
        page.cx.run_until_parked();
        page.press("enter");
        page
    }

    // Does not wait for an answer.
    fn chat(&mut self, id: &str) {
        self.copies.update_in(self.cx, |p, window, cx| {
            p.set_chat(id, cx);
            p.show(None, window, cx);
        });
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn run(&mut self, act: impl FnOnce(&mut Copies, &mut gpui_kit::Context<Copies>)) {
        self.copies.update(self.cx, act);
        self.cx.run_until_parked();
    }

    fn state(&mut self, key: &str) -> Value {
        self.copies.read_with(self.cx, |p, _| p.bridge_state())[key].clone()
    }

    fn sent(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut *self.writes.lock().unwrap())
    }
}

#[gpui_kit::test]
fn a_file_that_has_changed_is_not_brought_back(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    assert_eq!(
        [page.state("title"), page.state("picked")],
        ["b.ts has changed since", "a.ts"]
    );
    page.run(Copies::bring_all);
    let sent = json!({ "id": "undo:a", "paths": ["a.ts"], "over": [] });
    assert_eq!(page.sent(), [("copy-back".into(), sent)]);
    assert_eq!(page.state("said"), "a.ts is back");
}

#[gpui_kit::test]
fn keep_mine_leaves_the_copy_and_the_file(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    page.press("down");
    assert_eq!([page.state("title"), page.state("picked")], ["Copy of c1", "b.ts"]);
    page.run(|p, cx| p.keep_mine("b.ts".into(), cx));
    assert_eq!([page.state("title"), page.state("picked")], ["Copy of c1", "a.ts"]);
    assert_eq!(page.state("main"), "Bring back a.ts");
    assert!(page.sent().is_empty());
    // It asks again once the copy was left.
    page.press("escape enter");
    assert_eq!(page.state("title"), "b.ts has changed since");
}

#[gpui_kit::test]
fn enter_on_the_question_removes_nothing(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    page.run(Copies::ask_remove);
    assert_eq!(page.state("asks"), true);
    page.press("enter");
    assert_eq!(page.state("asks"), false);
    assert!(page.sent().is_empty());
    page.run(Copies::ask_remove);
    page.press("tab tab enter");
    assert_eq!(page.sent(), [("copy-remove".into(), json!({ "id": "undo:a" }))]);
    assert_eq!(page.state("open"), Value::Null);
}

#[gpui_kit::test]
fn an_answer_for_another_chat_is_dropped(cx: &mut TestAppContext) {
    let mut page = Page::new(cx);
    page.copies.update(page.cx, Copies::bring_all);
    page.chat("c2");
    page.cx.run_until_parked();
    assert_eq!(page.sent().len(), 1);
    assert_eq!([page.state("said"), page.state("open")], [Value::Null, Value::Null]);
    assert_eq!(page.state("rows"), json!(["Copy of c2"]));
}
