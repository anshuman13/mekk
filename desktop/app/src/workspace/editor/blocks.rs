// The diff's block actions: put the change block F7 last moved to (the first one before that) in the commit, leave it out,
// or revert it. The first two write the file's index text through the server; revert puts the block back as at HEAD in
// the editor text as one undoable edit, to save like any other edit.
use gpui_kit::component::input::RopeExt;
use gpui_kit::*;

use super::{Editor, changed_span};
use crate::diff::{DiffMode, acting_block, index_block, revert_block, stage_block, staged_block};
use crate::workspace::changes::Tick;

// The index changed, so Source Control reads the status again. With the file of which a change was put in or left out.
pub struct GitChanged(pub Option<String>);

impl EventEmitter<GitChanged> for Editor {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BlockAction {
    PutIn,
    LeaveOut,
    Revert,
}

// The staged text after the k-th change against HEAD is put in or left out. Only of a half tick, or of a file Source
// control does not list, does git's staging say what goes in now: else that is all of the file, or nothing.
fn staged_text(
    head: &str,
    index: &str,
    work: &str,
    k: usize,
    puts: bool,
    tick: Option<Tick>,
) -> Result<String, String> {
    let index = match tick {
        Some(Tick::On) => work,
        Some(Tick::Off) => head,
        Some(Tick::Half) | None => index,
    };
    if puts {
        let kk = index_block(head, index, work, k).ok_or("This change goes in already")?;
        Ok(stage_block(index, work, kk))
    } else {
        let kk = staged_block(head, index, work, k).ok_or("This change is left out already")?;
        Ok(revert_block(head, index, kk))
    }
}

impl Editor {
    // Shows the file in the focused group as an inline diff against HEAD, which takes the keys with `keys`.
    pub fn open_diff(&mut self, path: &str, keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open(path, None, window, cx);
        let g = self.focused;
        self.groups[g].diff = Some(DiffMode::Inline);
        self.diff_at[g] = None;
        self.take_focus = keys;
        if keys {
            window.focus(&self.focus, cx);
        }
    }

    fn block_index(&self, cx: &App) -> usize {
        acting_block(&self.diff_blocks(cx), self.diff_at[self.focused])
    }

    pub(super) fn block_action(&mut self, action: BlockAction, window: &mut Window, cx: &mut Context<Self>) {
        self.act_on_block(self.block_index(cx), action, window, cx);
    }

    // Puts in, leaves out or reverts the shown file's k-th change against HEAD.
    pub(super) fn act_on_block(&mut self, k: usize, action: BlockAction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.shown().map(str::to_owned) else {
            return;
        };
        let Some(doc) = self.docs.get_mut(&path) else {
            return;
        };
        let (head, work) = (doc.head.clone(), doc.text(cx));
        if action == BlockAction::Revert {
            let reverted = revert_block(&head, &work, k);
            doc.reverted |= reverted != work;
            if reverted != work {
                self.keep_undone(&path, work.clone(), reverted.clone());
            }
            if let Some(view) = self.focused_view()
                && reverted != work
            {
                let (range, new) = changed_span(&work, &reverted);
                view.update(cx, |s, cx| {
                    let at = |n| s.text().offset_to_offset_utf16(n);
                    let range = at(range.start)..at(range.end);
                    EntityInputHandler::replace_text_in_range(s, Some(range), new, window, cx);
                });
            }
            return;
        }
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let puts = action == BlockAction::PutIn;
        let tick = (self.tick_of)(&path, cx);
        let name = path.clone();
        let task = cx.background_spawn(async move {
            let index = api.rev_file(&chat, "INDEX", &path).map_err(|e| e.to_string())?;
            if !index.exists || index.binary {
                return Err("A new file goes in whole or not at all".to_owned());
            }
            let content = staged_text(&head, &index.content, &work, k, puts, tick)?;
            api.stage_hunk(&chat, &path, &content, puts)
                .map_err(|e| e.to_string())?;
            Ok(if puts {
                "This change goes in"
            } else {
                "This change is left out"
            })
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |e, cx| {
                cx.emit(GitChanged(r.is_ok().then_some(name)));
                e.git_note = Some(r.map_or_else(|err| err, str::to_owned));
                e.read_goes(cx);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{Tick, staged_text};

    // The first and the last line are changed.
    #[test]
    fn a_change_is_left_out_of_what_the_tick_says_goes_in() {
        let (head, work) = ("a\nb\nc\nd", "A\nb\nc\nD");
        let text = |index, k, puts, tick| staged_text(head, index, work, k, puts, tick).ok();
        // Ticked whole while nothing is staged yet, or an older part.
        for index in [head, "A\nb\nc\nd", work] {
            assert_eq!(text(index, 0, false, Some(Tick::On)).as_deref(), Some("a\nb\nc\nD"));
            assert_eq!(text(index, 0, true, Some(Tick::On)), None);
            assert_eq!(text(index, 1, true, Some(Tick::Off)).as_deref(), Some("a\nb\nc\nD"));
        }
        let half = "A\nb\nc\nd";
        assert_eq!(text(half, 1, true, Some(Tick::Half)).as_deref(), Some(work));
        assert_eq!(text(half, 0, false, Some(Tick::Half)).as_deref(), Some(head));
        assert_eq!(text(half, 1, false, Some(Tick::Half)), None);
    }
}
