// The frame of the page under its head (head.rs): the body in the middle, and the chat of a
// task's agent or the history at the right, in the place of the conversation. In a narrow window that fills the page.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::head::{hide_button, side_head};
use super::rules::{self, Layout};
use super::{BuildPage, Shown, Side};
use crate::chat::build::plain_name;
use crate::protocol::{BuildAct, BuildView};
use crate::shell::frames;
use crate::theme::kit::Tip;
use crate::theme::{Colors, Theme, dialog, kit, tokens};
use crate::time::now_ms;

impl Render for BuildPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        frames::drew("build page", cx);
        self.times = self.times_now();
        self.follow_live(window, cx);
        self.follow_keys(window, cx);
        let c = Theme::of(cx).c;
        let covered = self.layout() == Layout::Alone;
        let wide = rules::talk_width(f32::from(self.room));
        if self.plan_state.wipes() {
            cx.defer_in(window, |p, window, cx| p.wipe_field(window, cx));
        }
        if self.question_moved(cx) {
            cx.defer_in(window, |p, window, cx| p.follow_question(window, cx));
        }
        let side = self.side_on().filter(|_| !self.enlarged());
        let side = side.map(|side| self.side_panel(side, wide, &c, cx));
        let middle = (side.is_none() || wide.is_some()).then(|| self.middle(covered, &c, cx));
        if self.pictures.wanted() {
            cx.defer_in(window, |p, window, cx| p.read_pictures(window, cx));
        }
        let back = match self.shown() {
            Some(Shown::Build(view)) => self.back_window(view, &c, cx),
            _ => None,
        };
        // A drawing shows it under itself, and so does the window of Send back.
        let refused = self.refused.clone().filter(|_| !self.is_live(cx) && back.is_none());
        let refused = refused.map(|why| {
            let close = kit::icon_button("build-page-refused-close", "Close", "close", &c)
                .tip("Close")
                .on_click(cx.listener(|p, _, _, cx| {
                    p.refused = None;
                    cx.notify();
                }));
            kit::note(why, c.err, vec![close], &c)
        });
        self.with_keys(div(), cx)
            .relative()
            .flex()
            .size_full()
            .bg(c.surf_bg)
            .text_color(c.fg)
            .text_size(tokens::TEXT_BODY)
            .line_height(tokens::LINE_BODY)
            .children(middle)
            .children(side)
            .children(refused)
            .children(self.stops.then(|| Self::stop_dialog(cx)))
            .children(self.agent_state.over.map(|n| Self::start_over_dialog(n, cx)))
            .children(self.agent_state.aside.map(|n| Self::aside_dialog(n, cx)))
            .children(back)
    }
}

impl BuildPage {
    fn middle(&self, covered: bool, c: &Colors, cx: &Context<Self>) -> Div {
        let shown = self.shown();
        let failed = self.plan_failed.as_ref().or(self.view_failed.as_ref()).map(|why| {
            let retry =
                kit::button("build-page-retry", "Retry", c).on_click(cx.listener(|p, _, _, cx| p.read_again(cx)));
            crate::theme::failed(cx, why.clone(), Some(retry), c)
        });
        let body = match &shown {
            Some(Shown::Plan(plan)) => vec![self.plan_body(plan, c, cx)],
            Some(Shown::Build(view)) => vec![self.build(view, c, cx)],
            None if failed.is_some() => Vec::new(),
            None => vec![kit::loading("build-page-loading", 4).into_any_element()],
        };
        // What an agent asks shows over the box of the conversation, or here while that is covered.
        let asks = if covered && (self.side_on().is_none() || self.enlarged()) {
            self.asks(cx)
        } else {
            Vec::new()
        };
        let page = div().flex().flex_col().flex_1().min_w_0().h_full();
        if self.is_live(cx) {
            return page.children(self.live_body(asks, c, cx));
        }
        let column = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(self.column())
            .mx_auto()
            .px(tokens::SPACE_40)
            .pt(tokens::SPACE_24)
            // Room for the note at the foot.
            .pb(tokens::SPACE_48)
            .children(failed)
            .children(asks.into_iter().map(|a| a.mb(tokens::SPACE_24)))
            .children(body);
        page.child(
            div()
                .id("build-page")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(column),
        )
    }

