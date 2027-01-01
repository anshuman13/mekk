// The inline and split diff views: one row per line in a virtual list, coloured as code and wrapped when Settings says so,
// removed lines tinted red and added ones green. Unchanged lines away from a change fold behind one line, which opens them.
use std::cell::{Cell as Held, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::Rope;
use gpui_kit::component::highlighter::{HighlightTheme, SyntaxHighlighter};

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::pick::{Picks, Said, Spot, TAB, spaced};
use super::rules::{
    Cell, InlineRow, Line, Mark, acting_rows, folded, inline_changed, inline_rows, patch_rows, split_changed,
    split_rows,
};
use crate::settings::prefs::{Prefs, code_size};
use crate::theme::{Colors, Theme, kit, tokens};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DiffMode {
    Inline,
    Split,
}

impl DiffMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Split => "split",
        }
    }
}

const ROW_H: Pixels = tokens::LINE_BODY;
const NUM_W: Pixels = px(44.);
// Of the lines a session explains: how much the others show, the rows above them, and how many still have the note under them.
const DIMMED: f32 = 0.5;
const ABOVE: usize = 3;
const NOTE_UNDER: usize = 20;
// A file that takes longer to read as code shows without colours.
const PARSE_MAX: Duration = Duration::from_millis(150);

// One side of the diff as code, for the colours of its lines.
pub(super) struct Code {
    parsed: SyntaxHighlighter,
    starts: Vec<usize>,
}

impl Code {
    pub(super) fn new(text: &str, grammar: &str) -> Self {
        let mut parsed = SyntaxHighlighter::new(grammar);
        parsed.update(None, &Rope::from(text), Some(PARSE_MAX));
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Self { parsed, starts }
    }

    // Some lines of a file, each with its 1-based number.
    pub(super) fn of_lines<'a>(lines: impl Iterator<Item = (usize, &'a str)>, grammar: &str) -> Self {
        let (mut text, mut starts) = (String::new(), Vec::new());
        for (n, line) in lines {
            if starts.len() < n {
                starts.resize(n, 0);
            }
            starts[n - 1] = text.len();
            text.push_str(line);
            text.push('\n');
        }
        Self {
            starts,
            ..Self::new(&text, grammar)
        }
    }

    // The colours of the 1-based line `n`, by place in `text`, which is that line.
    fn colours(&self, n: usize, text: &str, theme: &HighlightTheme) -> Vec<(Range<usize>, HighlightStyle)> {
        let Some(&start) = n.checked_sub(1).and_then(|i| self.starts.get(i)) else {
            return Vec::new();
        };
        let end = start + text.len();
        self.parsed
            .styles(&(start..end), theme)
            .into_iter()
            .map(|(r, style)| (r.start.max(start) - start..r.end.clamp(start, end) - start, style))
            .filter(|(r, _)| r.start < r.end)
            .collect()
    }
}

// What a row needs to draw itself.
pub(super) struct Ink {
    pub c: Colors,
    pub theme: Arc<HighlightTheme>,
    pub old: Rc<Code>,
    pub new: Rc<Code>,
    pub wrap: bool,
}

pub(super) fn tint(mark: Mark, c: &Colors) -> Option<Hsla> {
    match mark {
        Mark::Same => None,
        Mark::Del => Some(c.err.opacity(0.16)),
        Mark::Add => Some(c.ok.opacity(0.16)),
    }
}

fn num(n: Option<usize>, c: &Colors) -> Div {
    div()
        .flex_none()
        .w(NUM_W)
        .pr(tokens::SPACE_8)
        .flex()
        .justify_end()
        .text_color(c.fg_muted)
        .child(n.map(|n| n.to_string()).unwrap_or_default())
}

// With a `spot` the text can be selected.
pub(super) fn line(text: &str, n: usize, code: &Code, ink: &Ink, spot: Option<Spot>) -> Div {
    let (theme, wrap) = (&ink.theme, ink.wrap);
    let colours = code
        .colours(n, text, theme)
        .into_iter()
        .map(|(r, style)| (spaced(text, r.start)..spaced(text, r.end), style));
    let shown = StyledText::new(text.replace('\t', TAB)).with_highlights(colours);
    let line = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .when(!wrap, |d| d.whitespace_nowrap());
    match spot {
        Some(spot) => spot.hold(line, shown, text, &ink.c),
        None => line.child(shown),
    }
}

