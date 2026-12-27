// The page of the open group of Settings, one column in the middle. The groups stand in the window's own list (`side.rs`).
use std::rc::Rc;

use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::rules::{self, MacButton, MacRow};
use super::{CONTEXT, Settings, parts};
use crate::page_picture;
use crate::theme::Colors;
use crate::theme::kit::Tip;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, keys, kit, tokens};

type Pick = Box<dyn Fn(&mut Settings, &str, &mut Window, &mut Context<Settings>)>;

// A segmented choice as web's SegmentedControl.
fn seg(id: &str, options: Vec<(String, String)>, current: &str, pick: Pick, cx: &mut Context<Settings>) -> AnyElement {
    let c = Theme::of(cx).c;
    let pick = Rc::new(pick);
    let items: Vec<_> = options
        .into_iter()
        .map(|(value, label)| {
            let pick = pick.clone();
            kit::seg_item(SharedString::from(format!("{id}-{value}")), label, value == current, &c)
                .on_click(cx.listener(move |s, _, window, cx| pick(s, &value, window, cx)))
        })
        .collect();
    kit::segmented(items, &c).into_any_element()
}

// A row of a settings card: the label over its muted hint, the control at the end.
pub(super) fn setting(id: &str, label: &str, hint: &str, trailing: AnyElement, c: &Colors) -> AnyElement {
    div()
        .id(SharedString::from(format!("st-{id}")))
        .flex()
        .flex_wrap()
        .items_center()
        .gap(tokens::SPACE_12)
        .min_h(kit::ROW_MIN)
        .px(kit::ROW_PAD)
        .py(tokens::SPACE_6)
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(140.))
                .child(kit::lines(label.to_string(), Some(hint.to_string()), c)),
        )
        .child(trailing)
        .into_any_element()
}

// A muted line under a card.
pub(super) fn footnote(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .px(kit::ROW_PAD)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(text.into())
}

impl Settings {
    fn models(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = Theme::of(cx).c;
        let Some(public) = self.public.clone() else {
            return vec![];
        };
        let mut out = vec![];
        let router_btn = kit::button("st-router", if self.router_open { "Close" } else { "Configure" }, &c)
            .on_click(cx.listener(|s, _, window, cx| s.toggle_router(window, cx)))
            .into_any_element();
        out.push(setting(
            "router",
            "OpenRouter",
            if public.providers.iter().any(|p| p.id == "openrouter" && p.enabled) {
                "Models through OpenRouter"
            } else {
                "No key"
            },
            router_btn,
            &c,
        ));
        if self.router_open {
            out.push(self.router_form(cx));
        }
        let enabled: Vec<_> = public.providers.iter().filter(|p| p.enabled).collect();
        if let Some(current) = rules::current_provider(&public.providers, public.default_provider.as_deref()) {
            let trailing = if enabled.len() > 1 {
                let options = enabled.iter().map(|p| (p.id.clone(), p.label.clone())).collect();
                seg(
                    "st-provider",
                    options,
                    &current.id,
                    Box::new(|s, v, window, cx| s.pick_provider(v.to_string(), window, cx)),
                    cx,
                )
            } else {
                kit::meta(current.label.clone(), c.fg_muted).into_any_element()
            };
            out.push(setting(
                "provider",
                "New chats",
                "The provider a new chat starts with",
                trailing,
                &c,
            ));
        }
        out
    }

