// Diffs: the shared diff rules, staging one block, and the inline and split views the editor, chat and Source Control use.
pub mod cards;
mod pick;
#[cfg(test)]
mod pick_tests;
mod rules;
mod sift;
mod stage;
#[cfg(test)]
mod tests;
mod view;

pub use cards::{CardItem, Cards, FileDiff, Gap, HEAD_H, Shape, card_head, code_text, counts, framed, gap_el};
pub use pick::{Picks, copy_selected};
pub use rules::*;
pub use sift::{Sift, Sifting, Sifts, hide_entry};
pub use stage::{index_block, stage_block, staged_block};
pub use view::{DiffMode, DiffPane, Patch, Snippet, diff_view, told_view};
