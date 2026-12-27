// Add a statement, behind Accounts: how to get the file, a place to drop it, and after it what each file added. The files
// go to the server one after the other, also while another page shows.
use std::path::{Path, PathBuf};

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::finance::Finance;
use crate::finance::view::{note, title, word};
use crate::format::plural;
use crate::net::Api;
use crate::net::finance::Added;
use crate::pane;
use crate::theme::{Colors, Theme, kit, tokens};

// What the server takes.
const MAX_STATEMENT: u64 = 20_000_000;
const STATEMENTS: &str = "https://www.interactivebrokers.com/sso/Login?RL=1";
// The server's words for a file whose account is not here yet.
const NEW_ACCOUNT: &str = "It belongs to an account Mekk does not know";
const DROP_H: Pixels = px(160.);

enum State {
    Waits,
    Reads,
    Added(Added),
    Refused(String),
}

struct Sent {
    path: PathBuf,
    state: State,
}

#[derive(Default)]
pub(crate) struct Statement {
    files: Vec<Sent>,
}

impl Statement {
    pub(crate) fn is_busy(&self) -> bool {
        self.files
            .iter()
            .any(|f| matches!(f.state, State::Waits | State::Reads))
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn send(api: &Api, path: &Path, ask: bool) -> Result<Added, String> {
    let read = || -> std::io::Result<Vec<u8>> {
        if std::fs::metadata(path)?.len() > MAX_STATEMENT {
            return Err(std::io::Error::other("It is larger than 20 MB"));
        }
        std::fs::read(path)
    };
    let csv = read().map_err(|e| e.to_string())?;
    api.finance_upload(&name_of(path), &csv, ask)
}

// "118 transactions added", "96 added, 14 were here already".
fn added_text(a: &Added) -> String {
    if a.skipped == 0 {
        return format!("{} added", plural(a.added, "transaction"));
    }
    format!("{} added, {} were here already", a.added, a.skipped)
}

impl Finance {
    pub fn open_statement(&mut self, cx: &mut Context<Self>) {
        self.detail = None;
        if self.view != "portfolio" {
            self.set_view("portfolio", cx);
        }
        self.open_page(Some("statement"), cx);
        if !self.statement.is_busy() {
            self.statement = Statement::default();
        }
    }

    fn pick_statements(&mut self, cx: &mut Context<Self>) {
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Add".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = pick.await else { return };
            let _ = this.update(cx, |f, cx| f.take_statements(paths, cx));
        })
        .detach();
    }

    fn take_statements(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let busy = self.statement.is_busy();
        if !busy {
            self.statement.files.clear();
        }
        let files = paths.into_iter().map(|path| Sent {
            path,
            state: State::Waits,
        });
        self.statement.files.extend(files);
        if !busy {
            self.next_statement(cx);
        }
        cx.notify();
    }

    fn next_statement(&mut self, cx: &mut Context<Self>) {
        match self
            .statement
            .files
            .iter()
            .position(|f| matches!(f.state, State::Waits))
        {
            Some(at) => self.send_statement(at, true, cx),
            None => self.load(cx),
        }
    }

