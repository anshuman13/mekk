// The Travel page: its head and the list of trips. A trip is in `trip.rs`, the forms in `forms.rs`.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Breadcrumbs, Choices};

use super::data::Trip;
use super::{CONTEXT, FOLD, SUBS, Sheet, Travel, rules, today};
use crate::pane;
use crate::theme::dialog::Dialog;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Theme, dialog, keys, kit, tokens};

impl Travel {
    fn head_el(&self, trip: Option<&Trip>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let head = pane::page_head(&c).child(kit::icon("briefcase", tokens::ICON, c.fg_muted));
        let here = match (&self.sheet, trip) {
            (Some(Sheet::Home), _) => Some("Home address".to_owned()),
            (_, trip) => trip.map(|t| t.name.clone()),
        };
        if let Some(here) = here {
            let list = on(cx, |t, window, cx| {
                t.cancel_sheet(window, cx);
                t.back(window, cx);
            });
            let path = Breadcrumbs::new("tv-path").step("Travel", list).here(here);
            let more = trip
                .filter(|_| self.sheet.is_none())
                .map(|t| menu::more("tv-more", Self::trip_menu(&t.id, cx)));
            return head.child(div().min_w_0().child(path)).children(more);
        }
        let me = cx.entity().downgrade();
        let home = Entry::new("Home address", "home", move |window, cx| {
            let _ = me.update(cx, |t, cx| t.open_sheet(Sheet::Home, window, cx));
        });
        let find = pane::button("tv-find", "Find in calendar", cx, |t, _, cx| t.find(cx))
            .quiet()
            .round()
            .loading(self.finding);
        let new = pane::button("tv-new", "New trip", cx, |t, window, cx| {
            t.open_sheet(Sheet::Trip(None), window, cx);
        });
        head.child("Travel")
            .child(menu::more("tv-menu", vec![home]))
            .child(div().flex_1())
            .children(self.data.is_some().then_some(find))
            .children(self.data.is_some().then(|| new.primary().round()))
    }

    fn trip_menu(id: &str, cx: &mut Context<Self>) -> Vec<Entry> {
        type Act = Box<dyn Fn(&mut Travel, &mut Window, &mut Context<Travel>)>;
        let entry = |label: &'static str, icon: &'static str, act: Act| {
            let me = cx.entity().downgrade();
            Entry::new(label, icon, move |window, cx| {
                let _ = me.update(cx, |t, cx| act(t, window, cx));
            })
        };
        let id = id.to_owned();
        vec![
            entry("Ask an agent", "comment", Box::new(|t, _, cx| t.ask(cx))),
            entry(
                "Edit",
                "edit",
                Box::new(move |t, window, cx| t.open_sheet(Sheet::Trip(Some(id.clone())), window, cx)),
            ),
            entry("Copy summary", "copy", Box::new(|t, _, cx| t.copy_summary(cx))),
            entry(
                "Delete",
                "trash",
                Box::new(|t, _, cx| {
                    t.confirm = true;
                    cx.notify();
                }),
            )
            .danger(),
        ]
    }

    // A group that is open unless it was folded, or with `shut` the other way round.
    pub(super) fn group_el(
        &self,
        label: String,
        count: Option<usize>,
        shut: bool,
        rows: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.turned.contains(&label) == shut;
        let key = label.clone();
        pane::group("tv-group", label, count, open, rows, cx, move |t, cx| {
            t.turn(key.clone(), cx);
        })
    }

    pub(super) fn trip_row(&self, name: String, t: &Trip, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let id = t.id.clone();
        kit::stop(pane::row(SharedString::from(format!("tv-trip-{id}")), &c), &c, cx)
            .child(kit::icon("briefcase", tokens::ICON_ROW, c.fg_muted))
            .child(pane::name(name, &c).flex_1())
            .child(pane::meta(rules::trip_dates(t), c.fg_muted))
            .on_click(cx.listener(move |t, _, window, cx| t.open_trip(id.clone(), window, cx)))
            .into_any_element()
    }

