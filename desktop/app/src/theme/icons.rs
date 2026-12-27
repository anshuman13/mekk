// The icons of the app: Tilework's, and the marks that it does not have.
use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};
use tilework_gpui::Assets;

// A cancelled task: a filled circle with an x.
pub const CANCELED_MARK: &str = "mark-canceled";
const CANCELED: &str = r##"<svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" fill="currentColor"><path fill-rule="evenodd" clip-rule="evenodd" d="M8 15A7 7 0 1 0 8 1a7 7 0 0 0 0 14zM8 7.2l2.1-2.1.8.8L8.8 8l2.1 2.1-.8.8L8 8.8l-2.1 2.1-.8-.8L7.2 8 5.1 5.9l.8-.8z"/></svg>"##;

// The unchanged lines above and below: an arrow over a line.
const FOLD_UP: &str = r##"<svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M3 13.5h10M8 10.5v-8M4.8 5.7L8 2.5l3.2 3.2"/></svg>"##;
const FOLD_DOWN: &str = r##"<svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M3 13.5h10M8 2.5v8M4.8 7.3L8 10.5l3.2-3.2"/></svg>"##;
// A pull request, one that is merged, and a link.
const PULL: &str = r##"<svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><circle cx="3.8" cy="3.5" r="1.8"/><circle cx="3.8" cy="12.5" r="1.8"/><circle cx="12.2" cy="12.5" r="1.8"/><path d="M3.8 5.3v5.4M12.2 10.7V6.5a2 2 0 0 0-2-2H7.6M9.4 2.6L7.5 4.5l1.9 1.9"/></svg>"##;
const MERGED: &str = r##"<svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><circle cx="4" cy="3.5" r="1.8" fill="currentColor"/><circle cx="4" cy="12.5" r="1.8" fill="currentColor"/><circle cx="12" cy="9" r="1.8" fill="currentColor"/><path d="M4 5.3v5.4M4.2 5.3c.6 2.4 2.7 3.7 6 3.7"/></svg>"##;
const LINK: &str = r##"<svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M6.8 9.2a2.6 2.6 0 0 0 3.7 0l2.2-2.2A2.6 2.6 0 0 0 9 3.3L8.2 4.1M9.2 6.8a2.6 2.6 0 0 0-3.7 0L3.3 9A2.6 2.6 0 0 0 7 12.7l.8-.8"/></svg>"##;
const OWN: [(&str, &str); 6] = [
    ("codicons/pull-request.svg", PULL),
    ("codicons/pull-merged.svg", MERGED),
    ("codicons/link.svg", LINK),
    ("codicons/mark-canceled.svg", CANCELED),
    ("codicons/fold-up.svg", FOLD_UP),
    ("codicons/fold-down.svg", FOLD_DOWN),
];

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match OWN.iter().find(|(name, _)| *name == path) {
            Some((_, svg)) => Ok(Some(Cow::Borrowed(svg.as_bytes()))),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Assets.list(path)
    }
}
