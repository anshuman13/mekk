// The page of a meeting that is over, in the window.
use std::time::Duration;

use gpui_kit::{Entity, KeyUpEvent, Keystroke, Modifiers, TestAppContext, VisualTestContext, px, size};
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::super::{Meetings, Transcript, View};
use super::rules::{Part, is_untold};
use crate::hub::undo::{Change, obj};
use crate::shell::open_file_tests::{go, meetings, window};
use crate::sidebar::Page;
use crate::time::now_ms;

const K: &str = "work:cal:review";
const SUMMARY: &str = "The first twelve shops get the vans on 25 January, a week after the training. Alan sends the budget before Friday.";

struct Desk<'a> {
    page: Entity<Meetings>,
    cx: &'a mut VisualTestContext,
}

fn meeting(fields: Value) -> Row {
    let end = now_ms() - 600_000;
    let mut m = obj(json!({
        "id": "cal:review", "profile": "work", "title": "Rollout review", "starts_at": end - 1_800_000, "ends_at": end,
        "people": json!(["Ada", "Alan", "Grace"]).to_string(), "deleted": 0, "version": 0, "updated_at": end,
        "field_times": "{}",
    }));
    m.extend(obj(fields));
    m
}

fn read() -> Value {
    json!({
        "transcript": "done", "summary": SUMMARY, "notes": "Start with twelve shops",
        "decisions": json!(["One", "Two", "Three", "Four", "Five", "Six"]).to_string(),
        "links": json!([{ "title": "Plan", "url": "https://docs.example.com/plan" }]).to_string(),
        "others": json!([{ "who": "Alan", "what": "Send the budget" }]).to_string(),
    })
}

fn task(n: usize) -> Row {
    obj(json!({
        "id": format!("t{n}"), "profile": "work", "title": format!("Task {n}"), "status": "suggested",
        "meeting_id": "cal:review", "source": "action", "deleted": 0, "version": 0, "updated_at": 1,
        "field_times": "{}",
    }))
}

impl<'a> Desk<'a> {
    fn open(m: Row, tasks: usize, cx: &'a mut TestAppContext) -> Self {
        let (shell, cx) = window(cx);
        cx.simulate_resize(size(px(1280.), px(800.)));
        cx.run_until_parked();
        cx.update(|_, cx| super::super::init(cx));
        go(&shell, Page::Meetings, cx);
        let page = meetings(&shell, cx);
        let hub = page.read_with(cx, |p, _| p.hub.clone());
        let mut rows = vec![Change::added("meetings", m.clone(), Value::Object(m))];
        rows.extend((0..tasks).map(|n| Change::added("items", task(n), Value::Object(task(n)))));
        hub.update(cx, |h, cx| h.apply(&rows, cx));
        cx.run_until_parked();
        let mut desk = Self { page, cx };
        desk.show(View::Meeting(K.into()));
        desk
    }

    fn show(&mut self, view: View) {
        let page = self.page.clone();
        self.cx
            .update(|window, cx| page.update(cx, |p, cx| p.go(view, window, cx)));
        self.cx.run_until_parked();
    }

    fn click(&mut self, what: &'static str) {
        let at = self.cx.debug_bounds(what).expect(what).center();
        self.cx.simulate_click(at, Modifiers::default());
        self.cx.run_until_parked();
    }

