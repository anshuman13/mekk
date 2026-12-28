// Send back on the page of a finished task: what is wrong with its built screen, and with which one when it has
// several.
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::BuildPage;
use super::At;
use super::review_rules::returnable;
use crate::protocol::{BuildAct, BuildScreen, BuildView, FeatureState};
use crate::theme::{Colors, kit, tokens};
use tilework_gpui::{Button, Modal};

const BACK_W: Pixels = px(480.);

fn returnable_at<'a>(view: &'a BuildView, at: &At) -> Vec<&'a BuildScreen> {
    match at {
        At::Task(n) => returnable(view, *n),
        At::Feature(id) => {
            let part = view.parts.iter().find(|p| p.id == *id);
            let tasks = part.into_iter().flat_map(|p| &p.tasks);
            tasks.flat_map(|n| returnable(view, *n)).collect()
        }
        At::Build => Vec::new(),
    }
}

pub struct State {
    // The build and the task or feature it is written for, while you write.
    on: Option<(String, At)>,
    // The one whose text the field has. Closing the window keeps it.
    last: Option<(String, At)>,
    // The id of the screen you picked.
    screen: Option<String>,
    field: Entity<TextareaState>,
    _sub: Subscription,
}

impl State {
    pub fn new(window: &mut Window, cx: &mut Context<BuildPage>) -> Self {
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .submit_on_enter(true)
                .auto_grow(3, 10)
                .placeholder("Say what to change")
        });
        let sub = cx.subscribe(&field, |p: &mut BuildPage, _, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { shift: false, .. } => p.send_screen_back(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        Self {
            on: None,
            last: None,
            screen: None,
            field,
            _sub: sub,
        }
    }

    // For another chat, or it was sent.
    pub fn clear(&mut self) {
        (self.on, self.last, self.screen) = (None, None, None);
    }

    fn text(&self, cx: &App) -> String {
        self.field.read(cx).value().trim().to_owned()
    }
}

impl BuildPage {
    // On a finished feature or a task of it.
    pub(in super::super) fn back_button(&self, view: &BuildView, cx: &Context<Self>) -> Option<AnyElement> {
        let at = self.back_at(view)?;
        if returnable_at(view, &at).is_empty() {
            return None;
        }
        let on = (view.sum.id.clone(), at);
        let id = "build-page-back-send";
        Some(Self::button(id, "Send back", false, cx, move |p, window, cx| {
            p.write_back(on.clone(), window, cx)
        }))
    }

    fn back_at(&self, view: &BuildView) -> Option<At> {
        if let Some(n) = self.task_on() {
            return Some(At::Task(n));
        }
        let part = self.feature_on(view).filter(|p| p.state == FeatureState::Done)?;
        Some(At::Feature(part.id.clone()))
    }

    // What you typed for it before is still there.
    fn write_back(&mut self, on: (String, At), window: &mut Window, cx: &mut Context<Self>) {
        let other = self.back_state.last.as_ref() != Some(&on);
        self.back_state.last = Some(on.clone());
        self.back_state.on = Some(on);
        self.back_state.field.update(cx, |f, cx| {
            if other {
                f.set_value("", window, cx);
            }
            f.focus(window, cx);
        });
        cx.notify();
    }

    pub(in super::super) fn back_window(&self, view: &BuildView, c: &Colors, cx: &Context<Self>) -> Option<Modal> {
        let (run, at) = self.back_state.on.as_ref()?;
        let screens = returnable_at(view, at);
        if *run != view.sum.id || screens.is_empty() {
            return None;
        }
        let picked = self.picked_back(&screens);
        let chips = (screens.len() > 1).then(|| {
            let chips = screens.iter().enumerate().map(|(i, s)| {
                let id = s.id.clone();
                kit::chip(
                    ("build-back-screen", i),
                    s.name.clone(),
                    picked.as_ref() == Some(&s.id),
                    c,
                )
                .debug_selector(move || format!("build-back-screen-{i}"))
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.back_state.screen = Some(id.clone());
                    cx.notify();
                }))
            });
            div().flex().flex_wrap().gap(tokens::SPACE_8).children(chips)
        });
        let close = cx.listener(|p, _: &ClickEvent, _, cx| {
            p.back_state.on = None;
            cx.notify();
        });
        let send = Button::new("build-back-send", "Send back")
            .primary()
            .round()
            .disabled(self.busy || self.back_state.text(cx).is_empty())
            .on_click(cx.listener(|p, _, _, cx| p.send_screen_back(cx)));
        let field = div()
            .debug_selector(|| "build-back-field".into())
            .child(Textarea::new(&self.back_state.field));
        let refused = self.refused.clone().map(|why| kit::error_line(why, c).px_0());
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .children(chips)
            .child(field)
            .children(refused);
        Some(
            Modal::new("build-back", "What is wrong?", close)
                .width(BACK_W)
                .focus(&self.back_state.field.focus_handle(cx))
                .child(body)
                .button(send),
        )
    }

    // The id of the screen that goes back: the one you picked, else the first.
    fn picked_back(&self, screens: &[&BuildScreen]) -> Option<String> {
        let picked = screens.iter().find(|s| Some(&s.id) == self.back_state.screen.as_ref());
        picked.or(screens.first()).map(|s| s.id.clone())
    }

    // What you typed stays until the server has it.
    fn send_screen_back(&mut self, cx: &mut Context<Self>) {
        let text = self.back_state.text(cx);
        let on = self.back_state.on.clone().filter(|_| !self.busy && !text.is_empty());
        let screen = on.as_ref().and_then(|(run, at)| {
            let view = self.view.as_ref().filter(|v| v.sum.id == *run)?;
            self.picked_back(&returnable_at(view, at))
        });
        let Some(screen) = screen else { return };
        self.act(BuildAct::SendBack { screen, text }, cx, move |p, ok, _| {
            if ok && p.back_state.on == on {
                p.back_state.clear();
            }
        });
    }
}
