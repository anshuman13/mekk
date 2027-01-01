// What stays with the chat it belongs to when another one is shown, and what the keys and buttons send, against a small
// server.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, WindowAppearance};
use serde_json::{Value, json};

use super::{Changes, Tick};
use crate::diff::Sifts;
use crate::net::Api;
use crate::theme::Theme;

// The writes that came in, as "commit c1".
type Writes = Arc<Mutex<Vec<String>>>;

// Refuses a commit whose message has "hook" in it, and a pull request with "no" as its title. The chats p1 and p2 are pushed
// and have no pull request; the text for p2 takes a moment. Every chat has a staged file, and one that c3 has in conflict.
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
    let body = String::from_utf8(body).unwrap();
    if head.starts_with("post") {
        writes.lock().unwrap().push(format!(
            "{route} {chat}{}",
            if body.contains("\"pull\":true") { " pull" } else { "" }
        ));
    }
    let refused = body.contains("hook");
    let last = json!({ "hash": "abc1", "parents": ["abc0"], "author": "A", "at": 0, "subject": "Last", "refs": [] });
    let reply = match route {
        "status" => json!({ "branch": "main", "files": [
            { "path": "a.ts", "status": "M", "staged": true },
            { "path": "b.ts", "status": "M", "staged": false, "conflict": chat == "c3" },
        ] }),
        "graph" => json!({ "commits": [last], "local": ["abc1"] }),
        "details" => json!({ "hash": "abc1", "parents": ["abc0"], "message": "Last", "files": [] }),
        // The push of c4 has ended by the third time it is asked.
        "next" | "push" if chat == "c4" => {
            let mut seen = writes.lock().unwrap();
            seen.push("next c4".into());
            let state = if seen.len() < 3 { "running" } else { "check" };
            let push = json!({ "id": 1, "state": state, "commits": 1, "branch": "main", "tail": "1 failed" });
            json!({ "git": true, "remote": true, "unpushed": 1, "commits": [], "push": push })
        }
        "next" if chat.starts_with('p') => {
            let push = json!({
                "id": 2, "state": "done", "commits": 2, "branch": chat, "base": "main", "leads": "open-pr",
            });
            json!({ "git": true, "remote": true, "unpushed": 0, "commits": [], "push": push })
        }
        "next" => json!({ "git": true, "remote": true, "unpushed": 1, "commits": [] }),
        "pull-text" => {
            if chat == "p2" {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            json!({ "title": "Written", "body": "What it does", "branch": chat, "base": "main" })
        }
        "open-pull" if body.contains("\"no\"") => json!({ "state": "refused", "why": "You may not" }),
        "open-pull" => json!({ "state": "open", "pr": 12 }),
        "compare" => json!({ "files": [{ "path": "a.ts", "additions": 2, "deletions": 1 }] }),
        "commit-message" => json!({ "message": "Written for you" }),
        "commit" | "stage" | "push" | "pull-merge" => Value::Null,
        _ => json!({ "content": "<<<<<<< HEAD\n=======\n>>>>>>> b\n", "mtime": 1 }),
    };
    let (status, reply) = if refused {
        (500, "the hook failed".to_owned())
    } else {
        (200, reply.to_string())
    };
    let head = format!(
        "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
        reply.len()
    );
    from.get_mut().write_all((head + &reply).as_bytes()).unwrap();
}

struct Pane<'a> {
    writes: Writes,
    changes: Entity<Changes>,
    cx: &'a mut VisualTestContext,
}

impl Pane<'_> {
    // With chat c1 shown.
    fn new(cx: &mut TestAppContext) -> Pane<'_> {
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
            super::init(cx);
        });
        let (changes, cx) = cx.add_window_view(|window, cx| Changes::new(api, window, cx));
        let mut pane = Pane { writes, changes, cx };
        pane.show("c1");
        pane.cx.run_until_parked();
        pane
    }

    // Does not wait, so a write that was just started ends after it.
    fn show(&mut self, chat: &str) {
        self.changes.update(self.cx, |c, cx| {
            c.set_chat(chat, cx);
            c.refresh(cx);
        });
    }

    fn go(&mut self, chat: &str) {
        self.show(chat);
        self.cx.run_until_parked();
    }

    fn write(&mut self, text: &str) {
        self.write_now(text);
        self.cx.run_until_parked();
    }

    // While a write that was just started still runs.
    fn write_now(&mut self, text: &str) {
        let message = self.changes.read_with(self.cx, |c, _| c.message_box());
        self.cx
            .update(|window, cx| message.update(cx, |m, cx| m.set_value(text.to_owned(), window, cx)));
    }

    fn amend(&mut self) {
        self.changes.update(self.cx, |c, cx| c.start_amend(cx));
        self.cx.run_until_parked();
    }

    fn commit(&mut self) {
        self.changes.update(self.cx, |c, cx| c.commit(cx));
    }

    fn press(&mut self, keys: &str) {
        self.cx
            .update(|window, cx| self.changes.update(cx, |c, cx| c.focus.focus(window, cx)));
        self.cx.run_until_parked();
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn sent(&mut self) -> Vec<String> {
        std::mem::take(&mut *self.writes.lock().unwrap())
    }

    fn state(&mut self, key: &str) -> Value {
        self.changes.read_with(self.cx, |c, cx| c.bridge_state(cx))[key].clone()
    }

    fn message(&mut self) -> String {
        self.state("message").as_str().unwrap().to_owned()
    }
}

