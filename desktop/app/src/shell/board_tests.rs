// The page of a task on the Board, in the window.
use std::time::Duration;

use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::Shell;
use super::open_file_tests::{go, state, window};
use crate::hub::board;
use crate::hub::board::rules::read_view;
use crate::hub::search::Open;
use crate::hub::search::rules::Kind;
use crate::sidebar::Page;

const LINK: &str = "![Order](sketch:refunds/order)";

// The window on the Board, with one task per title.
pub fn on_board<'a>(titles: &[&str], cx: &'a mut TestAppContext) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let (shell, cx) = window(cx);
    cx.update(|_, cx| board::init(cx));
    go(&shell, Page::Board, cx);
    for title in titles {
        new_task(&shell, cx);
        cx.simulate_input(title);
        click("task-create", cx);
    }
    (shell, cx)
}

fn new_task(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let board = shell.read_with(cx, |s, _| s.board.clone());
    cx.update(|window, cx| board.update(cx, |b, cx| b.new_task("ideas", window, cx)));
    cx.run_until_parked();
}

// The columns in place of the list, as its menu does.
pub fn in_columns(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let board = shell.read_with(cx, |s, _| s.board.clone());
    board.update(cx, |b, cx| b.show_columns(true, cx));
    cx.run_until_parked();
}