pub(super) fn row(c: &Colors) -> Div {
    div()
        .flex()
        .w_full()
        .min_h(ROW_H)
        .line_height(ROW_H)
        .items_start()
        .font_family(tokens::FONT_CODE)
        .text_size(code_size())
        .text_color(c.fg)
}

fn inline_row(r: &InlineRow, numbered: bool, ink: &Ink, spot: Option<Spot>) -> Div {
    let c = &ink.c;
    let (n, code) = match r.mark {
        Mark::Del => (r.old, &ink.old),
        _ => (r.new, &ink.new),
    };
    let sign = match r.mark {
        Mark::Same => " ",
        Mark::Del => "-",
        Mark::Add => "+",
    };
    row(c)
        .when_some(tint(r.mark, c), |d, bg| d.bg(bg))
        .when(numbered, |d| d.child(num(n, c)))
        .child(div().flex_none().w(tokens::ICON_ROW).text_color(c.fg_muted).child(sign))
        .child(line(&r.text, n.unwrap_or(0), code, ink, spot))
}

fn half(cell: &Cell, mark: Mark, ink: &Ink, spot: Spot) -> Div {
    let c = &ink.c;
    let code = if mark == Mark::Del { &ink.old } else { &ink.new };
    let changed = cell.as_ref().is_some_and(|(_, _, ch)| *ch);
    div()
        .flex()
        .flex_none()
        .w_1_2()
        .overflow_hidden()
        .items_start()
        .when(changed, |d| d.when_some(tint(mark, c), |d, bg| d.bg(bg)))
        .when(cell.is_none(), |d| d.bg(c.surf_panel))
        .child(num(cell.as_ref().map(|(n, _, _)| *n), c))
        .children(cell.as_ref().map(|(n, t, _)| line(t, *n, code, ink, Some(spot))))
}

fn split_row((l, r): &(Cell, Cell), ink: &Ink, spot: Spot) -> Div {
    let right = Spot {
        side: 1,
        ..spot.clone()
    };
    row(&ink.c)
        .items_stretch()
        .child(half(l, Mark::Del, ink, spot))
        .child(half(r, Mark::Add, ink, right).border_l_1().border_color(ink.c.border))
}

type Open = Rc<RefCell<HashSet<usize>>>;

fn unchanged(hidden: &Range<usize>) -> String {
    format!("{} unchanged lines", hidden.len())
}

// The line unchanged rows are folded behind; a click shows them.
fn fold_row(hidden: &Range<usize>, open: &Open, c: &Colors) -> AnyElement {
    let (open, at) = (open.clone(), hidden.start);
    let fg = c.fg;
    div()
        .id(("diff-fold", at))
        .flex()
        .w_full()
        .h(ROW_H)
        .items_center()
        .gap(tokens::SPACE_8)
        .pl(NUM_W - tokens::SPACE_24)
        .bg(c.card)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .cursor_pointer()
        .hover(move |d| d.text_color(fg))
        .child(kit::icon("unfold", tokens::ICON, c.fg_muted))
        .child(unchanged(hidden))
        .on_click(move |_, window, _| {
            open.borrow_mut().insert(at);
            window.refresh();
        })
        .into_any_element()
}

// An accent bar at the left edge of a row in the block the actions take.
fn marked(row: Div, on: bool, c: &Colors) -> AnyElement {
    row.relative()
        .when(on, |d| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .h_full()
                    .w(tokens::SPACE_4)
                    .bg(c.accent),
            )
        })
        .into_any_element()
}

#[derive(Clone)]
enum Rows {
    Inline(Rc<Vec<InlineRow>>),
    Split(Rc<Vec<(Cell, Cell)>>),
}