    fn router_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let view = self.router.as_ref();
        let id = self.model_id(cx);
        let ch = rules::choice(view, &id, self.busy);
        let has_key = view.is_some_and(|v| v.has_key);
        let mut key_row = vec![
            div()
                .relative()
                .flex_1()
                .child(Input::new(&self.key).xsmall())
                .children(page_picture::cover(&c))
                .into_any_element(),
        ];
        if !self.key.read(cx).value().trim().is_empty() {
            key_row.push(
                kit::button("st-key-save", "Save key", &c)
                    .on_click(cx.listener(|s, _, window, cx| s.save_key(false, window, cx)))
                    .into_any_element(),
            );
        }
        if has_key && !self.key_asks {
            key_row.push(
                kit::button("st-key-remove", "Remove key", &c)
                    .on_click(cx.listener(|s, _, _, cx| s.ask_key(true, cx)))
                    .into_any_element(),
            );
        }
        let asks = (has_key && self.key_asks).then(|| {
            let chats = view.map_or(0, |v| v.chats);
            let stop = match chats {
                0 => String::new(),
                1 => "1 open chat uses OpenRouter and stops. ".into(),
                n => format!("{n} open chats use OpenRouter and stop. "),
            };
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_8)
                .child(div().text_color(c.fg_strong).child("Remove the OpenRouter key?"))
                .child(
                    div()
                        .text_color(c.fg_muted)
                        .child(format!("{stop}You need the key to use OpenRouter again.")),
                )
                .child(
                    div()
                        .flex()
                        .gap(tokens::SPACE_8)
                        .child(
                            kit::primary("st-key-keep", "Cancel", "", &c)
                                .on_click(cx.listener(|s, _, _, cx| s.ask_key(false, cx))),
                        )
                        .child(
                            kit::button("st-key-go", "Remove key", &c)
                                .on_click(cx.listener(|s, _, window, cx| s.save_key(true, window, cx))),
                        ),
                )
        });
        let fav_label = if ch.favorite { "Remove favorite" } else { "Add favorite" };
        let fav = (ch.valid && view.is_some() && !self.busy).then(|| {
            kit::button("st-fav", fav_label, &c).on_click(cx.listener(move |s, _, window, cx| {
                let id = s.model_id(cx);
                let Some(v) = s.router.as_ref() else { return };
                let mut favs = v.favorites.clone();
                if favs.contains(&id) {
                    favs.retain(|f| f != &id);
                } else {
                    favs.push(id);
                }
                s.router_load(Some(serde_json::json!({ "favorites": favs })), false, window, cx);
            }))
        });
        let refresh = kit::button("st-refresh", if self.busy { "Loading…" } else { "Refresh catalog" }, &c)
            .on_click(cx.listener(|s, _, window, cx| s.router_load(None, true, window, cx)));
        let hits = view.map(|v| rules::suggestions(v, &id)).unwrap_or_default();
        let hit_rows = hits.into_iter().map(|x| {
            let fav = view.is_some_and(|v| v.favorites.contains(&x));
            let pick = x.clone();
            div()
                .id(SharedString::from(format!("st-hit-{x}")))
                .flex()
                .items_center()
                .gap(tokens::SPACE_8)
                .h(tokens::H_CONTROL)
                .px(tokens::SPACE_8)
                .rounded(tokens::R_ROW)
                .cursor_pointer()
                .hover(|d| d.bg(c.card_hover))
                .child(div().flex_1().min_w_0().text_color(c.fg).child(x))
                .when(fav, |d| d.child(kit::pill("Favorite", c.accent)))
                .on_click(cx.listener(move |s, _, window, cx| {
                    let v = pick.clone();
                    s.model.update(cx, |i, cx| i.set_value(v, window, cx));
                }))
        });
        let detail = ch.valid.then(|| {
            let m = ch.model;
            let text = format!(
                "{id} · {}",
                rules::router_detail(
                    m.map_or("unknown", |m| m.billing.as_str()),
                    m.is_some_and(|m| m.tools),
                    m.and_then(|m| m.context)
                )
            );
            let billing = ch.billing;
            let set = Button::new("st-set-default", rules::accept_label(billing))
                .primary()
                .disabled(ch.blocked)
                .on_click(cx.listener(move |s, _, window, cx| {
                    let id = s.model_id(cx);
                    let sel = serde_json::json!({ "selection": { "id": id, "billing": billing } });
                    s.router_load(Some(sel), false, window, cx);
                }));
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_4)
                .child(kit::hint_line(text, &c))
                .child(div().flex().px(tokens::SPACE_8).child(set))
        });
        let stale = view
            .is_some_and(|v| v.catalog.stale)
            .then(|| kit::hint_line("Catalog unavailable. Refresh before selecting a model.", &c));
        let current = view
            .and_then(|v| v.selection.as_ref())
            .map(|s| kit::hint_line(format!("Default · {} · {}", s.id, s.billing), &c));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_6)
            .px(kit::ROW_PAD)
            .pt(tokens::SPACE_4)
            .pb(tokens::SPACE_12)
            .child(div().flex().items_center().gap(tokens::SPACE_4).children(key_row))
            .children(asks)
            .child(Input::new(&self.model).xsmall())
            .child(div().flex().gap(tokens::SPACE_4).child(refresh).children(fav))
            .children(stale)
            .children(hit_rows)
            .children(detail)
            .children(current)
            .into_any_element()
    }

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
        problem.into_iter().map(|t| footnote(t, c)).collect()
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
            "Notifications" => parts::column()
                .child(parts::title("Notifications", "What makes a sound on this Mac", &c))
                .child(self.notices_el(window, cx)),
            "Accounts" => parts::column()
                .child(parts::title("Accounts", "The logins your sessions run on", &c))
                .child(self.accounts_card(cx)),
            "Models" => {
                let about = "What a new session starts with. You can change it in the session.";
                let rows = self.models(cx);
                let waits = self.public.is_none() && self.unread().is_none();
                parts::column()
                    .child(parts::title("Models", about, &c))
                    .when(waits, |d| d.child(kit::loading("st-loading", 3)))
                    .when(!rows.is_empty(), |d| d.child(parts::card(rows, &c)))
            }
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
        let scroll = self.scroll.show(self.group, true);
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
    }
}