    // A focused row is pressed when its key goes up.
    fn keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            let keystroke = Keystroke::parse(key).unwrap();
            self.cx.simulate_event(KeyUpEvent { keystroke });
        }
        self.cx.run_until_parked();
    }

    fn has(&mut self, what: &'static str) -> bool {
        self.cx.debug_bounds(what).is_some()
    }

    fn state(&mut self) -> Value {
        self.page.read_with(self.cx, |p, cx| p.after_state(K, cx))
    }

    fn undo(&mut self) {
        let page = self.page.clone();
        page.update(self.cx, |p, cx| p.undo_last(cx));
        self.cx.run_until_parked();
    }

    fn items(&mut self) -> Vec<Row> {
        let hub = self.page.read_with(self.cx, |p, _| p.hub.clone());
        hub.read_with(self.cx, |h, _| h.rows("items").to_vec())
    }

    fn item(&mut self, id: &str) -> Row {
        self.items().into_iter().find(|r| text(r, "id") == id).unwrap()
    }

    fn with(&mut self, status: &str) -> usize {
        self.items().iter().filter(|r| text(r, "status") == status).count()
    }
}

#[gpui_kit::test]
fn fifteen_tasks_are_added_with_one_press_and_taken_back(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 15, cx);
    assert_eq!(d.state()["button"], "Look at 15 tasks");
    d.click("approve");
    assert_eq!(d.state()["button"], "Add 15 to my tasks");
    // One is changed and one left out before the press.
    d.click("approve-work:t0");
    assert_eq!(d.state()["changing"]["title"], "Task 0");
    d.keys("cmd-a");
    d.cx.simulate_input("Call the shops");
    d.click("change-save");
    assert_eq!(text(&d.item("t0"), "title"), "Call the shops");
    assert_eq!(text(&d.item("t0"), "status"), "suggested");
    d.click("tick-work:t1");
    assert_eq!(d.state()["button"], "Add 14 to my tasks");
    d.click("approve");
    assert_eq!((d.with("open"), d.with("suggested")), (14, 1));
    assert_eq!(d.state()["button"], "None are mine");
    d.undo();
    assert_eq!((d.with("open"), d.with("suggested")), (0, 15));
    assert_eq!(text(&d.item("t0"), "title"), "Call the shops");
    assert_eq!(d.state()["button"], "Add 14 to my tasks");
    // All of them leaves nothing on the page, so the meeting shows again.
    d.click("tick-work:t1");
    d.click("approve");
    assert_eq!(d.with("open"), 15);
    assert!(d.page.read_with(d.cx, |p, _| p.view == View::Meeting(K.into())));
}

#[gpui_kit::test]
fn the_ones_without_a_tick_stay_until_you_say_that_none_are_yours(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 3, cx);
    d.click("tick-work:t2");
    d.click("approve");
    assert_eq!((d.with("open"), d.with("suggested")), (2, 1));
    assert!(d.has("word-mine"));
    assert_eq!(d.state()["button"], "None are mine");
    d.click("approve");
    assert_eq!(d.with("dismissed"), 1);
    assert!(!d.has("approve"));
    d.undo();
    assert_eq!(d.with("suggested"), 1);
}

#[gpui_kit::test]
fn space_ticks_a_task_and_enter_opens_it(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 1, cx);
    // Past the line that shows all decisions.
    d.keys("down down");
    d.keys("space");
    assert_eq!(
        (&d.state()["ticked"], &d.state()["changing"]),
        (&json!(0), &Value::Null)
    );
    d.keys("enter");
    assert_eq!(d.state()["changing"]["title"], "Task 0");
    // Escape keeps the task as it was.
    d.cx.simulate_input(" now");
    d.keys("escape");
    assert_eq!(d.state()["changing"], Value::Null);
    assert_eq!(text(&d.item("t0"), "title"), "Task 0");
}

#[gpui_kit::test]
fn a_task_goes_to_a_new_name_and_comes_back(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 2, cx);
    d.click("approve-work:t0");
    d.click("change-who");
    d.cx.simulate_input("Radia");
    d.cx.run_until_parked();
    d.click("who-add");
    let given = d.item("t0");
    assert_eq!((text(&given, "assignee"), text(&given, "status")), ("Radia", "open"));
    assert!(is_untold(&given));
    assert_eq!(d.state()["tasks"], 1);
    d.undo();
    assert_eq!(text(&d.item("t0"), "assignee"), "");
    assert_eq!(d.state()["tasks"], 2);
}

