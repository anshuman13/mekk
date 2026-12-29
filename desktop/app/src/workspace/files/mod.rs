// The page Files (`page.rs`): the explorer tree and what stands beside it, the ⌘P switcher and search across files with replace.
mod explorer;
pub mod outline;
mod page;
mod past;
pub mod review;
mod rules;
pub mod search;
mod side;
mod switcher;
#[cfg(test)]
mod tests;
pub mod told;

pub use explorer::{Act, Explorer, Moved, ShowCommit, ShowFiles};
pub use past::OpenPast;
pub use rules::*;
pub use search::Search;
pub use side::Side;
pub use switcher::{Switcher, char_ranges};

use gpui_kit::*;

const TREE: &str = "Explorer";
const HITS: &str = "FileSearch";

// The two panes stand in the sidebar, whose own arrows and Enter pick a chat: here the panes hear these keys.
pub fn init(cx: &mut App) {
    let off = |key, context| KeyBinding::new(key, NoAction {}, Some(context));
    cx.bind_keys([
        off("up", TREE),
        off("down", TREE),
        off("enter", TREE),
        off("enter", HITS),
    ]);
}

// Shows a file, at a 1-based line when given, until the next one is opened in its place.
pub struct PreviewFile {
    pub path: String,
    pub line: Option<usize>,
}

// Asks to show a file and to keep it open.
pub struct OpenFile {
    pub path: String,
    pub line: Option<usize>,
}

// Runs blocking `work` off the foreground thread, then `done` on the entity if it still exists.
pub fn fetch<T: 'static, R: Send + 'static>(
    cx: &mut Context<T>,
    work: impl FnOnce() -> R + Send + 'static,
    done: impl FnOnce(&mut T, R, &mut Context<T>) + 'static,
) {
    let task = cx.background_spawn(async move { work() });
    cx.spawn(async move |this, cx| {
        let r = task.await;
        let _ = this.update(cx, |t, cx| done(t, r, cx));
    })
    .detach();
}
