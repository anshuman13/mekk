// The list at the left of the window: the name with its menu, the pages, the Mordin section and the Sessions section.
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{ClickedAgain, Page, Sidebar, parts, title};
use crate::settings::Settings;
use crate::settings::rules::MacButton;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, tokens};

pub(super) const TOP: [(&str, Page); 3] = [
    ("inbox", Page::Needs),
    ("pull-request", Page::GitHub),
    ("history", Page::AllChats),
];
pub(super) const MORDIN: [(&str, Page); 5] = [
    ("home", Page::Home),
    ("pass", Page::Tasks),
    ("calendar", Page::Meetings),
    ("comment", Page::Summary),
    ("cube", Page::Projects),
];
// Behind More.
const MORE: [(&str, Page); 6] = [
    ("stack", Page::Board),
    ("book", Page::Wiki),
    ("sync", Page::Jobs),
    ("lightbulb", Page::Memory),
    ("graph-line", Page::Finance),
    ("briefcase", Page::Travel),
];
pub fn page_icon(page: Page) -> &'static str {
    let listed = TOP.iter().chain(&MORDIN).chain(&MORE).find(|(_, p)| *p == page);
    listed.map_or_else(
        || match page {
            Page::Chat => "comment",
            Page::Changes => "source-control",
            Page::Review => "diff",
            Page::Terminal => "terminal",
            Page::Sketches => "paintcan",
            Page::Deploy => "rocket",
            Page::Search | Page::HubSearch => "search",
            Page::Usage => "graph",
            Page::Settings => "settings-gear",
            Page::Mcp => "plug",
            Page::Design => "symbol-color",
            Page::Away => "warning",
            Page::Mordin => "sparkle",
            _ => "folder",
        },
        |(icon, _)| *icon,
    )
}

const LOGO: Pixels = px(20.);

// Wide enough for the whole name of most Macs.
const MACS_W: Pixels = px(280.);

// Any element as the button of a menu.
fn opens(id: &'static str, el: impl IntoElement, anchor: Anchor, entries: Vec<Entry>) -> impl IntoElement {
    opens_wide(id, el, anchor, px(0.), entries)
}

fn opens_wide(
    id: &'static str,
    el: impl IntoElement,
    anchor: Anchor,
    least: Pixels,
    entries: Vec<Entry>,
) -> impl IntoElement {
    let entries = Rc::new(entries);
    Button::new(id)
        .ghost()
        .p_0()
        .h(tokens::H_NAV)
        .rounded(tokens::R_CONTROL)
        .child(el)
        .dropdown_menu_with_anchor(anchor, move |m, window, cx| {
            menu::fill(m.min_w(least), &entries, window, cx)
        })
}

// The Macs of Settings > Macs, in a menu that switches as it does. One that answers has a green icon.
fn macs(settings: &Entity<Settings>, c: &Colors, cx: &App) -> Vec<Entry> {
    let rows = settings.read(cx).mac_rows(cx).into_iter();
    rows.map(|row| {
        let live = matches!(row.button, Some(MacButton::Use)) || (row.on && row.button.is_none());
        let (settings, url, button) = (settings.clone(), row.url, row.button);
        Entry::toggle(row.name, row.on, move |window, cx| {
            settings.update(cx, |s, cx| match button {
                Some(MacButton::Use) => s.use_mac(&url, window, cx),
                Some(MacButton::Retry) => s.retry_mac(url.clone(), cx),
                None => {}
            });
        })
        .mark("vm", if live { c.ok } else { c.fg_muted })
        .note(if button == Some(MacButton::Retry) { "Retry" } else { "" })
    })
    .collect()
}

impl Sidebar {
    fn goes(&self, icon: &'static str, page: Page, cx: &Context<Self>) -> Entry {
        let bar = cx.entity();
        Entry::new(title(page), icon, move |_, cx| {
            bar.update(cx, |s, cx| s.open_page(page, cx));
        })
    }