#[gpui_kit::test]
fn a_message_that_was_copied_is_told(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 1, cx);
    d.click("approve-work:t0");
    d.click("change-who");
    d.click("who-0");
    let (page, row) = (d.page.clone(), d.item("t0"));
    page.update(d.cx, |p, cx| {
        let m = p.find(K, cx).unwrap();
        p.copy_message(&row, &m, cx);
    });
    d.cx.run_until_parked();
    assert!(!is_untold(&d.item("t0")));
    let copied = d.cx.read_from_clipboard().unwrap().text().unwrap();
    assert!(
        copied.starts_with("Hi Ada, this came out of Rollout review on "),
        "{copied}"
    );
}

#[gpui_kit::test]
fn a_meeting_without_a_summary_offers_what_can_be_done(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(json!({ "transcript": "waiting" })), 0, cx);
    assert!(d.has("no-summary") && d.has("Look again") && !d.has("Use my notes"));
    assert!(!d.has("after-words"));
    let set = |d: &mut Desk, patch: Value| {
        let hub = d.page.read_with(d.cx, |p, _| p.hub.clone());
        hub.update(d.cx, |h, cx| {
            let m = h.rows("meetings")[0].clone();
            h.apply(&[Change::new("meetings", &m, patch)], cx);
        });
        d.cx.run_until_parked();
    };
    set(&mut d, json!({ "transcript": "missing", "notes": "Twelve shops" }));
    assert!(d.has("Look again") && d.has("Use my notes"));
    set(&mut d, json!({ "transcript": "failed", "why": "Work is signed out" }));
    assert!(d.has("Look again") && d.has("Use my notes"));
    set(&mut d, read());
    assert!(d.has("after-summary") && !d.has("Look again"));
}

#[gpui_kit::test]
fn an_answer_after_stop_is_not_taken(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(json!({ "transcript": "waiting" })), 0, cx);
    let page = d.page.clone();
    page.update(d.cx, |p, cx| {
        let m = p.find(K, cx).unwrap();
        p.after.looks.insert(K.into(), (7, super::Look::Recording));
        p.stop_look(&m, cx);
        p.looked(K, 7, Ok(0), cx);
    });
    assert_eq!(
        (&d.state()["looks"], &d.state()["nothing"]),
        (&json!(false), &json!(false))
    );
    page.update(d.cx, |p, cx| {
        p.after.looks.insert(K.into(), (8, super::Look::Recording));
        p.looked(K, 8, Ok(0), cx);
    });
    assert_eq!(d.state()["nothing"], true);
    // The notes field is the same one on its own page.
    d.show(View::Part(K.into(), Part::Notes));
    d.cx.executor().advance_clock(Duration::from_secs(1));
    d.cx.run_until_parked();
    assert!(d.has("part-notes"));
}

#[gpui_kit::test]
fn a_full_page_fits_one_screen(cx: &mut TestAppContext) {
    let d = Desk::open(meeting(read()), 3, cx);
    let words = d.cx.debug_bounds("after-words").expect("the words");
    assert!(words.bottom() <= px(800.), "{words:?}");
}

#[gpui_kit::test]
fn enter_walks_through_ten_matches(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 0, cx);
    let line = |i: usize| {
        if i % 60 == 17 {
            "Ada: The vans come."
        } else {
            "Alan: We wrote it down."
        }
    };
    let talk: Vec<&str> = (0..600).map(line).collect();
    let page = d.page.clone();
    page.update(d.cx, |p, _| {
        p.transcript = Some((K.into(), Transcript::Text(Some(talk.join("\n")))));
    });
    d.show(View::Part(K.into(), Part::Transcript));
    let field = page.read_with(d.cx, |p, _| p.transcript_query.clone());
    d.cx.update(|window, cx| field.update(cx, |i, cx| i.focus(window, cx)));
    d.cx.run_until_parked();
    d.cx.simulate_input("vans");
    d.cx.run_until_parked();
    let mut rows = Vec::new();
    for i in 0..10 {
        d.keys("enter");
        assert_eq!(d.state()["hit"], i);
        rows.push(page.read_with(d.cx, |p, _| p.page.at().row));
    }
    assert!(rows[9] > 500 && rows.is_sorted(), "{rows:?}");
    d.keys("enter");
    assert_eq!(d.state()["hit"], 0);
    d.keys("shift-enter");
    assert_eq!(d.state()["hit"], 9);
}

