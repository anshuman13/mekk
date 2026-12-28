// Mordin's face: a pebble that leans and looks aside, in the colour of the theme. The phone has the same in Pebble.kt.
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Colors;

pub const MORDIN: &str = "Mordin";
// Drawn this large, so it is sharp at every size it shows in.
const DRAWN: u32 = 256;
// The light comes from the upper left: how much lighter or darker than the theme's colour each part is.
const LIGHT: [(f32, f32); 4] = [(0., 0.26), (0.3, 0.13), (0.7, 0.), (1., -0.2)];

fn hex(color: Hsla) -> String {
    let c = color.to_rgb();
    let part = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", part(c.r), part(c.g), part(c.b))
}

fn drawing(skin: Hsla, ink: Hsla, shut: bool) -> String {
    let stops: String = LIGHT
        .iter()
        .map(|(at, by)| {
            let color = Hsla {
                l: (skin.l + by).clamp(0.04, 0.98),
                ..skin
            };
            format!(r#"<stop offset="{at}" stop-color="{}"/>"#, hex(color))
        })
        .collect();
    let ink = hex(ink);
    let eyes = if shut {
        [(32., 26.5, 6.5, 2.4, 8, 35), (44., 28., 6., 2.4, 8, 47)]
    } else {
        [(32., 21., 6.5, 13., 8, 35), (44., 23., 6., 12., 8, 47)]
    };
    let eyes: String = eyes
        .iter()
        .map(|(x, y, w, h, lean, mid)| {
            let round = f64::min(*w, *h) / 2.;
            format!(
                r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{round}" transform="rotate({lean} {mid} 28)" fill="{ink}"/>"#
            )
        })
        .collect();
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{DRAWN}" height="{DRAWN}" viewBox="4 4 56 56"><defs><radialGradient id="s" cx="0.34" cy="0.24" r="0.95">{stops}</radialGradient></defs><path d="M36 6c14 1 23 12 22 26-1 15-12 26-28 26C15 58 5 49 6 35 7 19 20 5 36 6Z" fill="url(#s)"/>{eyes}<path d="M35 41c3 2.5 7 2.8 10 .8" stroke="{ink}" stroke-width="2.6" fill="none" stroke-linecap="round"/></svg>"#
    )
}

thread_local! {
    static DRAWINGS: RefCell<HashMap<(String, bool), Arc<Image>>> = RefCell::default();
}

fn image(c: &Colors, shut: bool) -> Arc<Image> {
    let key = (hex(c.primary), shut);
    DRAWINGS.with_borrow_mut(|all| {
        let new = || {
            let svg = drawing(c.primary, c.on_primary, shut);
            Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
        };
        all.entry(key).or_insert_with(new).clone()
    })
}

pub fn pebble(size: Pixels, c: &Colors) -> Div {
    div().flex_none().size(size).child(img(image(c, false)).size_full())
}

// The same with its eyes shut for a moment. Both are there all the time, as the first draw of a picture takes a frame.
pub fn blinking(size: Pixels, shut: bool, c: &Colors) -> Div {
    let eyes = |of: bool| {
        img(image(c, of))
            .absolute()
            .inset_0()
            .size_full()
            .when(of != shut, |d| d.invisible())
    };
    div()
        .relative()
        .flex_none()
        .size(size)
        .child(eyes(false))
        .child(eyes(true))
}
