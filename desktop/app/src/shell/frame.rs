// The window's last frame, kept in `gpui-window.json`. Values are logical points in GPUI's display space, so a frame
// and a display compare directly.

use serde_json::{Value, json};

pub const FILE: &str = "gpui-window.json";
pub const DEFAULT: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 1440.0,
    h: 900.0,
};
pub const MIN_W: f64 = 800.0;
pub const MIN_H: f64 = 500.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    fn overlap(&self, o: &Rect) -> f64 {
        let w = (self.x + self.w).min(o.x + o.w) - self.x.max(o.x);
        let h = (self.y + self.h).min(o.y + o.h) - self.y.max(o.y);
        if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
    }

    fn finite(&self) -> bool {
        [self.x, self.y, self.w, self.h].iter().all(|v| v.is_finite())
    }
}

// The saved frame moved onto the display it overlaps most (or the primary, the first display), clamped to fit.
// Without a saved frame the default size is centred on the primary.
pub fn place(saved: Option<Rect>, displays: &[Rect]) -> Option<Rect> {
    let primary = *displays.first()?;
    let saved = saved.filter(Rect::finite);
    let best = saved.and_then(|f| {
        displays
            .iter()
            .map(|d| (f.overlap(d), *d))
            .filter(|(a, _)| *a > 0.0)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, d)| d)
    });
    let frame = saved.unwrap_or(DEFAULT);
    let display = best.unwrap_or(primary);
    let w = frame.w.max(MIN_W).min(display.w);
    let h = frame.h.max(MIN_H).min(display.h);
    let (x, y) = if best.is_none() {
        (display.x + (display.w - w) / 2.0, display.y + (display.h - h) / 2.0)
    } else {
        (
            frame.x.clamp(display.x, display.x + display.w - w),
            frame.y.clamp(display.y, display.y + display.h - h),
        )
    };
    Some(Rect { x, y, w, h })
}

pub fn parse(text: &str) -> Option<Rect> {
    let v = serde_json::from_str::<Value>(text).ok()?;
    let num = |k: &str| v.get(k).and_then(Value::as_f64);
    match (num("x"), num("y"), num("width"), num("height")) {
        (Some(x), Some(y), Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some(Rect { x, y, w, h }),
        _ => None,
    }
}

pub fn render(f: &Rect) -> String {
    json!({ "x": f.x, "y": f.y, "width": f.w, "height": f.h }).to_string()
}
