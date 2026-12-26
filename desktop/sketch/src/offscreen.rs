// A window that is never shown and takes no focus, drawn to a picture.
use std::sync::Arc;
use std::task::{Poll, Waker};
use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::*;
use image::RgbaImage;
use tilework_gpui::{Assets, Mode, Theme, themes};

pub fn picture<V: Render>(
    size: Size<Pixels>,
    mode: Mode,
    view: impl FnOnce() -> V + 'static,
) -> Result<RgbaImage, String> {
    let text = platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(Assets), platform::current_headless_renderer);
    let mut opening = std::pin::pin!(cx.update(|cx| {
        gpui_kit::init(cx);
        tilework_gpui::init(cx);
        themes::INK.apply(cx);
        // What fades in would be caught half way.
        cx.set_reduce_motion(true);
        Theme::follow(mode, WindowAppearance::Light, cx);
        let bounds = Bounds {
            origin: Point::default(),
            size,
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            focus: false,
            show: false,
            ..Default::default()
        };
        open_window(options, cx, move |window, cx| {
            Theme::sync_components(window, cx);
            cx.new(|_| view())
        })
    }));
    cx.run_until_parked();
    let Poll::Ready(Ok((window, _))) = opening
        .as_mut()
        .poll(&mut std::task::Context::from_waker(Waker::noop()))
    else {
        return Err("the window did not open".into());
    };
    // The second frame has the sizes measured in the first.
    for _ in 0..3 {
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .map_err(|e| e.to_string())?;
        cx.advance_clock(Duration::from_millis(700));
        cx.run_until_parked();
    }
    cx.capture_screenshot(window).map_err(|e| e.to_string())
}