    fn list_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let Some(d) = &self.data else {
            let body = div().p(tokens::SPACE_16);
            return match &self.error {
                Some(e) => {
                    let retry = kit::button("tv-retry", "Retry", &c).on_click(cx.listener(|t, _, _, cx| t.load(cx)));
                    let text = format!("Could not load trips: {e}");
                    body.child(crate::theme::failed(cx, text, Some(retry), &c))
                }
                None => body.child(kit::loading_lines("tv-loading", 5)),
            };
        };
        if d.trips.is_empty() {
            return pane::empty(
                "briefcase",
                "No trips yet",
                "Mekk finds flights, trains and hotels in your calendar and makes trips of them.",
                [
                    pane::button("tv-first-new", "New trip", cx, |t, window, cx| {
                        t.open_sheet(Sheet::Trip(None), window, cx);
                    }),
                    pane::button("tv-first-find", "Find in calendar", cx, |t, _, cx| t.find(cx))
                        .primary()
                        .loading(self.finding),
                ],
                &c,
            );
        }
        let day = today();
        let trips = rules::sort_trips(&d.trips, &day);
        let mut list = div().flex().flex_col().pt(tokens::SPACE_8).pb(tokens::SPACE_24);
        for (label, state) in [
            ("Now", "now"),
            ("Coming", "upcoming"),
            ("No days yet", ""),
            ("Past", "past"),
        ] {
            let of: Vec<&Trip> = trips
                .iter()
                .filter(|t| rules::trip_state(&t.from, &t.to, &day) == state)
                .collect();
            if of.is_empty() {
                continue;
            }
            let past = state == "past";
            let shown = if past && !self.all {
                of.len().min(FOLD)
            } else {
                of.len()
            };
            let mut rows: Vec<AnyElement> = of[..shown]
                .iter()
                .map(|t| self.trip_row(t.name.clone(), t, cx))
                .collect();
            if shown < of.len() {
                let more = pane::more("tv-all", of.len() - shown, &c).on_click(cx.listener(|t, _, _, cx| {
                    t.all = true;
                    cx.notify();
                }));
                rows.push(more.into_any_element());
            }
            list = list.child(self.group_el(label.into(), Some(of.len()), past, rows, cx));
        }
        list
    }

    fn tabs_el(&self, cx: &mut Context<Self>) -> Div {
        let at = SUBS.iter().position(|s| Some(*s) == self.sub).map_or(0, |i| i + 1);
        let me = cx.weak_entity();
        let [a, b, d] = SUBS;
        let tabs = Choices::pills("tv-tabs", "Parts", ["Plan", a, b, d], Some(at)).on_pick(move |i, window, cx| {
            let sub = i.checked_sub(1).map(|i| SUBS[i]);
            let _ = me.update(cx, |t, cx| t.open_sub(sub, window, cx));
        });
        pane::bar_row().child(tabs)
    }

    // Asks before the open trip goes.
    fn question(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        if !self.confirm {
            return None;
        }
        let ask = dialog::dialog(
            "tv-delete",
            "Delete this trip and its receipts?",
            "",
            "Delete",
            cx.listener(|t, _, _, cx| t.delete(cx)),
            cx.listener(|t, _, _, cx| {
                t.confirm = false;
                cx.notify();
            }),
        );
        Some(ask.deletes())
    }
}

impl Render for Travel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let trip = self.trip().cloned();
        let form = self.sheet.clone().filter(|s| *s != Sheet::Trip(None));
        let tabs = (trip.is_some() && form.is_none()).then(|| self.tabs_el(cx));
        let body = match (&form, &trip) {
            (Some(sheet), _) => self.form_el(sheet, cx),
            (None, Some(t)) => self.trip_el(t, cx),
            (None, None) => self.list_el(cx),
        };
        let note = self.note.clone().map(|n| {
            let close = kit::icon_button("tv-note-close", "Close", "close", &c).on_click(cx.listener(|t, _, _, cx| {
                t.note = None;
                cx.notify();
            }));
            kit::note(n, c.fg_strong, vec![close], &c)
        });
        // The line over every page says it when the Mac does not answer.
        let stale = self
            .error
            .as_ref()
            .filter(|_| self.data.is_some() && !crate::shell::away::is(cx));
        let stale = stale.map(|e| {
            let retry = pane::button("tv-again", "Retry", cx, |t, _, cx| t.load(cx)).quiet();
            pane::failed(format!("Could not refresh trips: {e}"), [retry], &c)
        });
        let part = self.part();
        let scroll = self.scroll.show(&part, self.data.is_some());
        let id = SharedString::from(format!("travel-{part}"));
        let page = pane::page()
            .child(self.head_el(trip.as_ref(), cx))
            .children(stale)
            .children(tabs)
            .child(div().flex_1().min_h_0().child(kit::page(id, body).track_scroll(scroll)));
        keys::over(div().id("travel"), CONTEXT, Some(scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::back_key))
            .size_full()
            .child(kit::noted(page, note))
            .children(self.question(cx))
            .children((self.sheet == Some(Sheet::Trip(None))).then(|| self.new_el(cx)))
    }
}
