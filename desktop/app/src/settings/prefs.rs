// This Mac's window settings, kept in `gpui-settings.json`: the theme, the editor options and the Mac the window
// talks to. Read once at start into a global; the Settings page writes it back.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use gpui_kit::{App, Global, Pixels, px};
use serde::{Deserialize, Serialize};

use super::data::Mac;
use crate::net::local;
use crate::theme::{FIRST, themes};
use tilework_gpui::NamedTheme;

pub const FILE: &str = "gpui-settings.json";
pub const CODE_FONT_SIZES: [u32; 6] = [11, 12, 13, 14, 15, 16];
pub const TAB_SIZES: [usize; 3] = [2, 4, 8];
pub const THEMES: [(&str, &str); 3] = [("system", "System"), ("light", "Light"), ("dark", "Dark")];

// A Mac this one has listed before, as `KnownMac` on the phone. `seen` is when it last answered and `used` when it was
// last in use, 0 when that is not known.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KnownMac {
    pub name: String,
    pub url: String,
    pub seen: i64,
    pub used: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub theme: String,
    // The id of one of `themes::ALL`.
    pub look: String,
    pub code_font_size: u32,
    pub tab_size: usize,
    pub insert_spaces: bool,
    pub word_wrap: bool,
    // The server's address; empty is this Mac.
    pub mac: String,
    // Every Mac this one has used or found.
    pub macs: Vec<KnownMac>,
    // The sections of the sidebar.
    pub mordin_folded: bool,
    pub sessions_folded: bool,
    // How wide the sidebar is, as far as the window has room for it.
    pub sidebar_width: f32,
    // The cards at the right of a session.
    pub rail_hidden: bool,
    // The projects in Sessions you folded or opened, by folder.
    pub folds: BTreeMap<String, bool>,
    // What the Explorer shows of a project, by folder, when it is not every file.
    pub files_shown: BTreeMap<String, String>,
    // The file list is hidden, and how wide it is while it shows.
    pub files_hidden: bool,
    pub files_width: f32,
    // The Outline and the commits show beside an open file.
    pub files_side: bool,
    // How wide the files and the session are in the review.
    pub review_list: f32,
    pub review_chat: f32,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            look: FIRST.id().into(),
            code_font_size: 13,
            tab_size: 2,
            insert_spaces: true,
            word_wrap: true,
            mac: String::new(),
            macs: Vec::new(),
            mordin_folded: false,
            sessions_folded: false,
            sidebar_width: 244.,
            rail_hidden: false,
            folds: BTreeMap::new(),
            files_shown: BTreeMap::new(),
            files_hidden: false,
            files_width: 300.,
            files_side: false,
            review_list: 236.,
            review_chat: 410.,
        }
    }
}

impl Global for Prefs {}

impl Prefs {
    // A file that is missing or broken gives the defaults; a value out of range gives that one's default.
    pub fn parse(text: &str) -> Self {
        let mut p: Prefs = serde_json::from_str(text).unwrap_or_default();
        let d = Prefs::default();
        if !THEMES.iter().any(|(id, _)| *id == p.theme) {
            p.theme = d.theme;
        }
        // A theme that took the place of an older one is found by the old id too.
        p.look = themes::by_id(&p.look).map_or(d.look, |t| t.id().to_owned());
        if !CODE_FONT_SIZES.contains(&p.code_font_size) {
            p.code_font_size = d.code_font_size;
        }
        if !TAB_SIZES.contains(&p.tab_size) {
            p.tab_size = d.tab_size;
        }
        if !p.mac.starts_with("http://") && !p.mac.starts_with("https://") {
            p.mac.clear();
        }
        p
    }

    pub fn known(&self, url: &str) -> Option<&KnownMac> {
        self.macs.iter().find(|m| m.url == url)
    }

    // When the Mac at this address last answered.
    pub fn seen(&self, url: &str) -> Option<i64> {
        self.known(url).map(|m| m.seen).filter(|at| *at > 0)
    }

    pub fn saw(&mut self, url: &str, name: &str, at: i64) {
        if let Some(mac) = self.macs.iter_mut().find(|m| m.url == url) {
            name.clone_into(&mut mac.name);
            mac.seen = mac.seen.max(at);
        } else {
            self.macs.push(KnownMac {
                name: name.to_owned(),
                url: url.to_owned(),
                seen: at,
                used: 0,
            });
        }
    }

    // The Macs another one lists as answering. Each keeps its place, also with a new name or address.
    pub fn found(&mut self, macs: &[Mac], at: i64) {
        for m in macs {
            // Its server lists this computer by an address that it can't reach itself.
            let url = if m.here { local() } else { m.url.as_str() };
            let moved = |k: &KnownMac| k.name == m.name && !macs.iter().any(|o| o.url == k.url);
            let place = self.macs.iter().position(|k| k.url == url);
            let place = place.or_else(|| {
                self.macs
                    .iter()
                    .position(|k| url != local() && k.url != local() && moved(k))
            });
            if let Some(i) = place {
                url.clone_into(&mut self.macs[i].url);
            }
            self.saw(url, &m.name, at);
        }
    }

    pub fn theme(&self) -> NamedTheme {
        themes::by_id(&self.look).unwrap_or(FIRST)
    }

    pub fn load(dir: &Path) -> Self {
        Self::parse(&std::fs::read_to_string(path(dir)).unwrap_or_default())
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path(dir), t);
        }
    }

    pub fn of(cx: &App) -> &Prefs {
        cx.global::<Prefs>()
    }

    // The theme's darkness, None to follow macOS.
    pub fn dark(&self) -> Option<bool> {
        match self.theme.as_str() {
            "dark" => Some(true),
            "light" => Some(false),
            _ => None,
        }
    }
}

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

static CODE_SIZE: AtomicU32 = AtomicU32::new(13);

// The size of code in the editor and diffs, kept outside the global so row builders without `cx` read it.
pub fn code_size() -> Pixels {
    px(CODE_SIZE.load(Ordering::Relaxed) as f32)
}

// Makes `p` the settings in use.
pub fn apply(p: Prefs, cx: &mut App) {
    CODE_SIZE.store(p.code_font_size, Ordering::Relaxed);
    cx.set_global(p);
}
