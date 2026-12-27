use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{App, AppContext, Entity, TestAppContext};

use super::{Every, Place, SECOND, Scope, Ticking, every, set, showing, ticking, wait};
use crate::sidebar::Page;

const MINUTE: Duration = Duration::from_secs(60);

#[test]
fn a_timer_runs_only_while_its_scope_shows() {
    let t0 = Instant::now();
    let now = t0 + SECOND * 10;
    let at = |visible, active| Place {
        visible,
        active,
        page: Page::Tasks,
        sidebar: true,
        chat: false,
        shown: Some(t0),
    };
    let wait = |p: Place, scope| p.wait(scope, Some(t0), MINUTE, now);
    let left = Some(SECOND * 50);
    let front = at(true, true);
    assert_eq!(wait(front, Scope::Window), left);
    assert_eq!(wait(front, Scope::Page(Page::Tasks)), left);
    assert_eq!(wait(front, Scope::Page(Page::Home)), None);
    assert_eq!(wait(front, Scope::Sidebar), left);
    let closed = Place {
        sidebar: false,
        ..front
    };
    assert_eq!(wait(closed, Scope::Sidebar), None);
    let behind = at(true, false);
    assert_eq!(wait(behind, Scope::Clock), left);
    assert_eq!(wait(behind, Scope::Window), None);
    assert_eq!(wait(behind, Scope::Page(Page::Tasks)), None);
    assert_eq!(wait(at(false, false), Scope::Clock), None);
    assert_eq!(wait(at(false, true), Scope::Window), None);
    // Overdue, never run, and shown again since the last run: at once.
    let now_due = Some(Duration::ZERO);
    assert_eq!(front.wait(Scope::Window, Some(t0), SECOND, now), now_due);
    assert_eq!(front.wait(Scope::Window, None, MINUTE, now), now_due);
    let again = Place {
        shown: Some(now),
        ..behind
    };
    assert_eq!(again.wait(Scope::Window, Some(t0), MINUTE, now), now_due);
    assert_eq!(again.wait(Scope::Page(Page::Home), Some(t0), MINUTE, now), None);
}

#[test]
fn a_chat_is_watched_only_on_screen_in_the_front_window() {
    let watched = |visible, active, chat| {
        let page = if chat { Page::Chat } else { Page::Home };
        let (sidebar, shown) = (true, None);
        Place {
            visible,
            active,
            page,
            sidebar,
            chat,
            shown,
        }
        .watches()
    };
    assert!(watched(true, true, true));
    assert!(!watched(true, false, true), "behind another window");
    assert!(!watched(false, true, true), "hidden");
    assert!(!watched(true, true, false), "covered by a page");
}

#[derive(Default)]
struct Owner {
    ran: usize,
    every: Option<Entity<Every>>,
    clocks: Vec<Ticking>,
}

fn front(cx: &mut App) {
    set(cx, |p| (p.visible, p.active) = (true, true));
}

fn pass(cx: &mut TestAppContext, d: Duration) {
    // In steps, as each timer sets the next one when it fires.
    for _ in 0..d.as_secs() {
        cx.executor().advance_clock(SECOND);
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_poll_stops_out_of_sight_and_catches_up_once(cx: &mut TestAppContext) {
    let owner = cx.new(|cx| Owner {
        every: Some(every(MINUTE, Scope::Page(Page::Board), cx, |o: &mut Owner, _| {
            o.ran += 1
        })),
        ..Owner::default()
    });
    let ran = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        owner.read_with(cx, |o, _| o.ran)
    };
    cx.update(front);
    assert_eq!(ran(cx), 0);
    cx.update(|cx| showing(Page::Board, false, cx));
    assert_eq!(ran(cx), 1);
    pass(cx, MINUTE * 2);
    assert_eq!(ran(cx), 3);
    // Behind another window, then hidden: nothing, and once when it shows.
    cx.update(|cx| set(cx, |p| p.active = false));
    pass(cx, MINUTE * 5);
    assert_eq!(ran(cx), 3);
    cx.update(|cx| set(cx, |p| p.visible = false));
    pass(cx, MINUTE * 5);
    assert_eq!(ran(cx), 3);
    cx.update(|cx| set(cx, |p| p.visible = true));
    assert_eq!(ran(cx), 4);
    pass(cx, MINUTE * 2);
    assert_eq!(ran(cx), 4);
    cx.update(front);
    assert_eq!(ran(cx), 5);
    // Another page, and back within the period.
    cx.update(|cx| showing(Page::Home, false, cx));
    cx.update(|cx| showing(Page::Board, false, cx));
    assert_eq!(ran(cx), 5);
    owner.update(cx, |o, cx| o.every.as_ref().unwrap().update(cx, |e, cx| e.due(cx)));
    assert_eq!(ran(cx), 6);
    owner.update(cx, |o, _| o.every = None);
    pass(cx, MINUTE * 2);
    assert_eq!(ran(cx), 6);
}

#[gpui_kit::test]
fn all_clocks_share_one_tick(cx: &mut TestAppContext) {
    cx.update(front);
    let owner = cx.new(|cx| {
        let clocks = (0..2).map(|_| ticking(cx, |o: &mut Owner, _| o.ran += 1)).collect();
        Owner {
            clocks,
            ..Owner::default()
        }
    });
    cx.run_until_parked();
    let from = owner.read_with(cx, |o, _| o.ran);
    let ticker = cx.update(|cx| cx.global::<super::Wake>().ticker.clone());
    pass(cx, SECOND * 5);
    assert_eq!(owner.read_with(cx, |o, _| o.ran), from + 10);
    owner.read_with(cx, |o, _| {
        assert!(o.clocks.iter().all(|c| c._ticker.entity_id() == ticker.entity_id()));
    });
    owner.update(cx, |o, _| o.clocks.clear());
    cx.run_until_parked();
    assert!(ticker.upgrade().is_none(), "the tick goes on with no clock");
}

#[gpui_kit::test]
fn asking_again_waits_for_the_page(cx: &mut TestAppContext) {
    cx.update(front);
    let done = Rc::new(Cell::new(false));
    let set_done = done.clone();
    cx.spawn(async move |mut cx| {
        wait(SECOND * 5, Scope::Page(Page::Travel), &mut cx).await;
        set_done.set(true);
    })
    .detach();
    pass(cx, MINUTE);
    assert!(!done.get());
    cx.update(|cx| showing(Page::Travel, false, cx));
    cx.run_until_parked();
    assert!(done.get());
}
