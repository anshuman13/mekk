// The page of the open group of Settings, one column in the middle. The groups stand in the window's own list (`side.rs`).
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::rules::{self, MacButton, MacRow};
use super::{CONTEXT, Settings, parts};
use crate::theme::Colors;
use crate::theme::kit::Tip;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, keys, kit, tokens};

impl Settings {
    fn macs(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = Theme::of(cx).c;
        let rows = self.mac_rows(cx);
        rows.into_iter().map(|r| Self::mac_row(r, &c, cx)).collect()
    }

    fn mac_row(row: MacRow, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let MacRow { name, url, under, .. } = row;
        let button = row.button.map(|b| {
            let (label, to) = match b {
                MacButton::Use => ("Use", url.clone()),
                MacButton::Retry => ("Retry", url.clone()),
            };
            Button::new(SharedString::from(format!("st-mac-{url}")), label).on_click(cx.listener(
                move |s, _, window, cx| match b {
                    MacButton::Use => s.use_mac(&to, window, cx),
                    MacButton::Retry => s.retry_mac(to.clone(), cx),
                },
            ))
        });
        // This computer is always there to come back to.
        let more = (!row.on && !rules::is_local(&url)).then(|| {
            let (settings, gone) = (cx.entity(), url.clone());
            let remove = Entry::new("Remove from the list", "trash", move |_, cx| {
                settings.update(cx, |s, cx| s.remove_mac(&gone, cx));
            });
            menu::more(SharedString::from(format!("st-mac-more-{url}")), vec![remove])
        });
        kit::still_row(SharedString::from(format!("st-mac-row-{url}")))
            .child(kit::icon("vm", tokens::ICON, c.fg_muted))
            .child(kit::lines(name, Some(under), c))
            .children(button)
            .children(more)
            .tip(url)
            .into_any_element()
    }

    fn macs_notes(&self, c: &Colors) -> Vec<Div> {
        let problem = self.connect.as_ref().and_then(|x| x.netbird.clone());
        problem.into_iter().map(|t| parts::footnote(t, c)).collect()
    }

    // The open group's page.
    fn group_el(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let unread = self.unread().cloned().map(|e| {
            let retry =
                kit::button("st-retry", "Retry", &c).on_click(cx.listener(|s, _, window, cx| s.load(window, cx)));
            crate::theme::failed(cx, format!("Could not load these settings: {e}"), Some(retry), &c)
        });
        let page = match self.group {
            "Notifications" => self.notices_el(window, cx),
            "Accounts" => self.accounts_el(&c, cx),
            "Models" => self.models_el(&c, cx),
            "Macs" => parts::column()
                .child(parts::title(
                    "Macs",
                    "Where Mekk runs. This window shows one of them.",
                    &c,
                ))
                .child(parts::card(self.macs(cx), &c))
                .children(self.macs_notes(&c)),
            _ => self.general_el(cx),
        };
        page.children(unread)
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let page = self.group_el(window, cx);
        let asks = match self.group {
            "Accounts" => self.accounts_asks(cx),
            "Models" => self.models_asks(cx),
            _ => None,
        };
        let scroll = self.scroll.show(&self.shows(), true);
        let tone = if self.note_ok { c.fg_strong } else { c.err };
        let note = self.note.clone().map(|n| {
            let close = kit::icon_button("st-note-close", "Close", "close", &c).on_click(cx.listener(|s, _, _, cx| {
                s.note = None;
                cx.notify();
            }));
            kit::note(n, tone, vec![close], &c)
        });
        keys::over(div().id("settings-page"), CONTEXT, Some(scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::back))
            .size_full()
            .child(kit::noted(kit::page(self.group, page).track_scroll(scroll), note))
            .children(asks)
    }
}