    // The name of the app with Settings and Usage, then search and a new session.
    pub(super) fn name_row(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let entries = vec![
            self.goes("settings-gear", Page::Settings, cx).keys("secondary-,"),
            self.goes("graph", Page::Usage, cx),
        ];
        let name = div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_6)
            .px(tokens::SPACE_4)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(LOGO)
                    .rounded(tokens::SPACE_6)
                    .bg(c.primary)
                    .text_size(tokens::TEXT_META)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.on_primary)
                    .child("M"),
            )
            .child(
                div()
                    .text_size(tokens::TEXT_SMALL)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg_strong)
                    .child("Mekk"),
            )
            .child(parts::icon("chevron-down", tokens::ICON, c.fg_muted));
        let round = c.border;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_4)
            .h(tokens::H_BAR)
            .px(tokens::SPACE_12)
            .child(opens("app-menu", name, Anchor::TopLeft, entries))
            .child(div().flex_1())
            .child(
                parts::act("sidebar-search", "search", c)
                    .size(tokens::H_CONTROL)
                    .debug_selector(|| "sidebar-search".into())
                    .tip("Search (⌘K)")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(crate::shell::OpenPalette), cx)),
            )
            .child(
                parts::act("session-new", "edit", c)
                    .size(tokens::H_CONTROL)
                    .rounded_full()
                    .border_1()
                    .border_color(round)
                    .bg(c.surf_card)
                    .debug_selector(|| "session-new".into())
                    .tip("New session (⌘N)")
                    .on_click(cx.listener(|s, _, _, cx| s.new_here(cx))),
            )
    }

    pub(super) fn page_row(
        &self,
        (icon, page): (&'static str, Page),
        focused: bool,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let key = format!("page-{}", page.name());
        let cursor = focused && self.cursor.as_deref() == Some(key.as_str());
        let count = self.counts.get(page.name()).copied().unwrap_or_default();
        let row = parts::place_row(key.clone(), Some(icon), title(page), self.page == page, c)
            .children((count > 0).then(|| parts::count(count, c)))
            .debug_selector(move || key.clone())
            .on_click(cx.listener(move |s, _, window, cx| {
                s.focus.focus(window, cx);
                s.go(page, cx);
            }));
        self.with_cursor(row, cursor, c)
    }

    // A click on the page that shows closes its open item.
    pub(super) fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == page {
            cx.emit(ClickedAgain);
        }
        self.open_page(page, cx);
    }

    fn more_row(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let entries = MORE.iter().map(|&(icon, page)| self.goes(icon, page, cx)).collect();
        let on = MORE.iter().any(|(_, page)| self.page == *page);
        let row = parts::place_row("mordin-more", Some("ellipsis"), "More", on, c)
            .mx_0()
            .w_full();
        div()
            .mx(parts::EDGE)
            .child(opens("more-pages", row, Anchor::TopRight, entries))
    }

    pub(super) fn mordin_section(&self, focused: bool, c: &Colors, cx: &Context<Self>) -> Div {
        let open = !self.mordin_folded;
        let head = parts::fold_head("mordin-fold", "Mordin", open, c).on_click(cx.listener(|s, _, _, cx| {
            s.mordin_folded = !s.mordin_folded;
            cx.notify();
        }));
        let list = parts::rows().child(head);
        if !open {
            return list;
        }
        list.children(MORDIN.iter().map(|row| self.page_row(*row, focused, c, cx)))
            .child(self.more_row(c, cx))
    }

    // The Mac in use, with the others in its menu. Nothing while there is only one.
    fn mac_row(&self, c: &Colors, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let settings = self.settings.as_ref()?;
        let rows = settings.read(cx).mac_rows(cx);
        let used = rows.iter().find(|r| r.on).filter(|_| rows.len() > 1)?;
        let row = parts::place_row("mac-in-use", Some("vm"), used.name.clone(), false, c)
            .mx_0()
            .w_full();
        Some(opens_wide(
            "macs",
            row,
            Anchor::BottomLeft,
            MACS_W,
            macs(settings, c, cx),
        ))
    }

    // The update, the Mac in use and Help, at the foot.
    pub(super) fn foot(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let update = self.update.as_ref().and_then(|update| {
            let item = update.read(cx).item()?;
            let entity = update.clone();
            let button = parts::act("app-update", "cloud-download", c).size(tokens::H_CONTROL);
            Some(if item.click {
                button
                    .tip(format!("{}. What you typed and what is open stay", item.text))
                    .on_click(move |_, _, cx| entity.update(cx, |u, cx| u.click(cx)))
            } else {
                button.tip(format!(
                    "{}. Mekk restarts by itself when you are not using it",
                    item.text
                ))
            })
        });
        div()
            .flex()
            .flex_none()
            .flex_col()
            .px(tokens::SPACE_12)
            .pb(tokens::SPACE_4)
            .children(update)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_4)
                    .children(self.mac_row(c, cx).map(|row| div().flex_1().min_w_0().child(row)))
                    .child(
                        parts::act("foot-help", "question", c)
                            .size(tokens::H_CONTROL)
                            .tip("Help")
                            .on_click(|_, window, cx| window.dispatch_action(Box::new(crate::shell::OpenPalette), cx)),
                    ),
            )
    }

    pub(super) fn list_view(&self, focused: bool, cx: &Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(parts::rows().children(TOP.iter().map(|row| self.page_row(*row, focused, &c, cx))))
            .child(self.mordin_section(focused, &c, cx))
            .child(self.sessions_section(focused, &c, cx))
    }
}