impl Rows {
    // The text of a line, for a copy.
    fn said(&self, line: &Line) -> Said {
        let Line::Row(i) = line else { return [None, None] };
        let text = |cell: &Cell| cell.as_ref().map(|(_, t, _)| t.clone().into());
        match self {
            Self::Inline(rows) => [Some(rows[*i].text.clone().into()), None],
            Self::Split(rows) => [text(&rows[*i].0), text(&rows[*i].1)],
        }
    }

    fn lines(&self, open: &Open, told: Option<&Range<usize>>) -> Vec<Line> {
        let open = open.borrow();
        match self {
            // A file without changes has nothing folded, and what is told about never is.
            Self::Inline(rows) if let Some(told) = told.filter(|_| rows.iter().any(inline_changed)) => {
                let kept = |r: &InlineRow| inline_changed(r) || r.new.is_some_and(|n| told.contains(&n));
                folded(rows, kept, |at| open.contains(&at))
            }
            Self::Inline(rows) => folded(rows, inline_changed, |at| open.contains(&at)),
            Self::Split(rows) => folded(rows, split_changed, |at| open.contains(&at)),
        }
    }
}

struct Shown {
    original: String,
    content: String,
    grammar: String,
    mode: DiffMode,
    look: (bool, Pixels),
    rows: Rows,
    old: Rc<Code>,
    new: Rc<Code>,
}

// A diff view's scroll place, its rows and the folds you opened, kept between frames: a long file takes many
// milliseconds to compare.
// What stays on screen of the page before.
const KEPT: Pixels = px(48.);

pub struct DiffPane {
    shown: RefCell<Option<Shown>>,
    // The lines of the new side that are told about, and whether the view stood at them.
    told: Option<Range<usize>>,
    begun: Held<bool>,
    open: Open,
    list: ListState,
    picks: Picks,
}

impl Default for DiffPane {
    fn default() -> Self {
        Self {
            shown: RefCell::default(),
            told: None,
            begun: Held::default(),
            open: Open::default(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            picks: Picks::default(),
        }
    }
}

impl DiffPane {
    // Begins at the lines `from` to `to` of the new side, which stand out from the rest.
    pub fn told(from: usize, to: usize) -> Self {
        Self {
            told: Some(from..to + 1),
            ..Self::default()
        }
    }

    // Reads the two sides again when they changed. Another file starts at its first change with its folds closed.
    fn read(&self, original: &str, content: &str, grammar: &str, mode: DiffMode, look: (bool, Pixels)) {
        let mut shown = self.shown.borrow_mut();
        let same = shown
            .as_ref()
            .is_some_and(|s| s.original == original && s.grammar == grammar);
        if same
            && shown
                .as_ref()
                .is_some_and(|s| s.mode == mode && s.look == look && s.content == content)
        {
            return;
        }
        if !same || shown.as_ref().is_some_and(|s| s.mode != mode) {
            self.open.borrow_mut().clear();
            self.list.scroll_to(ListOffset::default());
        }
        let rows = match mode {
            DiffMode::Inline => Rows::Inline(Rc::new(inline_rows(original, content))),
            DiffMode::Split => Rows::Split(Rc::new(split_rows(original, content))),
        };
        let kept = shown.take().filter(|_| same);
        let old = kept
            .as_ref()
            .map_or_else(|| Rc::new(Code::new(original, grammar)), |s| s.old.clone());
        let new = kept
            .filter(|s| s.content == content)
            .map_or_else(|| Rc::new(Code::new(content, grammar)), |s| s.new);
        *shown = Some(Shown {
            original: original.to_owned(),
            content: content.to_owned(),
            grammar: grammar.to_owned(),
            mode,
            look,
            rows,
            old,
            new,
        });
        self.lay_out(0);
    }

    // Measures the rows again and keeps the scroll place.
    fn lay_out(&self, count: usize) {
        let top = self.list.logical_scroll_top();
        self.list.reset(count);
        self.list.scroll_to(top);
    }

    // Scrolls a page down or up; false when it already stood at that end.
    pub fn page(&self, down: bool) -> bool {
        let before = self.list.logical_scroll_top();
        let page = (self.list.viewport_bounds().size.height - KEPT).max(KEPT);
        self.list.scroll_by(if down { page } else { -page });
        let after = self.list.logical_scroll_top();
        (after.item_ix, after.offset_in_item) != (before.item_ix, before.offset_in_item)
    }