    // With `ask` a file of an unknown account is not added.
    fn send_statement(&mut self, at: usize, ask: bool, cx: &mut Context<Self>) {
        let Some(file) = self.statement.files.get_mut(at) else {
            return;
        };
        file.state = State::Reads;
        let (api, path) = (self.api.clone(), file.path.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { send(&api, &path, ask) }).await;
            let _ = this.update(cx, |f, cx| {
                if let Some(file) = f.statement.files.get_mut(at) {
                    file.state = got.map_or_else(State::Refused, State::Added);
                }
                f.next_statement(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::finance) fn statement_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let head = title(
            "Add a statement",
            [word("For history the daily sync does not have")],
            &c,
        );
        let page = div().flex().flex_col().gap(tokens::SPACE_16).child(head);
        if self.statement.files.is_empty() {
            let open = pane::button("fn-statement-open", "Open", cx, |_, _, cx| cx.open_url(STATEMENTS)).quiet();
            let steps = vec![
                step(
                    "1. Open Interactive Brokers",
                    "Statements, then Activity",
                    c.fg_muted,
                    Some(open),
                    &c,
                ),
                step(
                    "2. Download a year as CSV",
                    "One file for each year",
                    c.fg_muted,
                    None,
                    &c,
                ),
                step("3. Add the files here", "", c.fg_muted, None, &c),
            ];
            return page.child(kit::list(steps, kit::ROW_PAD, &c)).child(self.drop_el(
                "Drop files here",
                "Choose files",
                &c,
                cx,
            ));
        }
        let files = self.statement.files.iter().enumerate().map(|(i, f)| {
            let (text, color, button) = match &f.state {
                State::Waits => ("Waiting".to_owned(), c.fg_muted, None),
                State::Reads => ("Reading".to_owned(), c.fg_muted, None),
                State::Added(a) => (added_text(a), c.fg_muted, None),
                State::Refused(why) => {
                    let add = why.starts_with(NEW_ACCOUNT).then(|| {
                        let act =
                            crate::theme::press::on(cx, move |f: &mut Self, _, cx| f.send_statement(i, false, cx));
                        tilework_gpui::Button::new(("fn-statement-account", i), "Add the account")
                            .on_click(move |_, window, cx| act(window, cx))
                    });
                    (why.clone(), c.err, add)
                }
            };
            step(&name_of(&f.path), &text, color, button, &c)
        });
        let files: Vec<AnyElement> = files.collect();
        let page = page.child(kit::list(files, kit::ROW_PAD, &c));
        if self.statement.is_busy() {
            return page;
        }
        let done = self.statement.files.iter().filter_map(|f| match &f.state {
            State::Added(a) => Some(a),
            _ => None,
        });
        let totals: Vec<String> = done.map(|a| a.total.clone()).collect();
        if totals.is_empty() {
            return page.child(self.drop_el("Nothing was added", "Choose other files", &c, cx));
        }
        // Each file says what it did to the total, and those that did nothing say the same.
        let mut said: Vec<String> = totals.into_iter().filter(|t| !t.is_empty()).collect();
        said.dedup();
        let more = pane::button("fn-statement-more", "Add more files", cx, |f, _, cx| {
            f.statement = Statement::default();
            cx.notify();
        });
        let close = pane::button("fn-statement-done", "Done", cx, |f, _, cx| {
            f.open_page(Some("accounts"), cx)
        })
        .primary();
        page.children(said.into_iter().map(|t| note(t, &c)))
            .child(div().flex().justify_end().gap(tokens::SPACE_8).child(more).child(close))
    }

    fn drop_el(&self, text: &'static str, choose: &'static str, c: &Colors, cx: &mut Context<Self>) -> Div {
        let over = c.background_row_hover;
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(tokens::SPACE_12)
            .h(DROP_H)
            .rounded(tokens::R_CARD)
            .border_1()
            .border_dashed()
            .border_color(c.border_strong)
            .text_size(tokens::TEXT_SMALL)
            .text_color(c.fg_muted)
            .drag_over::<ExternalPaths>(move |d, _, _, _| d.bg(over))
            .on_drop(cx.listener(|f, files: &ExternalPaths, _, cx| f.take_statements(files.paths().to_vec(), cx)))
            .child(text)
            .child(pane::button("fn-statement-choose", choose, cx, |f, _, cx| f.pick_statements(cx)).primary())
    }
}

fn step(name: &str, text: &str, color: Hsla, button: Option<tilework_gpui::Button>, c: &Colors) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_12)
        .min_h(tokens::H_ROW_TWO)
        .px(kit::ROW_PAD)
        .py(tokens::SPACE_8)
        .text_size(tokens::TEXT_SMALL)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.fg_strong)
                        .child(name.to_owned()),
                )
                .children((!text.is_empty()).then(|| {
                    div()
                        .text_size(tokens::TEXT_META)
                        .text_color(color)
                        .child(text.to_owned())
                })),
        )
        .children(button)
        .into_any_element()
}
