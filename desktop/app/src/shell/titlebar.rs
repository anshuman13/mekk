// The top row over the transparent native title bar: room for the traffic lights, the sidebar's button, the recent places,
// Back and Forward, and the tabs. The window moves by it (a double click zooms as the system setting says).
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::tabs::{Look, Shown};
use super::{Back, Forward, NewTab, ReopenTab, ToggleSidebar, frames};
use crate::sidebar::{W, list_w, parts};
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, file_icon, kit, tokens};

pub const H: Pixels = px(42.);
// Where the traffic lights sit, centred in the row.
pub const LIGHTS: Point<Pixels> = Point { x: px(17.), y: px(14.) };
const TAB_W: Pixels = px(220.);
const TAB_LEAST: Pixels = px(48.);
const TAB_H: Pixels = px(26.);
// The left edge of the sidebar's button, and of the three before the tabs.
const TOGGLE_X: Pixels = px(89.);
const WAYS_X: Pixels = px(140.);

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Strip {
    pub tabs: Vec<Shown>,
    pub at: usize,
    pub back: bool,
    pub forward: bool,
    pub recent: Vec<Look>,
    // A tab was closed that can come back.
    pub closed: bool,
    // The width of the sidebar, none while it is hidden. The tabs begin where it ends.
    pub side: Option<Pixels>,
}

pub enum Ask {
    Pick(usize),
    Close(usize),
    CloseOthers(usize),
    CloseAfter(usize),
    Pin(usize),
    Copy(usize),
    // One of the recent places.
    Recent(usize),
}

pub struct TitleBar {
    strip: Strip,
}

impl EventEmitter<Ask> for TitleBar {}

impl TitleBar {
    pub fn new() -> Self {
        Self {
            strip: Strip::default(),
        }
    }

    pub fn show(&mut self, strip: Strip, cx: &mut Context<Self>) {
        if self.strip != strip {
            self.strip = strip;
            cx.notify();
        }
    }

    fn asks(
        &self,
        label: &'static str,
        icon: &'static str,
        i: usize,
        ask: fn(usize) -> Ask,
        cx: &Context<Self>,
    ) -> Entry {
        let bar = cx.entity();
        Entry::new(label, icon, move |_, cx| bar.update(cx, |_, cx| cx.emit(ask(i))))
    }

    fn tab_menu(&self, i: usize, cx: &Context<Self>) -> Vec<Entry> {
        let tabs = &self.strip.tabs;
        let alone = tabs.len() < 2;
        let pinned = tabs[i].pinned;
        let last = tabs[i + 1..].iter().all(|t| t.pinned);
        vec![
            self.asks(if pinned { "Unpin" } else { "Pin" }, "pinned", i, Ask::Pin, cx),
            self.asks("Duplicate", "copy", i, Ask::Copy, cx),
            Entry::new("Reopen last closed tab", "refresh", |window, cx| {
                window.dispatch_action(Box::new(ReopenTab), cx);
            })
            .keys("secondary-shift-t")
            .disabled(!self.strip.closed)
            .apart(),
            self.asks("Close tab", "close", i, Ask::Close, cx)
                .keys("secondary-w")
                .disabled(alone)
                .apart(),
            self.asks("Close other tabs", "close-all", i, Ask::CloseOthers, cx)
                .keys("secondary-alt-w")
                .disabled(alone),
            self.asks("Close tabs after", "close-all", i, Ask::CloseAfter, cx)
                .disabled(last),
        ]
    }