    // Scrolls to a row, with a few lines above it.
    pub fn show(&self, row: usize) {
        let shown = self.shown.borrow();
        let Some(s) = &*shown else { return };
        let at = s.rows.lines(&self.open, None).iter().position(|l| *l == Line::Row(row));
        self.list.scroll_to(ListOffset {
            item_ix: at.unwrap_or(row).saturating_sub(3),
            offset_in_item: px(0.),
        });
    }
}

// A part of a file, or a new one, for a request: its lines wrapped and without numbers, since where they stand is not known.
pub struct Snippet {
    rows: Vec<InlineRow>,
    old: Rc<Code>,
    new: Rc<Code>,
}

impl Snippet {
    // Without a change when both sides are the same.
    pub fn new(original: &str, content: &str, grammar: &str) -> Self {
        Self {
            rows: inline_rows(original, content),
            old: Rc::new(Code::new(original, grammar)),
            new: Rc::new(Code::new(content, grammar)),
        }
    }

    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    // The lines gained and lost.
    pub fn counts(&self) -> (usize, usize) {
        let of = |mark| self.rows.iter().filter(|r| r.mark == mark).count();
        (of(Mark::Add), of(Mark::Del))
    }

    pub fn row(&self, ix: usize, cx: &App) -> Div {
        let ink = Ink {
            c: Theme::of(cx).c,
            theme: gpui_kit::component::Theme::global(cx).highlight_theme.clone(),
            old: self.old.clone(),
            new: self.new.clone(),
            wrap: true,
        };
        inline_row(&self.rows[ix], false, &ink, None)
    }

    pub fn draw(&self, cx: &App) -> Div {
        div().w_full().children((0..self.rows()).map(|ix| self.row(ix, cx)))
    }
}

// One file of a pull request: the lines of its patch, wrapped and with their numbers. The page draws them one at a time.
pub struct Patch {
    rows: Vec<Option<InlineRow>>,
    old: Rc<Code>,
    new: Rc<Code>,
}

impl Patch {
    pub fn new(patch: &str, grammar: &str) -> Self {
        let rows = patch_rows(patch);
        let side = |of: fn(&InlineRow) -> Option<usize>| {
            let lines = rows.iter().flatten().filter_map(|r| Some((of(r)?, r.text.as_str())));
            Rc::new(Code::of_lines(lines, grammar))
        };
        let (old, new) = (side(|r| r.old), side(|r| r.new));
        Self { rows, old, new }
    }

    // None stands between two parts of the file.
    pub fn rows(&self) -> &[Option<InlineRow>] {
        &self.rows
    }

