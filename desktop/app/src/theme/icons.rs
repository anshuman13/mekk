// The icons of the app: Tilework's, and the marks that it does not have.
use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};
use tilework_gpui::Assets;

// A cancelled task: a filled circle with an x.
pub const CANCELED_MARK: &str = "mark-canceled";
const CANCELED: &str = r##"<svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" fill="currentColor"><path fill-rule="evenodd" clip-rule="evenodd" d="M8 15A7 7 0 1 0 8 1a7 7 0 0 0 0 14zM8 7.2l2.1-2.1.8.8L8.8 8l2.1 2.1-.8.8L8 8.8l-2.1 2.1-.8-.8L7.2 8 5.1 5.9l.8-.8z"/></svg>"##;

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "codicons/mark-canceled.svg" {
            return Ok(Some(Cow::Borrowed(CANCELED.as_bytes())));
        }
        Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Assets.list(path)
    }
}