    fn tab(&self, i: usize, shown: &Shown, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let (look, pinned) = (&shown.look, shown.pinned);
        let on = i == self.strip.at;
        let ink = if on { c.fg_strong } else { c.fg_muted.opacity(0.6) };
        // Grey in every theme, as in Linear.
        let fill = if on { c.card } else { c.surf_bg };
        let hover = c.card.opacity(0.6);
        let close = (self.strip.tabs.len() > 1 && !pinned).then(|| {
            div()
                .id(("tab-close", i))
                .absolute()
                .right(tokens::SPACE_4)
                .flex()
                .items_center()
                .justify_center()
                .size(tokens::H_PILL)
                .rounded(tokens::R_ROW)
                .bg(fill)
                .opacity(0.)
                .group_hover(kit::ROW_GROUP, |s| s.opacity(1.))
                .child(parts::icon("close", tokens::ICON, c.fg_muted))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(Ask::Close(i));
                }))
        });
        let lead = match look.state {
            Some(state) => parts::sign(state, c),
            None if look.icon == "file" => file_icon::icon(&look.name, false, false),
            None => parts::icon(look.icon, tokens::ICON, ink),
        };
        let tab = div()
            .id(("tab", i))
            .debug_selector(move || format!("tab-{i}"))
            .group(kit::ROW_GROUP)
            .relative()
            .flex()
            .items_center()
            .gap(tokens::SPACE_6)
            .w_full()
            .h(TAB_H)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .bg(fill)
            .text_size(tokens::TEXT_SMALL)
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .when(!on, |d| d.hover(move |d| d.bg(hover)))
            .child(lead.flex_none())
            .children((!pinned).then(|| kit::cut(look.name.clone()).flex_1().min_w_0()))
            .when(look.unsaved, |d| {
                d.child(
                    div()
                        .id(("tab-unsaved", i))
                        .flex_none()
                        .aria_label("Not saved")
                        .child(parts::icon("circle-filled", tokens::ICON_SMALL, ink)),
                )
            })
            .when(pinned, |d| d.tip(look.name.clone()))
            .children(close)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Ask::Pick(i))));
        let entries = Rc::new(self.tab_menu(i, cx));
        div()
            .map(|d| match pinned {
                true => d.flex_none(),
                false => d.flex_1().min_w(TAB_LEAST).max_w(TAB_W),
            })
            .child(menu::on_right_click(&format!("tab-{i}"), tab, entries))
            .into_any_element()
    }

    fn way(
        id: &'static str,
        icon: &str,
        tip: &'static str,
        on: bool,
        act: Box<dyn Action>,
        c: &Colors,
    ) -> Stateful<Div> {
        let button = if on {
            parts::act(id, icon, c)
        } else {
            parts::act_off(id, icon, c)
        };
        button
            .size(tokens::H_CONTROL)
            .debug_selector(move || id.into())
            .tip(tip)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(on, |d| {
                d.on_click(move |_, window, cx| window.dispatch_action(act.boxed_clone(), cx))
            })
    }
}

impl Render for TitleBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        frames::drew("titlebar", cx);
        let c = Theme::of(cx).c;
        let recent = self.strip.recent.iter().enumerate().map(|(i, look)| {
            let bar = cx.entity();
            Entry::new(look.name.clone(), look.icon, move |_, cx| {
                bar.update(cx, |_, cx| cx.emit(Ask::Recent(i)));
            })
        });
        let recent: Vec<Entry> = recent.collect();
        let clock = div()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(menu::icon("recent", "history", "Recent", recent));
        let ways = div()
            .absolute()
            .left(WAYS_X)
            .flex()
            .items_center()
            .gap(tokens::SPACE_4)
            .child(clock)
            .child(Self::way(
                "go-back",
                "arrow-left",
                "Back (⌘[)",
                self.strip.back,
                Box::new(Back),
                &c,
            ))
            .child(Self::way(
                "go-forward",
                "arrow-right",
                "Forward (⌘])",
                self.strip.forward,
                Box::new(Forward),
                &c,
            ));
        let new = Self::way("tab-new", "add", "New tab (⌘T)", true, Box::new(NewTab), &c);
        let looks = self.strip.tabs.iter().enumerate();
        let tabs: Vec<AnyElement> = looks.map(|(i, look)| self.tab(i, look, &c, cx)).collect();
        // The buttons before the tabs keep their room beside a narrow sidebar.
        let wide = window.viewport_size().width;
        let start = self.strip.side.map_or(W, |side| list_w(side, wide).max(W));
        div()
            .id("titlebar")
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            .h(H)
            .pl(start)
            .pr(tokens::SPACE_16)
            .bg(c.surf_chrome)
            .child(
                Self::way(
                    "sidebar-toggle",
                    "layout-sidebar-left",
                    "Sidebar (⌘B)",
                    true,
                    Box::new(ToggleSidebar),
                    &c,
                )
                .absolute()
                .left(TOGGLE_X),
            )
            .child(ways)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(tokens::SPACE_4)
                    .children(tabs)
                    .child(new),
            )
            .on_mouse_down(MouseButton::Left, |e, window, _| {
                if e.click_count >= 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            })
    }
}