    pub fn row(&self, ix: usize, cx: &App) -> Div {
        let c = Theme::of(cx).c;
        let ink = Ink {
            c,
            theme: gpui_kit::component::Theme::global(cx).highlight_theme.clone(),
            old: self.old.clone(),
            new: self.new.clone(),
            wrap: true,
        };
        match &self.rows[ix] {
            Some(r) => inline_row(r, true, &ink, None),
            None => div().my(tokens::SPACE_4).h(tokens::LINE).w_full().bg(c.border),
        }
    }
}

// The diff of `original` (left, old) against `content` (right, new), coloured by `grammar`. `acting` marks the block the
// actions take, given the row the last jump went to; None where the diff has no actions.
#[allow(clippy::too_many_arguments)]
pub fn diff_view(
    id: impl Into<ElementId>,
    original: &str,
    content: &str,
    grammar: &str,
    mode: DiffMode,
    pane: &DiffPane,
    acting: Option<Option<usize>>,
    cx: &App,
) -> AnyElement {
    draw(id, (original, content), grammar, mode, pane, acting, None, cx)
}

// Draws the note under the lines that are told about.
pub type Note = Rc<dyn Fn(&mut App) -> AnyElement>;

// The rows of the lines `told`, with what was removed right before the first when that is a change too.
fn told_rows(rows: &[InlineRow], told: &Range<usize>) -> Range<usize> {
    let is = |r: &InlineRow| r.new.is_some_and(|n| told.contains(&n));
    let (Some(first), Some(last)) = (rows.iter().position(is), rows.iter().rposition(is)) else {
        return 0..0;
    };
    let removed = rows[..first].iter().rev().take_while(|r| r.mark == Mark::Del).count();
    let from = if rows[first].mark == Mark::Add {
        first - removed
    } else {
        first
    };
    from..last + 1
}

// The diff in one column with the lines of `DiffPane::told` marked, the rest dimmed and `note` under them.
pub fn told_view(
    id: impl Into<ElementId>,
    (original, content): (&str, &str),
    grammar: &str,
    pane: &DiffPane,
    note: Note,
    cx: &App,
) -> AnyElement {
    let sides = (original, content);
    draw(id, sides, grammar, DiffMode::Inline, pane, None, Some(note), cx)
}

#[allow(clippy::too_many_arguments)]
fn draw(
    id: impl Into<ElementId>,
    (original, content): (&str, &str),
    grammar: &str,
    mode: DiffMode,
    pane: &DiffPane,
    acting: Option<Option<usize>>,
    note: Option<Note>,
    cx: &App,
) -> AnyElement {
    let c = Theme::of(cx).c;
    let wrap = Prefs::of(cx).word_wrap;
    pane.read(original, content, grammar, mode, (wrap, code_size()));
    let shown = pane.shown.borrow();
    let s = shown.as_ref().expect("the pane was just read");
    let ink = Ink {
        c,
        theme: gpui_kit::component::Theme::global(cx).highlight_theme.clone(),
        old: s.old.clone(),
        new: s.new.clone(),
        wrap,
    };
    let (rows, lines, open) = (
        s.rows.clone(),
        s.rows.lines(&pane.open, pane.told.as_ref()),
        pane.open.clone(),
    );
    let told = match (&rows, &pane.told) {
        (Rows::Inline(rows), Some(told)) => told_rows(rows, told),
        _ => 0..0,
    };
    let block = acting.map_or(0..0, |at| match &rows {
        Rows::Inline(rows) => acting_rows(rows, inline_changed, at),
        Rows::Split(rows) => acting_rows(rows, split_changed, at),
    });
    if pane.list.item_count() != lines.len() {
        pane.lay_out(lines.len());
        pane.picks.say(lines.iter().map(|l| rows.said(l)).collect());
    }
    if !told.is_empty() && !pane.begun.replace(true) {
        let at = lines.iter().position(|l| *l == Line::Row(told.start)).unwrap_or(0);
        pane.list.scroll_to(ListOffset {
            item_ix: at.saturating_sub(ABOVE),
            offset_in_item: px(0.),
        });
    }
    // Under many lines the note would be out of sight.
    let over = told.len() > NOTE_UNDER;
    let noted = if over { told.start } else { told.end.saturating_sub(1) };
    let picks = pane.picks.clone();
    let rows = list(pane.list.clone(), move |at, _, cx| match &lines[at] {
        Line::Fold(hidden) => fold_row(hidden, &open, &c),
        Line::Row(i) => {
            let spot = Spot {
                picks: picks.clone(),
                row: at,
                side: 0,
            };
            let row = match &rows {
                Rows::Inline(rows) => inline_row(&rows[*i], true, &ink, Some(spot)),
                Rows::Split(rows) => split_row(&rows[*i], &ink, spot),
            };
            let Some(note) = note.as_ref().filter(|_| !told.is_empty()) else {
                return marked(row, block.contains(i), &c);
            };
            let on = told.contains(i);
            let row = marked(row.when(!on, |d| d.opacity(DIMMED)), on, &c);
            if *i != noted {
                return row;
            }
            let note = note(cx);
            let (first, then) = if over { (note, row) } else { (row, note) };
            div().w_full().child(first).child(then).into_any_element()
        }
    })
    .size_full();
    let rows = pane.picks.over(rows, &pane.list);
    div().id(id).size_full().bg(c.surf_bg).child(rows).into_any_element()
}
