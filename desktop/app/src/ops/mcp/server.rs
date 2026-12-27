// The page of one MCP server: who is signed in, where it comes from and its tools, or what it says when it does not
// start. What it can be told is in its menu.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::{Back, CONNECTORS_URL, McpPage};
use crate::ops::data::{McpRow, McpTool};
use crate::ops::mcp_rules::{self as rules, DetailState};
use crate::page_picture;
use crate::protocol::ClientMessage;
use crate::settings::parts;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, kit, tokens};

type Act = Box<dyn Fn(&mut McpPage, &mut Context<McpPage>)>;

fn code(text: String, c: &Colors) -> Div {
    div()
        .min_w_0()
        .font_family(tokens::FONT_CODE)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(text)
}

impl McpPage {
    pub(super) fn server_menu(&self, r: &McpRow, cx: &Context<Self>) -> Vec<Entry> {
        let state = self.state(r, cx);
        let me = cx.entity().downgrade();
        let act = |label: &'static str, icon: &'static str, act: Act| {
            let me = me.clone();
            Entry::new(label, icon, move |_, cx| {
                let _ = me.update(cx, |p, cx| act(p, cx));
            })
        };
        let mut entries = vec![];
        if r.account.is_none() {
            let (to, label) = match rules::group_of(r, &self.groups) {
                "work" => ("personal", "Move to Personal"),
                _ => ("work", "Move to Work"),
            };
            let key = rules::group_key(&r.name);
            entries.push(act(
                label,
                "arrow-swap",
                Box::new(move |p, cx| p.save_group(key.clone(), to, cx)),
            ));
        }
        if state.manage {
            entries.push(Entry::new("Manage on claude.ai", "globe", |_, cx| {
                cx.open_url(CONNECTORS_URL)
            }));
        }
        if state.add {
            let text = rules::use_text(&r.name, None);
            let copy = move |p: &mut Self, cx: &mut Context<Self>| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                p.say("Copied; paste it in the message box", cx);
            };
            entries.push(act("Copy use line", "copy", Box::new(copy)));
        }
        if let Some(to) = state.toggle {
            let (enabled, name) = (to == "enable", r.name.clone());
            let label = if enabled {
                "On in this session"
            } else {
                "Off in this session"
            };
            let toggle = move |p: &mut Self, cx: &mut Context<Self>| {
                let name = name.clone();
                p.send(ClientMessage::McpToggle { name, enabled }, cx);
            };
            entries.push(act(label, "circle-slash", Box::new(toggle)).about(self.session_title(cx)));
        }
        if let Some(app) = &r.connector {
            let (id, on) = (app.id.clone(), !app.enabled);
            let label = if on { "Turn on" } else { "Turn off" };
            entries.push(act(
                label,
                "circle-slash",
                Box::new(move |p, cx| p.toggle_app(id.clone(), on, cx)),
            ));
        }
        let (label, icon) = if self.is_hidden(r) {
            ("Show it again", "eye")
        } else {
            ("Hide", "eye-closed")
        };
        let row = r.clone();
        entries.push(act(label, icon, Box::new(move |p, cx| p.hide(&row, cx))));
        entries
    }

    fn state(&self, r: &McpRow, cx: &App) -> DetailState {
        rules::detail_state(r, self.can("mcpEdit", cx), self.can("connectors", cx))
    }

    // The email of the login a claude.ai connector belongs to, or the account's name.
    fn signed_in(&self, r: &McpRow) -> Option<String> {
        let account = r.account.as_ref()?;
        let id = format!("claude:{account}");
        let login = self.accounts.iter().flat_map(|a| &a.accounts).find(|a| a.id == id);
        let email = login.and_then(|a| a.email.clone());
        email.or_else(|| self.labels.get(account).cloned())
    }

    pub(super) fn server_el(&self, r: &McpRow, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = self.state(r, cx);
        let fails = r.status == "failed";
        let about = if fails {
            "Does not start".into()
        } else {
            rules::state_of(r).1
        };
        let more = menu::more("mcp-server-menu", self.server_menu(r, cx));
        let mut page = parts::column()
            .child(
                parts::back("mcp-back", "MCP servers", c)
                    .on_click(cx.listener(|p, _, window, cx| p.back(&Back, window, cx))),
            )
            .child(parts::title(rules::short_name(&r.name).to_owned(), about, c).child(more))
            .child(parts::card(self.facts(r, &state, fails, c), c))
            .children(self.foot(r, &state, fails, cx));
        let tools = r.tools.clone().unwrap_or_default();
        if tools.is_empty() && !fails {
            let none = match state.no_tools.hint {
                Some(h) => format!("{}. {h}", state.no_tools.title),
                None => state.no_tools.title.to_owned(),
            };
            return page.child(parts::footnote(none, c));
        }
        for (title, list) in rules::tool_groups(&tools).into_iter().filter(|(_, l)| !l.is_empty()) {
            let rows = list.into_iter().map(|t| self.tool_row(t, c, cx)).collect();
            page = page.child(parts::head(title, c)).child(parts::card(rows, c));
        }
        page
    }

    fn facts(&self, r: &McpRow, state: &DetailState, fails: bool, c: &Colors) -> Vec<AnyElement> {
        let says = r
            .error
            .clone()
            .filter(|_| fails || state.show_error || r.blocked.is_some());
        let says = says.map(|why| {
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_4)
                .px(tokens::SPACE_16)
                .py(tokens::SPACE_12)
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.fg_strong)
                        .child("What it says"),
                )
                .child(code(why, c))
                .into_any_element()
        });
        let personal = rules::group_of(r, &self.groups) == "personal";
        let facts = [
            ("Signed in as", self.signed_in(r).filter(|_| r.status == "connected")),
            ("From", Some(rules::source_of(r, &self.labels))),
            ("Used by", Some(if personal { "Personal" } else { "Work" }.to_owned())),
            ("In this session", Some(state.in_chat.to_owned())),
        ];
        let facts = facts.into_iter().filter_map(|(name, value)| {
            let id = SharedString::from(format!("mcp-fact-{name}"));
            Some(
                parts::row(id, name, "", c)
                    .child(parts::value(value?, c))
                    .into_any_element(),
            )
        });
        // It can have a key in it.
        let command = r.command.clone().map(|command| {
            let covered = page_picture::taking();
            let text = if covered { page_picture::COVERED.into() } else { command };
            let name = if rules::type_of(r) == "Web" {
                "Address"
            } else {
                "Command"
            };
            parts::row("mcp-fact-command", name, "", c)
                .child(code(text, c).max_w(relative(0.7)))
                .into_any_element()
        });
        says.into_iter().chain(facts).chain(command).collect()
    }

    fn foot(&self, r: &McpRow, state: &DetailState, fails: bool, cx: &mut Context<Self>) -> Option<Div> {
        let mut buttons: Vec<Button> = vec![];
        if fails {
            let (name, live) = (r.name.clone(), state.reconnect);
            let retry = cx.listener(move |p, _: &ClickEvent, _, cx| {
                if live {
                    p.retry(&name, cx);
                } else {
                    p.load(true, cx);
                }
            });
            buttons.push(
                Button::new("mcp-retry", "Retry")
                    .round()
                    .disabled(self.busy)
                    .on_click(retry),
            );
            let row = r.clone();
            let fix = Button::new("mcp-fix", "Fix with an agent").primary().round();
            buttons.push(fix.on_click(cx.listener(move |p, _, _, cx| p.fix(&row, cx))));
        }
        if let Some(how) = state.login {
            let row = r.clone();
            let label = if how == "claudeai" {
                "Sign in on claude.ai"
            } else {
                "Sign in"
            };
            let button = Button::new("mcp-login", label).primary().round();
            buttons.push(button.on_click(cx.listener(move |p, _, _, cx| p.login(&row, how, cx))));
        }
        (!buttons.is_empty()).then(|| div().flex().justify_end().gap(tokens::SPACE_8).children(buttons))
    }

    // A press shows what the tool takes.
    fn tool_row(&self, t: &McpTool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let about = t
            .description
            .as_deref()
            .unwrap_or("")
            .lines()
            .next()
            .unwrap_or("")
            .to_owned();
        let inputs = rules::inputs(t);
        let open = self.tools_open.contains(&t.name);
        let row = parts::row(
            SharedString::from(format!("mcp-tool-{}", t.name)),
            t.name.clone(),
            about,
            c,
        );
        if inputs.is_empty() {
            return row.into_any_element();
        }
        let (name, hover) = (t.name.clone(), c.card_hover);
        let arrow = if open { "chevron-down" } else { "chevron-right" };
        let row = row
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(kit::icon(arrow, tokens::ICON, c.fg_muted));
        let row = kit::stop(row, c, cx).on_click(cx.listener(move |p, _, _, cx| {
            if p.tools_open.contains(&name) {
                p.tools_open.retain(|t| *t != name);
            } else {
                p.tools_open.push(name.clone());
            }
            cx.notify();
        }));
        let lines = inputs.into_iter().map(|(name, says)| {
            let name = code(name, c).text_color(c.fg);
            div().flex().gap(tokens::SPACE_12).child(name).child(code(says, c))
        });
        let body = open.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_4)
                .px(tokens::SPACE_16)
                .pb(tokens::SPACE_12)
                .children(lines)
        });
        div().flex().flex_col().child(row).children(body).into_any_element()
    }
}
