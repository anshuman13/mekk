// What Changes, Commits, one commit and Kept copies have in common: the head that says where you are, and the tabs.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Breadcrumbs, Choices};

use super::Leads;
use crate::hub::board::bar::{bar_row, page_head};
use crate::theme::press::on;
use crate::theme::{Colors, kit, tokens};

// The path from the folder, whose name leads to its files.
pub(super) fn path<T: EventEmitter<Leads>>(folder: &str, cx: &Context<T>) -> Breadcrumbs {
    let folder = if folder.is_empty() { "Files" } else { folder };
    Breadcrumbs::new("changes-path").step(folder.to_owned(), on(cx, |_, _, cx| cx.emit(Leads::Files)))
}

pub(super) fn head(path: Breadcrumbs, c: &Colors) -> Div {
    page_head(c)
        .child(kit::icon("folder", tokens::ICON, c.fg_muted).flex_none())
        .child(div().min_w_0().child(path))
}

// Changes and Commits. `pick` hears a press on the other one.
pub(super) fn tabs<T: 'static>(at: usize, pick: fn(&mut T, &mut Window, &mut Context<T>), cx: &Context<T>) -> Div {
    let me = cx.weak_entity();
    let tabs = Choices::pills("changes-tabs", "Parts", ["Changes", "Commits"], at).on_pick(move |i, window, cx| {
        if *i != at {
            let _ = me.update(cx, |t, cx| pick(t, window, cx));
        }
    });
    bar_row().pl(tokens::SPACE_16).child(tabs)
}