#[gpui_kit::test]
fn a_changed_follow_up_is_there_after_coming_back(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 0, cx);
    let kept = |d: &mut Desk| {
        let hub = d.page.read_with(d.cx, |p, _| p.hub.clone());
        hub.read_with(d.cx, |h, _| text(&h.rows("meetings")[0], "follow_up").to_string())
    };
    d.click("follow-up");
    assert!(d.state()["draft"].as_str().unwrap().starts_with("Hi Ada, Alan, Grace,"));
    // One that was only looked at is not saved.
    d.show(View::Meeting(K.into()));
    assert_eq!(kept(&mut d), "");
    d.click("follow-up");
    d.click("draft-field");
    d.keys("cmd-a");
    d.cx.simulate_input("Hi all");
    d.show(View::Meeting(K.into()));
    assert_eq!(kept(&mut d), "Hi all");
    d.click("follow-up");
    assert_eq!(d.state()["draft"], "Hi all");
}

#[gpui_kit::test]
fn a_pressed_sentence_is_pinned_and_taken_back(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 0, cx);
    d.click("summary-block-0");
    let said = d.state()["saying"].as_str().unwrap().to_string();
    assert!(SUMMARY.contains(&said));
    d.keys("down enter");
    assert_eq!(d.state()["saying"], Value::Null);
    let pins: Vec<Row> = d.items().into_iter().filter(|r| text(r, "status") == "note").collect();
    assert_eq!((pins.len(), text(&pins[0], "text")), (1, said.as_str()));
    assert_eq!(text(&pins[0], "meeting_id"), "cal:review");
    d.undo();
    assert_eq!(d.with("note"), 0);
}

#[gpui_kit::test]
fn meetings_shows_the_last_two_with_tasks(cx: &mut TestAppContext) {
    let mut d = Desk::open(meeting(read()), 3, cx);
    let hub = d.page.read_with(d.cx, |p, _| p.hub.clone());
    let mut rows = Vec::new();
    for (i, id) in ["cal:b", "cal:c"].into_iter().enumerate() {
        let end = now_ms() - 86_400_000 * (i as i64 + 1);
        let m = meeting(json!({ "id": id, "title": id, "starts_at": end - 1_800_000, "ends_at": end }));
        let mut t = task(20 + i);
        t.insert("meeting_id".into(), json!(id));
        rows.push(Change::added("meetings", m.clone(), Value::Object(m)));
        rows.push(Change::added("items", t.clone(), Value::Object(t)));
    }
    hub.update(d.cx, |h, cx| h.apply(&rows, cx));
    d.show(View::List);
    assert!(d.has("approve:work:cal:review") && d.has("approve:work:cal:b"));
    assert!(!d.has("approve:work:cal:c") && d.has("approve-all"));
    let page = d.page.clone();
    page.update(d.cx, |p, _| p.cursor = Some("approve:work:cal:b".into()));
    d.keys("enter");
    assert!(page.read_with(d.cx, |p, _| p.view == View::Meeting("work:cal:b".into())));
    d.show(View::List);
    d.click("approve-all");
    let state = page.read_with(d.cx, |p, cx| p.bridge_state(cx)["view"].clone());
    assert_eq!(
        (&state["kind"], &state["show"]),
        (&json!("all"), &json!("Tasks to approve"))
    );
}
