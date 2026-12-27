// A picture in the editor. It opens fitted to the pane; a pinch, ⌘ with the wheel, or plus and minus zoom it, and a drag
// or the wheel moves it.
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::kit::Tip as _;
use crate::theme::{Theme, kit, tokens};

// How much a click on plus zooms, and the points of the wheel that zoom as much as one doubling.
const STEP: f32 = 1.25;
const WHEEL: f32 = 200.;
const MOST: f32 = 16.;

pub struct Picture {
    image: Arc<Image>,
    // Points per pixel of the picture and its top left in the pane; None while it is fitted.
    zoomed: Option<(f32, Point<Pixels>)>,
    // Where the pane was drawn, and the size of the picture once it is decoded.
    pane: Rc<Cell<Bounds<Pixels>>>,
    size: Size<Pixels>,
    held: Option<Point<Pixels>>,
}

impl Picture {
    pub fn new(image: Arc<Image>) -> Self {
        Self {
            image,
            zoomed: None,
            pane: Rc::default(),
            size: Size::default(),
            held: None,
        }
    }

    // The scale at which all of it shows, never larger than it is.
    fn fit(&self) -> f32 {
        let room = self.pane.get().size;
        let pad = tokens::SPACE_16 * 2.;
        let across = (room.width - pad) / self.size.width;
        across.min((room.height - pad) / self.size.height).min(1.)
    }

    // Zooms around a point of the window, which stays where it is.
    fn zoom(&mut self, by: f32, around: Point<Pixels>, cx: &mut Context<Self>) {
        let fit = self.fit();
        if self.size.width <= px(0.) || !fit.is_finite() || fit <= 0. {
            return;
        }
        let (scale, at) = self.zoomed.unwrap_or_else(|| (fit, self.inside(fit, Point::default())));
        let next = (scale * by).clamp(fit, MOST);
        let spot = around - self.pane.get().origin;
        let moved = point(
            spot.x - (spot.x - at.x) * (next / scale),
            spot.y - (spot.y - at.y) * (next / scale),
        );
        self.zoomed = (next > fit).then(|| (next, self.inside(next, moved)));
        cx.notify();
    }

    fn step(&mut self, by: f32, cx: &mut Context<Self>) {
        self.zoom(by, self.pane.get().center(), cx);
    }

    fn shift(&mut self, by: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some((scale, at)) = self.zoomed {
            self.zoomed = Some((scale, self.inside(scale, at + by)));
            cx.notify();
        }
    }

    // Centred where it is smaller than the pane, else without a gap at its edges.
    fn inside(&self, scale: f32, at: Point<Pixels>) -> Point<Pixels> {
        let room = self.pane.get().size;
        let along = |at: Pixels, room: Pixels, size: Pixels| {
            let spare = room - size;
            if spare > px(0.) {
                spare / 2.
            } else {
                at.clamp(spare, px(0.))
            }
        };
        point(
            along(at.x, room.width, self.size.width * scale),
            along(at.y, room.height, self.size.height * scale),
        )
    }
}

impl Render for Picture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        if let Some(drawn) = self.image.clone().use_render_image(window, cx) {
            self.size = drawn.size(0).map(|v| px(v.0 as f32));
        }
        let picture = img(self.image.clone());
        let shown = match self.zoomed {
            Some((scale, at)) => {
                let at = self.inside(scale, at);
                div().size_full().child(
                    picture
                        .absolute()
                        .left(at.x)
                        .top(at.y)
                        .w(self.size.width * scale)
                        .h(self.size.height * scale)
                        .object_fit(ObjectFit::Fill),
                )
            }
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(tokens::SPACE_16)
                .child(picture.max_w_full().max_h_full().object_fit(ObjectFit::ScaleDown)),
        };
        let pane = self.pane.clone();
        let buttons = div()
            .absolute()
            .top(tokens::SPACE_8)
            .right(tokens::SPACE_8)
            .flex()
            .rounded(tokens::R_CONTROL)
            .bg(c.surf_bg)
            // A press on them does not take hold of the picture.
            .occlude()
            .child(
                kit::icon_button("picture-out", "Zoom out", "remove", &c)
                    .tip("Zoom out")
                    .on_click(cx.listener(|p, _, _, cx| p.step(1. / STEP, cx))),
            )
            .child(
                kit::icon_button("picture-in", "Zoom in", "add", &c)
                    .tip("Zoom in")
                    .on_click(cx.listener(|p, _, _, cx| p.step(STEP, cx))),
            );
        div()
            .id("picture")
            .relative()
            .size_full()
            .overflow_hidden()
            .when(self.zoomed.is_some(), |d| d.cursor(CursorStyle::OpenHand))
            .on_pinch(cx.listener(|p, e: &PinchEvent, _, cx| p.zoom(1. + e.delta, e.position, cx)))
            .on_scroll(cx.listener(|p, e: &ScrollEvent, window, cx| {
                let by = e.delta.pixel_delta(window.line_height());
                if e.modifiers.platform {
                    p.zoom((f32::from(by.y) / WHEEL).exp2(), e.position, cx);
                } else {
                    p.shift(by, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|p, e: &MouseDownEvent, _, _| p.held = Some(e.position)),
            )
            .on_mouse_move(cx.listener(|p, e: &MouseMoveEvent, _, cx| {
                let from = p.held.filter(|_| e.dragging());
                p.held = from.map(|_| e.position);
                if let Some(from) = from {
                    p.shift(e.position - from, cx);
                }
            }))
            .child(
                canvas(move |bounds, _, _| pane.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(shown)
            .child(buttons)
    }
}