fn click(what: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(what).expect(what).center();
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn press(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

pub fn cards(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<Row> {
    let hub = shell.read_with(cx, |s, _| s.hub.clone());
    hub.read_with(cx, |h, _| h.rows("items").to_vec())
}

pub fn open(shell: &Entity<Shell>, title: &str, cx: &mut VisualTestContext) {
    let all = cards(shell, cx);
    let row = all.iter().find(|r| text(r, "title") == title).expect("the task");
    let (board, id) = (shell.read_with(cx, |s, _| s.board.clone()), text(row, "id").to_owned());
    cx.update(|window, cx| board.update(cx, |b, cx| b.open(&id, window, cx)));
    cx.run_until_parked();
}

fn task(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    state(shell, cx)["board"]["task"].clone()
}

#[gpui_kit::test]
fn a_task_is_saved_while_it_is_typed_and_keeps_it(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Print labels"], cx);
    open(&shell, "Print labels", cx);
    click("task-title", cx);
    press("end", cx);
    cx.simulate_input(" on the phone");
    // Enter goes on to the description.
    press("enter", cx);
    cx.simulate_input("From the list of prices");
    // Nothing was left or closed: the clock alone saves it.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    let row = cards(&shell, cx).remove(0);
    assert_eq!(text(&row, "title"), "Print labels on the phone");
    assert_eq!(text(&row, "text"), "From the list of prices");
    // Typed and closed at once.
    cx.simulate_input(", one each");
    press("escape escape", cx);
    assert_eq!(task(&shell, cx), Value::Null);
    open(&shell, "Print labels on the phone", cx);
    assert_eq!(task(&shell, cx)["text"], "From the list of prices, one each");
}

#[gpui_kit::test]
fn a_new_task_keeps_what_was_typed_until_it_is_made(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&[], cx);
    new_task(&shell, cx);
    cx.simulate_input("Read the opening hours");
    press("enter", cx);
    cx.simulate_input("Every shop has its own");
    click("Board", cx);
    assert_eq!(cards(&shell, cx).len(), 0);
    new_task(&shell, cx);
    let kept = task(&shell, cx);
    assert_eq!(
        (&kept["title"], &kept["text"]),
        (&json!("Read the opening hours"), &json!("Every shop has its own"))
    );
    click("task-create", cx);
    let row = cards(&shell, cx).remove(0);
    assert_eq!((text(&row, "board"), text(&row, "status")), ("ideas", "card"));
    assert_eq!(text(&row, "text"), "Every shop has its own");
    // The next one starts empty.
    new_task(&shell, cx);
    assert_eq!(task(&shell, cx)["title"], "");
}

#[gpui_kit::test]
fn the_text_around_a_sketch_is_kept(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Refunds"], cx);
    let hub = shell.read_with(cx, |s, _| s.hub.clone());
    let row = cards(&shell, cx).remove(0);
    let was = format!("Before\n{LINK}\n![x](https://example.com/x.png)\n\nAfter");
    let patch = json!({ "text": was }).as_object().cloned().unwrap();
    hub.update(cx, |h, cx| h.update(row, patch, cx));
    cx.run_until_parked();
    open(&shell, "Refunds", cx);
    assert_eq!(task(&shell, cx)["sketches"][0]["sketch"], "order");
    press("escape", cx);
    assert_eq!(text(&cards(&shell, cx)[0], "text"), was);
}

#[gpui_kit::test]
fn next_and_previous_walk_the_column(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Second", "First"], cx);
    in_columns(&shell, cx);
    open(&shell, "First", cx);
    assert_eq!(task(&shell, cx)["place"], json!([1, 2]));
    click("task-next", cx);
    let now = task(&shell, cx);
    assert_eq!((&now["title"], &now["place"]), (&json!("Second"), &json!([2, 2])));
    click("task-previous", cx);
    assert_eq!(task(&shell, cx)["title"], "First");
}

#[gpui_kit::test]
fn the_tasks_are_listed_beside_an_open_one(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Second", "First"], cx);
    in_columns(&shell, cx);
    assert!(cx.debug_bounds("board-nav-Second").is_none());
    open(&shell, "First", cx);
    click("board-nav-Second", cx);
    assert_eq!(task(&shell, cx)["title"], "Second");
    press("up", cx);
    assert_eq!(task(&shell, cx)["title"], "First");
    // Mordin's pages come back for the asking, and the tasks with the Board.
    let sidebar = shell.read_with(cx, |s, _| s.sidebar.clone());
    click("act-Mordin", cx);
    assert!(cx.debug_bounds("board-nav-Second").is_none());
    click("page-board", cx);
    assert!(cx.debug_bounds("board-nav-Second").is_some());
    // The columns have no list beside them.
    press("escape", cx);
    assert!(cx.debug_bounds("board-nav-Second").is_none());
    assert!(sidebar.read_with(cx, |s, _| s.panel()).is_some());
}

fn on_projects(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, cx) = on_board(&[], cx);
    go(&shell, Page::Projects, cx);
    (shell, cx)
}

fn names(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    let list = state(shell, cx)["board"]["projects"]["list"].clone();
    let name = |p: &Value| p["name"].as_str().unwrap().to_owned();
    list.as_array().unwrap().iter().map(name).collect()
}

fn new_project(name: &str, cx: &mut VisualTestContext) {
    let first = cx.debug_bounds("projects-first").is_some();
    click(if first { "projects-first" } else { "projects-new" }, cx);
    cx.simulate_input(name);
    press("enter", cx);
}

#[gpui_kit::test]
fn a_task_made_in_a_project_is_in_it(cx: &mut TestAppContext) {
    let (shell, cx) = on_projects(cx);
    new_project("Till", cx);
    assert_eq!(state(&shell, cx)["board"]["projects"]["open"], "Till");
    click("project-new-task", cx);
    cx.simulate_input("Work without a network");
    click("task-create", cx);
    let list = state(&shell, cx)["board"]["projects"]["list"].clone();
    assert_eq!(list, json!([{ "name": "Till", "status": "Not started" }]));
    // The way back from the task is its project, and from there the table.
    click("project-task-Work without a network", cx);
    assert_eq!(task(&shell, cx)["project"], "Till");
    press("escape", cx);
    assert_eq!(state(&shell, cx)["board"]["projects"]["open"], "Till");
    press("escape", cx);
    assert_eq!(state(&shell, cx)["board"]["projects"]["open"], Value::Null);
}

#[gpui_kit::test]
fn projects_move_and_a_new_name_goes_to_the_tasks(cx: &mut TestAppContext) {
    let (shell, cx) = on_projects(cx);
    for name in ["Till", "Labels"] {
        new_project(name, cx);
        press("escape", cx);
    }
    assert_eq!(names(&shell, cx), ["Till", "Labels"]);
    // Labels was opened last, so the keys act on it.
    press("alt-up", cx);
    assert_eq!(names(&shell, cx), ["Labels", "Till"]);
    press("enter", cx);
    click("project-new-task", cx);
    cx.simulate_input("Print them");
    click("task-create", cx);
    click("project-title", cx);
    press("end", cx);
    cx.simulate_input(" and prices");
    press("enter", cx);
    assert_eq!(names(&shell, cx), ["Labels and prices", "Till"]);
    let rows = cards(&shell, cx);
    let card = rows.iter().find(|r| text(r, "status") == "card").unwrap();
    assert_eq!(text(card, "group_name"), "Labels and prices");
    // A name that is taken is not.
    click("project-title", cx);
    press("cmd-a", cx);
    cx.simulate_input("Till");
    press("enter", cx);
    assert_eq!(names(&shell, cx), ["Labels and prices", "Till"]);
}

#[gpui_kit::test]
fn a_subtask_is_under_its_task_and_not_on_the_board(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Print labels"], cx);
    in_columns(&shell, cx);
    open(&shell, "Print labels", cx);
    click("subtask-add", cx);
    cx.simulate_input("Pick the products");
    press("enter", cx);
    cx.simulate_input("Choose the printer");
    press("enter", cx);
    press("escape", cx);
    assert_eq!(
        task(&shell, cx)["subtasks"],
        json!(["Pick the products", "Choose the printer"])
    );
    assert_eq!(
        state(&shell, cx)["board"]["columns"][0]["cards"],
        json!(["Print labels"])
    );
    click("subtask-Pick the products", cx);
    let now = task(&shell, cx);
    assert_eq!(
        (&now["parent"], &now["place"]),
        (&json!("Print labels"), &json!([1, 2]))
    );
    // Escape goes to its task first.
    press("escape", cx);
    assert_eq!(task(&shell, cx)["title"], "Print labels");
    press("escape", cx);
    assert_eq!(task(&shell, cx), Value::Null);
}

fn board(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    state(shell, cx)["board"].clone()
}

fn done(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let board = shell.read_with(cx, |s, _| s.board.clone());
    cx.update(|window, cx| board.update(cx, |b, cx| b.choose_status("done", window, cx)));
    cx.run_until_parked();
}

fn undo(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let board = shell.read_with(cx, |s, _| s.board.clone());
    board.update(cx, |b, cx| b.undo_last(cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn done_goes_to_the_board_and_undo_brings_the_task_back(cx: &mut TestAppContext) {
    let (shell, cx) = on_projects(cx);
    new_project("Till", cx);
    click("project-new-task", cx);
    cx.simulate_input("Print a receipt");
    click("task-create", cx);
    click("project-task-Print a receipt", cx);
    done(&shell, cx);
    let now = state(&shell, cx);
    assert_eq!((&now["page"], &now["board"]["task"]), (&json!("board"), &Value::Null));
    assert_eq!(now["board"]["projects"]["open"], Value::Null);
    assert_eq!(now["board"]["note"], "Moved to Done");
    assert_eq!(now["board"]["first"], json!([["Till", "Done"]]));
    undo(&shell, cx);
    assert_eq!(board(&shell, cx)["first"], json!([["Till", "Not started"]]));
}

#[gpui_kit::test]
fn a_subtask_that_is_done_goes_back_to_its_task(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Print labels"], cx);
    open(&shell, "Print labels", cx);
    click("subtask-add", cx);
    cx.simulate_input("Pick the products");
    press("enter", cx);
    press("escape", cx);
    click("subtask-Pick the products", cx);
    done(&shell, cx);
    assert_eq!(task(&shell, cx)["title"], "Print labels");
}

#[gpui_kit::test]
fn back_from_a_found_task_keeps_the_words(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Print labels", "Print prices", "Open on Sunday"], cx);
    press("/", cx);
    cx.simulate_input("print");
    let hits = json!({ "words": "print", "hits": ["Print prices", "Print labels"] });
    assert_eq!(board(&shell, cx)["find"], hits);
    press("down down enter", cx);
    assert_eq!(task(&shell, cx)["title"], "Print labels");
    press("escape", cx);
    assert_eq!((&board(&shell, cx)["find"], &task(&shell, cx)), (&hits, &Value::Null));
    // The words become a task when none has them.
    click("board-find", cx);
    press("cmd-a", cx);
    cx.simulate_input("Voucher by phone");
    click("find-make", cx);
    assert_eq!(task(&shell, cx)["title"], "Voucher by phone");
    undo(&shell, cx);
    assert_eq!(task(&shell, cx), Value::Null);
    assert_eq!(cards(&shell, cx).len(), 3);
}

#[gpui_kit::test]
fn a_result_of_search_opens_on_the_board_and_back_returns(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Print labels"], cx);
    let id = text(&cards(&shell, cx)[0], "id").to_owned();
    cx.update(|_, cx| crate::hub::search::init(cx));
    go(&shell, Page::HubSearch, cx);
    cx.simulate_input("labels");
    press("enter", cx);
    let now = state(&shell, cx);
    assert_eq!(
        (&now["page"], &now["board"]["task"]["title"]),
        (&json!("board"), &json!("Print labels"))
    );
    press("escape", cx);
    let now = state(&shell, cx);
    assert_eq!(
        (&now["page"], &now["hubSearch"]["query"]),
        (&json!("hub-search"), &json!("labels"))
    );
    assert_eq!(now["board"]["task"], Value::Null);
    // One that is gone says so, and the results stay.
    let gone = Open {
        kind: Kind::Board,
        profile: "work".into(),
        id: format!("{id}-gone"),
        said: None,
    };
    shell.update_in(cx, |s, window, cx| s.open_hit(&gone, window, cx));
    cx.run_until_parked();
    let now = state(&shell, cx);
    assert_eq!(
        (&now["page"], &now["note"]),
        (&json!("hub-search"), &json!("This task was deleted"))
    );
}

#[gpui_kit::test]
fn a_task_without_a_project_is_two_presses_away(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Change the lamp"], cx);
    click("board-project-No project", cx);
    click("project-task-Change the lamp", cx);
    assert_eq!(task(&shell, cx)["title"], "Change the lamp");
    // The list has no tasks in the side bar, and Back goes the same way.
    assert!(cx.debug_bounds("board-nav-Change the lamp").is_none());
    press("escape", cx);
    assert_eq!(board(&shell, cx)["projects"]["open"], "");
    press("escape", cx);
    assert_eq!(board(&shell, cx)["projects"]["open"], Value::Null);
}

#[gpui_kit::test]
fn a_task_opened_from_the_board_is_no_idea_any_more(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Remind the customer"], cx);
    let hub = shell.read_with(cx, |s, _| s.hub.clone());
    let row = cards(&shell, cx).remove(0);
    let patch = json!({ "idea": 1 }).as_object().cloned().unwrap();
    hub.update(cx, |h, cx| h.update(row, patch, cx));
    cx.run_until_parked();
    open(&shell, "Remind the customer", cx);
    assert_eq!(cards(&shell, cx)[0]["idea"], Value::Null);
}

#[gpui_kit::test]
fn the_columns_are_remembered_beside_the_project(cx: &mut TestAppContext) {
    let (shell, cx) = on_board(&["Print labels"], cx);
    assert_eq!(board(&shell, cx)["shows"], "list");
    in_columns(&shell, cx);
    let kept = shell.read_with(cx, |s, _| {
        std::fs::read_to_string(s.dir.join("gpui-board.json")).unwrap()
    });
    assert!(read_view(Some(&kept)).columns);
    open(&shell, "Print labels", cx);
    assert!(cx.debug_bounds("board-nav-Print labels").is_some());
}
