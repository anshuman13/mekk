// The parts ask the app for its colours while they are laid out and drawn, so the sketch sets its own for just that long.
use gpui_kit::*;
use tilework_gpui::{Mode, Theme};

pub struct Live {
    child: AnyElement,
    dark: bool,
}

// `draw` builds the screen while the sketch's own colours are set.
pub fn live<E: IntoElement>(dark: bool, cx: &mut App, draw: impl FnOnce(&App) -> E) -> Live {
    let child = within(dark, cx, |cx| draw(cx).into_any_element());
    Live { child, dark }
}

fn within<R>(dark: bool, cx: &mut App, act: impl FnOnce(&mut App) -> R) -> R {
    let mode = |dark| if dark { Mode::Dark } else { Mode::Light };
    let before = Theme::of(cx).dark;
    // With a mode the appearance of the system is not asked.
    Theme::follow(mode(dark), WindowAppearance::Light, cx);
    let got = act(cx);
    Theme::follow(mode(before), WindowAppearance::Light, cx);
    got
}

impl Element for Live {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (within(self.dark, cx, |cx| self.child.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        within(self.dark, cx, |cx| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        within(self.dark, cx, |cx| self.child.paint(window, cx));
    }
}