#[gpui_kit::test]
fn each_chat_has_its_own_message(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.write("Fix the login");
    pane.go("c2");
    assert_eq!(pane.message(), "");
    pane.write("Add a page");
    pane.go("c1");
    assert_eq!(pane.message(), "Fix the login");
    pane.go("c2");
    assert_eq!(pane.message(), "Add a page");
}

#[gpui_kit::test]
fn an_amend_puts_away_the_text_from_before_it(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.write("Fix the login");
    pane.amend();
    assert_eq!(pane.message(), "Last");
    pane.write("Last, better");
    pane.go("c2");
    assert_eq!((pane.message(), pane.state("amend")), (String::new(), Value::Null));
    pane.go("c1");
    assert_eq!(pane.message(), "Fix the login");
    pane.amend();
    assert_eq!(pane.message(), "Last, better");
    // The commit it changes goes through after the switch.
    pane.commit();
    pane.go("c2");
    assert_eq!(pane.message(), "");
    pane.go("c1");
    assert_eq!(pane.message(), "Fix the login");
    pane.amend();
    assert_eq!(pane.message(), "Last");
}

#[gpui_kit::test]
fn a_commit_that_ends_after_a_switch_empties_its_own_message(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.go("c2");
    pane.write("Add a page");
    pane.go("c1");
    pane.write("Fix the login");
    pane.commit();
    pane.go("c2");
    assert_eq!(*pane.writes.lock().unwrap(), ["commit c1"]);
    assert_eq!(pane.message(), "Add a page");
    assert_eq!(
        [pane.state("done"), pane.state("error"), pane.state("busy")],
        [Value::Null, Value::Null, Value::Null]
    );
    pane.go("c1");
    assert_eq!(pane.message(), "");
    // Typed after it was sent.
    pane.write("One");
    pane.commit();
    pane.write_now("One and two");
    pane.go("c2");
    pane.go("c1");
    assert_eq!(pane.message(), "One and two");
}

#[gpui_kit::test]
fn a_commit_refused_after_a_switch_says_so_in_its_own_chat(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.write("Fix the hook");
    pane.commit();
    pane.go("c2");
    assert_eq!((pane.message(), pane.state("error")), (String::new(), Value::Null));
    pane.go("c1");
    assert_eq!(pane.message(), "Fix the hook");
    assert!(pane.state("error").is_string());
}

#[gpui_kit::test]
fn a_question_that_comes_after_a_switch_is_dropped(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.go("c3");
    let solve = |pane: &mut Pane| pane.changes.update(pane.cx, |c, cx| c.tick("b.ts".into(), cx));
    solve(&mut pane);
    pane.cx.run_until_parked();
    assert_eq!(pane.state("ask"), "Is b.ts solved?");
    solve(&mut pane);
    pane.go("c2");
    assert_eq!(pane.state("ask"), Value::Null);
    pane.go("c3");
    assert_eq!([pane.state("ask"), pane.state("error")], [Value::Null, Value::Null]);
    assert!(pane.sent().is_empty());
}

#[gpui_kit::test]
fn an_empty_message_is_written_and_not_committed(cx: &mut TestAppContext) {
    for keys in ["cmd-enter", "shift-cmd-enter"] {
        let mut pane = Pane::new(cx);
        if keys == "cmd-enter" {
            pane.commit();
            pane.cx.run_until_parked();
        } else {
            pane.press(keys);
        }
        assert_eq!(pane.sent(), ["commit-message c1"], "{keys}");
        assert_eq!(pane.message(), "Written for you");
        // Read, and pressed once more.
        pane.press("c");
        pane.cx.simulate_keystrokes(keys);
        pane.cx.run_until_parked();
        let sent: &[&str] = if keys == "cmd-enter" {
            &["commit c1"]
        } else {
            &["commit c1", "push c1"]
        };
        assert_eq!(pane.sent(), sent, "{keys}");
        assert_eq!(pane.message(), "");
    }
}

#[gpui_kit::test]
fn a_written_message_leaves_what_was_typed_and_other_chats_alone(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.commit();
    pane.write("Mine");
    assert_eq!(pane.message(), "Mine");
    pane.write("");
    pane.commit();
    pane.go("c2");
    assert_eq!(pane.message(), "");
}