    fn build(&self, view: &BuildView, c: &Colors, cx: &Context<Self>) -> AnyElement {
        if let Some(picture) = self.built_large(view, c, cx) {
            return picture.into_any_element();
        }
        let task = self.task_on().and_then(|n| self.built_task(view, n, c, cx));
        let body = match (task, self.feature_on(view)) {
            (Some(page), _) => page,
            (None, Some(part)) => self.feature_body(view, part, c, cx),
            (None, None) => self.features_body(view, c, cx),
        };
        div()
            .flex()
            .flex_col()
            .children(self.over_build(view, c, cx))
            .child(body)
            .into_any_element()
    }

    fn asks(&self, cx: &App) -> Vec<Div> {
        let cards = self.host.upgrade().map(|h| h.read(cx).cards()).unwrap_or_default();
        cards.into_iter().map(|card| div().flex_none().child(card)).collect()
    }

    fn side_panel(&self, side: Side, wide: Option<f32>, c: &Colors, cx: &Context<Self>) -> Div {
        let (title, body): (SharedString, _) = match side {
            Side::Task(n) if wide.is_none() => (self.side_title(n), self.agent_chat(n, &self.log, c, cx)),
            Side::Task(n) => ("Agent of this task".into(), self.agent_chat(n, &self.log, c, cx)),
            Side::History => (
                "What the engine did".into(),
                self.history_body(self.history.as_ref(), c, cx),
            ),
            Side::Tried => ("Open it".into(), self.tried_body(c)),
        };
        let bar = side_head(title, c);
        let bar = if wide.is_none() {
            let back = kit::icon_button("build-side-close", "Back", "arrow-left", c)
                .debug_selector(|| "build-side-close".into())
                .tip("Back")
                .on_click(cx.listener(|p, _, _, cx| p.close_side(cx)));
            div()
                .flex()
                .items_center()
                .pl(tokens::SPACE_8)
                .child(back)
                .child(bar.flex_1().min_w_0())
        } else {
            let main = Self::plain_button("build-side-close", "Main session", cx, |p, _, cx| p.close_side(cx));
            // The head of the page has it for Open it.
            let main = Some(main).filter(|_| side != Side::Tried);
            bar.children(main).child(hide_button(cx.entity(), c))
        };
        // The body scrolls and may keep a foot, such as the field of a message, so it gets the height as it is.
        // What the conversation it covers asks stands over it.
        let asks = self.asks(cx);
        let panel = div()
            .flex()
            .flex_col()
            .h_full()
            .min_w_0()
            .child(bar)
            .children(asks.into_iter().map(|a| a.p(tokens::SPACE_8)))
            .child(div().flex().flex_col().flex_1().min_h_0().child(body));
        match wide {
            Some(w) => panel.flex_none().w(px(w)).border_l_1().border_color(c.border),
            None => panel.flex_1(),
        }
    }

    fn side_title(&self, n: u32) -> SharedString {
        let view = self.view.as_ref();
        let step = || view?.steps.iter().find(|s| s.n == n).map(|s| s.name.clone());
        let name = self.task_of(n).map(|t| plain_name(&t.text).to_owned()).or_else(step);
        name.unwrap_or_else(|| format!("Task {n}")).into()
    }

    // What the test bridge says of the build: what it does, and how far it is. A plan has none.
    pub(super) fn stand(&self) -> (&'static str, String) {
        match self.shown() {
            Some(Shown::Plan(_)) => ("Plan", String::new()),
            Some(Shown::Build(view)) => rules::stand(&view.sum, now_ms()),
            None => ("", String::new()),
        }
    }

    fn stop_dialog(cx: &Context<Self>) -> impl IntoElement + use<> {
        dialog::dialog(
            "build-page-stop",
            "Stop this build?",
            "Its agents stop now, and the tasks that are not done stay open. What is merged stays.",
            "Stop",
            cx.listener(|p, _, _, cx| {
                p.stops = false;
                p.tell(BuildAct::Stop, cx);
                cx.notify();
            }),
            cx.listener(|p, _, _, cx| {
                p.stops = false;
                cx.notify();
            }),
        )
        .deletes()
    }
}
