// The list of MCP servers: what needs you first with the button that helps, then those that work, seven until Show more.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::{CONNECTORS_URL, McpPage};
use crate::ops::data::McpRow;
use crate::ops::mcp_rules::{self as rules, Filter, FilterCounts, Help, SHOWS};
use crate::ops::session_field;
use crate::settings::parts;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, kit};

impl McpPage {
    fn filter_menu(&self, counts: &FilterCounts, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.entity().downgrade();
        let first = |i: usize, name: &'static str, e: Entry| if i == 0 { e.group(name) } else { e };
        let mut entries: Vec<Entry> = vec![];
        for (i, (k, _)) in counts.show.iter().enumerate() {
            let label = SHOWS.iter().find(|s| s.0 == k).map_or(k.as_str(), |s| s.1).to_owned();
            let (k, me, on) = (k.clone(), me.clone(), self.filter.show == *k);
            let entry = Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |p, cx| p.show_only(&k, cx));
            });
            entries.push(first(i, "Show", entry));
        }
        let places = counts.place.iter().filter(|_| counts.place.len() > 2);
        for (i, (k, _)) in places.enumerate() {
            let (k, me, on) = (k.clone(), me.clone(), self.filter.place == *k);
            let entry = Entry::toggle(rules::where_label(&k, &self.labels), on, move |_, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.filter.place.clone_from(&k);
                    cx.notify();
                });
            });
            entries.push(first(i, "Source", entry));
        }
        entries
    }

    fn show_only(&mut self, show: &str, cx: &mut Context<Self>) {
        show.clone_into(&mut self.filter.show);
        cx.notify();
    }

    fn list_menu(&self, cx: &Context<Self>) -> Vec<Entry> {
        let act = |label: &'static str, icon: &'static str, act: fn(&mut Self, &mut Context<Self>)| {
            let me = cx.entity().downgrade();
            Entry::new(label, icon, move |_, cx| {
                let _ = me.update(cx, act);
            })
        };
        let check = act("Check all", "refresh", |p, cx| p.load(true, cx)).disabled(self.busy);
        let hidden = if self.filter.show == "hidden" {
            act("Show the other servers", "eye", |p, cx| p.show_only("all", cx))
        } else {
            act("Show hidden servers", "eye", |p, cx| p.show_only("hidden", cx))
        };
        let mut entries = vec![check, hidden];
        if session_field(&self.store, "provider", cx) != "codex" {
            entries.push(Entry::new("Add claude.ai connector", "globe", |_, cx| {
                cx.open_url(CONNECTORS_URL);
            }));
        }
        entries
    }

    fn add_button(cx: &mut Context<Self>) -> Button {
        Button::new("mcp-add", "Add a server")
            .primary()
            .round()
            .on_click(cx.listener(|p, _, _, cx| p.add(cx)))
    }

    pub(super) fn list_el(&self, rows: &[McpRow], c: &Colors, cx: &mut Context<Self>) -> Div {
        let hidden = |r: &McpRow| self.is_hidden(r);
        let query = self.query.read(cx).value().to_string();
        let fits = |r: &&McpRow| rules::mcp_matches(r, &query, &self.labels);
        let searched: Vec<McpRow> = rows.iter().filter(fits).cloned().collect();
        let counts = rules::filter_counts(&searched, &self.filter, &hidden);
        let f = rules::valid_filter(&self.filter, &counts);
        let list = rules::mcp_list(&searched, &f, &hidden);
        let narrowed = f != Filter::default();
        let none = rows.is_empty() && self.probed.is_some() && self.error.is_none();
        let title = parts::title("MCP servers", "Tools your sessions can use", c)
            .child(menu::more("mcp-menu", self.list_menu(cx)))
            .children((!none).then(|| Self::add_button(cx)));
        let unread = self.error.clone().map(|e| {
            let retry = kit::button("mcp-retry", "Retry", c).on_click(cx.listener(|p, _, _, cx| p.load(true, cx)));
            crate::theme::failed(cx, e, Some(retry), c)
        });
        let mut page = parts::column().child(title).children(unread);
        if none {
            let under = "An agent adds one after your yes and checks that it works";
            let row = parts::row("mcp-none", "No servers yet", under, c).child(Self::add_button(cx));
            return page.child(parts::card(vec![row.into_any_element()], c));
        }
        if rows.is_empty() {
            return page.when(self.error.is_none(), |d| d.child(kit::loading("mcp-loading", 6)));
        }
        page = page.child(parts::filter(&self.query, c).child(menu::filter_on(
            "mcp-filter",
            narrowed,
            self.filter_menu(&counts, cx),
        )));
        if list.is_empty() {
            let clear = Button::new("mcp-clear", "Clear filters")
                .quiet()
                .on_click(cx.listener(|p, _, window, cx| {
                    p.filter = Filter::default();
                    p.query.update(cx, |q, cx| q.set_value("", window, cx));
                    cx.notify();
                }));
            let line = div()
                .flex()
                .items_center()
                .child(parts::footnote(rules::no_match_text(&query), c))
                .when(narrowed, |d| d.child(clear));
            return page.child(line);
        }
        // What was searched for shows in full.
        let found = narrowed || !query.trim().is_empty();
        for (title, items) in rules::mcp_sections(&list) {
            page = self.section(page, title, &items, found, c, cx);
        }
        page
    }

    fn section(
        &self,
        page: Div,
        title: &'static str,
        items: &[&McpRow],
        found: bool,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let n = items.len();
        let shown = match title {
            _ if found || self.unfolded.contains(&title) => n,
            "Needs attention" => n,
            "Working" => n.min(kit::FOLD),
            _ => 0,
        };
        let show = cx.listener(move |p: &mut Self, _: &ClickEvent, _, cx| {
            p.unfolded.push(title);
            cx.notify();
        });
        if shown == 0 {
            return page.child(parts::more("mcp-all-off", format!("{n} turned off"), c).on_click(show));
        }
        let mut rows: Vec<_> = items[..shown].iter().map(|r| self.server_row(r, c, cx)).collect();
        if shown < n {
            let id = SharedString::from(format!("mcp-all-{title}"));
            let more = parts::more(id, format!("Show {} more", n - shown), c).on_click(show);
            rows.push(more.into_any_element());
        }
        page.child(parts::head(title, c)).child(parts::card(rows, c))
    }

    fn server_row(&self, r: &McpRow, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let key = rules::row_key(r);
        let personal = r.account.is_none() && rules::group_of(r, &self.groups) == "personal";
        let line = rules::row_line(r, personal, &self.labels);
        let id = SharedString::from(format!("mcp-row-{key}"));
        let row = parts::row(id, rules::short_name(&r.name).to_owned(), line, c);
        let button = |part: &str, label: &'static str, does: Help, cx: &mut Context<Self>| {
            let (row, key) = (r.clone(), key.clone());
            let id = SharedString::from(format!("mcp-{part}-{key}"));
            Button::new(id, label)
                .round()
                .on_click(cx.listener(move |p, _, window, cx| {
                    // The row under it opens the server.
                    cx.stop_propagation();
                    match does {
                        Help::SignIn(how) => p.login(&row, how, cx),
                        Help::Retry => p.retry(&row.name, cx),
                        Help::Details => p.show(key.clone(), window, cx),
                    }
                }))
        };
        let row = match rules::help_of(r, self.can("mcpEdit", cx)) {
            Some(Help::SignIn(how)) => row.child(button("signin", "Sign in", Help::SignIn(how), cx).primary()),
            Some(Help::Retry) => row
                .child(button("details", "Details", Help::Details, cx).quiet())
                .child(button("retry", "Retry", Help::Retry, cx)),
            Some(Help::Details) => row.child(button("details", "Details", Help::Details, cx)),
            None => parts::opens(row, c),
        };
        let entries = Rc::new(self.server_menu(r, cx));
        let pick = key.clone();
        let row = kit::stop(row.cursor_pointer(), c, cx)
            .on_click(cx.listener(move |p, _, window, cx| p.show(pick.clone(), window, cx)));
        menu::on_right_click(&format!("mcp-row-{key}"), row, entries)
    }
}
