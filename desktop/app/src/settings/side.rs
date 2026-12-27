// The window's own list while Settings is open: Back to app, the search over the settings' names, and the groups or what
// the search found.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{CONTEXT, Leave, Settings, rules};
use crate::hub::home::Go;
use crate::sidebar::{Page, parts};
use crate::theme::{Colors, Theme, kit, tokens};

type Group = (&'static str, &'static str);
const TOP: [Group; 2] = [("General", "settings-gear"), ("Notifications", "bell")];
const AGENTS: [Group; 4] = [
    ("Accounts", "account"),
    ("Models", "sparkle"),
    ("MCP servers", "plug"),
    ("Usage", "graph"),
];
const MACS: [Group; 1] = [("Macs", "vm")];

fn all() -> impl Iterator<Item = &'static str> {
    TOP.iter().chain(&AGENTS).chain(&MACS).map(|(name, _)| *name)
}

impl Settings {
    // The group that `page` shows.
    pub fn shown(&self, page: Page) -> &'static str {
        match page {
            Page::Mcp => "MCP servers",
            Page::Usage => "Usage",
            _ => self.group,
        }
    }

    // Shows a group, also from another page.
    pub fn go(&mut self, group: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let page = match group {
            "MCP servers" => Page::Mcp,
            "Usage" => Page::Usage,
            _ => {
                self.open(group, window, cx);
                Page::Settings
            }
        };
        cx.emit(Go(page));
    }

    pub(super) fn show_found(
        &mut self,
        found: (&'static str, &'static str),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picked = Some(found);
        self.go(found.0, window, cx);
    }

    // The arrow keys in the list open the group beside the one that shows.
    pub fn step(&mut self, page: Page, by: i32, window: &mut Window, cx: &mut Context<Self>) {
        let groups: Vec<_> = all().collect();
        let shown = self.shown(page);
        let at = groups.iter().position(|g| *g == shown).unwrap_or(0) as i32;
        if let Some(group) = usize::try_from(at + by).ok().and_then(|i| groups.get(i)) {
            self.go(group, window, cx);
        }
    }

    pub fn side(&self, page: Page, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let query = self.query(cx);
        let back = parts::place_row("settings-back", Some("chevron-left"), "Back to app", false, &c)
            .font_weight(FontWeight::NORMAL)
            .debug_selector(|| "settings-back".into())
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave)));
        let clear = (!query.is_empty()).then(|| {
            kit::icon_button("settings-find-clear", "Clear", "close", &c)
                .on_click(cx.listener(|s, _, window, cx| s.clear_find(window, cx)))
        });
        let find = parts::search(&self.find, &c).rounded_full().children(clear);
        let list = if query.is_empty() {
            self.groups_el(self.shown(page), &c, cx)
        } else {
            self.found_el(&query, &c, cx)
        };
        div()
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::back))
            .flex()
            .flex_col()
            .size_full()
            .pt(tokens::SPACE_8)
            .child(back)
            .child(find.mt(tokens::SPACE_12).mb(tokens::SPACE_24))
            .child(list)
            .into_any_element()
    }

    fn groups_el(&self, shown: &'static str, c: &Colors, cx: &mut Context<Self>) -> Div {
        let row = |&(group, icon): &Group| {
            parts::place_row(format!("st-group-{group}"), Some(icon), group, group == shown, c)
                .debug_selector(move || format!("st-group-{group}"))
                .on_click(cx.listener(move |s, _, window, cx| s.go(group, window, cx)))
        };
        let name = |name: &'static str| {
            parts::heading(name, c)
                .h(tokens::H_NAV)
                .pl(tokens::SPACE_12 + tokens::SPACE_8)
                .font_weight(FontWeight::MEDIUM)
        };
        parts::rows()
            .children(TOP.iter().map(row))
            .child(name("Agents"))
            .children(AGENTS.iter().map(row))
            .child(name("Macs"))
            .children(MACS.iter().map(row))
    }

    fn found_el(&self, query: &str, c: &Colors, cx: &mut Context<Self>) -> Div {
        let found = rules::found(query);
        if found.is_empty() {
            return div()
                .px(tokens::SPACE_12 + tokens::SPACE_8)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .child("No settings match");
        }
        parts::rows().children(found.into_iter().map(|found| {
            let (group, name) = found;
            parts::place_row(
                format!("st-found-{group}-{name}"),
                None,
                name,
                self.picked == Some(found),
                c,
            )
            .child(
                div()
                    .flex_none()
                    .text_size(tokens::TEXT_META)
                    .font_weight(FontWeight::NORMAL)
                    .text_color(c.fg_muted)
                    .child(group),
            )
            .on_click(cx.listener(move |s, _, window, cx| s.show_found(found, window, cx)))
        }))
    }
}