#[gpui_kit::test]
fn the_keys_push_pull_and_tick(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.press("p");
    assert_eq!(pane.sent(), ["push c1"]);
    pane.press("u");
    assert_eq!(pane.sent(), ["pull-merge c1"]);
    // One was picked before. The keys go on to the next file, and git hears nothing of a tick.
    assert_eq!(pane.state("ticked"), json!(["a.ts"]));
    pane.press("down space");
    assert_eq!(
        (pane.state("ticked"), pane.state("selected")),
        (json!([]), json!("b.ts"))
    );
    pane.press("space");
    assert_eq!(pane.state("ticked"), json!(["b.ts"]));
    assert!(pane.sent().is_empty());
}

#[gpui_kit::test]
fn a_push_is_asked_about_until_it_has_ended(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.cx.update(|_, cx| {
        crate::shell::wake::stand(true, true, cx);
        crate::shell::wake::showing(crate::sidebar::Page::Changes, false, cx);
    });
    pane.go("c4");
    assert_eq!(pane.state("box"), "Pushing 1 commit");
    for _ in 0..3 {
        pane.cx.executor().advance_clock(std::time::Duration::from_secs(1));
        pane.cx.run_until_parked();
    }
    assert_eq!(pane.state("box"), "Nothing was pushed");
    let asked = pane.sent().len();
    pane.cx.executor().advance_clock(std::time::Duration::from_secs(5));
    pane.cx.run_until_parked();
    assert_eq!(pane.sent().len(), 0, "after {asked}");
}

impl Pane<'_> {
    fn open_form(&mut self) {
        let changes = self.changes.clone();
        self.cx
            .update(|window, cx| changes.update(cx, |c, cx| c.act(super::step::Does::OpenPr, window, cx)));
    }

    fn form(&mut self) -> (String, String) {
        let form = self.state("pull");
        let text = |k: &str| form[k].as_str().unwrap_or_default().to_owned();
        (text("title"), text("text"))
    }

    fn type_title(&mut self, text: &str) {
        self.cx.simulate_keystrokes("cmd-a");
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_refused_pull_request_keeps_its_title_and_text(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.go("p1");
    pane.open_form();
    pane.cx.run_until_parked();
    assert_eq!(pane.form(), ("Written".into(), "What it does".into()));
    pane.type_title("no");
    pane.cx.simulate_keystrokes("cmd-enter");
    pane.cx.run_until_parked();
    assert_eq!(pane.state("pull")["refused"], "You may not");
    assert_eq!(pane.form(), ("no".into(), "What it does".into()));
    // Also after Cancel, and p does not push from the form or the list.
    pane.cx.simulate_keystrokes("escape");
    pane.cx.run_until_parked();
    assert_eq!(pane.state("pull"), Value::Null);
    pane.open_form();
    pane.cx.run_until_parked();
    assert_eq!(pane.form(), ("no".into(), "What it does".into()));
    pane.type_title("yes");
    pane.cx.simulate_keystrokes("cmd-enter");
    pane.cx.run_until_parked();
    assert_eq!(pane.state("pull"), Value::Null);
    assert_eq!(pane.sent(), ["open-pull p1", "open-pull p1"]);
}

#[gpui_kit::test]
fn a_late_text_does_not_replace_what_was_typed(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.go("p2");
    pane.open_form();
    pane.cx.update(|window, cx| {
        let title = pane.changes.read(cx).form().unwrap().title.clone();
        title.update(cx, |t, cx| t.set_value("Mine", window, cx));
    });
    assert_eq!(pane.state("pull")["writing"], true);
    pane.cx.run_until_parked();
    assert_eq!(pane.form(), ("Mine".into(), "What it does".into()));
}

#[gpui_kit::test]
fn each_chat_has_its_own_form(cx: &mut TestAppContext) {
    let mut pane = Pane::new(cx);
    pane.go("p1");
    pane.open_form();
    pane.cx.run_until_parked();
    pane.type_title("First");
    pane.go("p2");
    assert_eq!(pane.state("pull"), Value::Null);
    pane.open_form();
    pane.cx.run_until_parked();
    assert_eq!(pane.form().0, "Written");
    pane.go("p1");
    assert_eq!(pane.form().0, "First");
}

#[gpui_kit::test]
fn a_file_that_does_not_show_keeps_its_tick(cx: &mut TestAppContext) {
    let pane = Pane::new(cx);
    pane.changes.update(pane.cx, |c, cx| {
        assert_eq!((c.ticked(), c.listed().len()), (vec!["a.ts".to_owned()], 2));
        c.sift(Sifts::Hide("a.ts".into()), cx);
        assert_eq!((c.ticked(), c.listed().len()), (vec!["a.ts".to_owned()], 1));
        // The tick over the list is for the files that show.
        assert_eq!(c.ticks_of(&c.listed()), [Tick::Off]);
        c.tick_all(cx);
        assert_eq!(c.ticked(), ["a.ts", "b.ts"]);
        c.tick_all(cx);
        assert_eq!(c.ticked(), ["a.ts"]);
    });
}
