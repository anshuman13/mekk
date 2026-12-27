// The design system as Mekk uses it: every colour, size, icon and part is Tilework's. Here is only which theme the settings
// ask for, and what Mekk answers for Tilework. Views read `Theme::of(cx)`.
mod failed;
pub mod icons;
pub mod press;
mod reason;
mod sheets;

pub use failed::{again, failed, reason};
use gpui_kit::{AnyElement, App, Global, Hsla, IntoElement, Rgba, SharedString, Window, WindowAppearance};
pub use sheets::{group_line, nothing};
pub use tilework_gpui::{Colors, Rest, chart, dialog, file_icon, in_view, keys, kit, menu, table, themes, tokens};
use tilework_gpui::{Hooks, Mode, NamedTheme, Strings};

use crate::settings::prefs::Prefs;
use crate::shell::{system, words};

// The theme of a Mac where none was chosen.
pub const FIRST: NamedTheme = themes::INK;

pub struct Theme {
    pub dark: bool,
    named: NamedTheme,
    pub c: Colors,
}

impl Global for Theme {}

impl Theme {
    pub fn of(cx: &App) -> &Theme {
        cx.global::<Theme>()
    }

    // Sets the theme for `appearance`, or the saved choice when there is one; true when it changed.
    pub fn follow(appearance: WindowAppearance, cx: &mut App) -> bool {
        start(cx);
        let prefs = cx.try_global::<Prefs>();
        let mode = match prefs.and_then(Prefs::dark) {
            Some(true) => Mode::Dark,
            Some(false) => Mode::Light,
            None => Mode::System,
        };
        let named = prefs.map_or(FIRST, Prefs::theme);
        let turned = tilework_gpui::Theme::follow(mode, appearance, cx);
        let same = cx.try_global::<Theme>().is_some_and(|t| t.named == named);
        if same && !turned {
            return false;
        }
        if !same {
            named.apply(cx);
        }
        let now = tilework_gpui::Theme::of(cx);
        let (dark, c) = (now.dark, now.c);
        cx.set_global(Theme { dark, named, c });
        true
    }

    // The components' theme in step with ours: its light or dark set with our colours over it.
    pub fn sync_components(window: &mut Window, cx: &mut App) {
        tilework_gpui::Theme::sync_components(window, cx);
    }

    pub fn sync_menus(window: &Window, cx: &mut App) {
        tilework_gpui::Theme::sync_menus(window, cx);
    }
}

// Tilework with what Mekk answers itself. Once, and before the first colour.
fn start(cx: &mut App) {
    if cx.has_global::<tilework_gpui::Theme>() {
        return;
    }
    let hooks = Hooks {
        highlight_theme: crate::workspace::editor::highlight_theme,
        tooltip_mark: |text: &SharedString| -> Option<AnyElement> {
            system::desk().map(|_| words::note(text.clone()).into_any_element())
        },
        failure: reason::plain,
        day_text: |day, now| crate::time::day_text(day, now),
        now_ms: crate::time::now_ms,
        strings: Strings {
            picked: |n| format!("{n} selected"),
            ..Strings::default()
        },
        ..Hooks::default()
    };
    tilework_gpui::init_with(hooks, cx);
}

// "#rrggbb", with the alpha byte when not opaque.
pub fn hex(h: Hsla) -> String {
    let c = Rgba::from(h);
    let b = |v: f32| (v * 255.).round().clamp(0., 255.) as u8;
    let rgb = format!("#{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b));
    if b(c.a) == 255 {
        rgb
    } else {
        format!("{rgb}{:02x}", b(c.a))
    }
}
