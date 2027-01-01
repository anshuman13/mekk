// The files of a change under each other, each in a card: its name, the lines that changed with a few around them, and the
// unchanged ones behind a line that opens them. All the lines of all files are one virtual list, so a long change stays fast.
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::pick::{Picks, Said, Spot};
use super::rules::{Cell, InlineRow, Line, Mark, folded, inline_changed, inline_rows, patch_rows};
use super::sift::{Sift, Sifts};
use super::view::{Code, DiffMode, Ink, line, row, tint};
use crate::settings::prefs::Prefs;
use crate::theme::{Colors, Theme, file_icon, kit, tokens};
use crate::workspace::editor::{code_lang, grammar};

pub const HEAD_H: Pixels = px(36.);
const GAP_H: Pixels = tokens::H_CONTROL;
// Where the code starts, and where the numbers end.
const CODE_AT: Pixels = px(60.);
const NUMBER_W: Pixels = px(40.);
const BETWEEN: Pixels = tokens::SPACE_12;
// The lines over one that was jumped to.
const ABOVE: usize = 4;
// What stays on screen of the page before.
const KEPT: Pixels = px(48.);

// Unchanged lines that do not show.
#[derive(Clone, Debug, PartialEq)]
pub struct Gap {
    // The first of them in the new file, which is its name too.
    from: usize,
    count: usize,
    // What git calls the part of the file they are in.
    section: String,
    // They are at the end of the file, and nothing comes after them.
    last: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Line(usize),
    Gap(Gap),
}

pub struct FileDiff {
    pub path: String,
    pub add: usize,
    pub del: usize,
    // How many of its lines show, when it is too long for all.
    pub cut: Option<String>,
    rows: Vec<InlineRow>,
    // The lines a patch leaves out before the row of this place, with their first number in the old and the new file.
    holes: Vec<(usize, Gap)>,
    // The whole text is known, so the folds are worked out from the rows.
    whole: bool,
    open: HashSet<usize>,
    old: Rc<Code>,
    new: Rc<Code>,
}

fn grammar_of(path: &str) -> &'static str {
    grammar(code_lang(path))
}

// The words git puts after the numbers in a hunk's head.
fn sections(patch: &str) -> Vec<String> {
    let heads = patch.lines().filter(|l| l.starts_with("@@ "));
    heads
        .map(|l| l.splitn(3, "@@").nth(2).unwrap_or_default().trim().to_owned())
        .collect()
}

// The nearest line above that starts a part of the file, as git finds it.
fn section_above(rows: &[InlineRow], at: usize) -> String {
    let starts = |r: &&InlineRow| {
        r.mark != Mark::Del
            && r.text
                .starts_with(|ch: char| ch.is_alphabetic() || ch == '_' || ch == '$')
    };
    let text = rows[..at].iter().rev().find(starts).map(|r| r.text.trim_end());
    text.map(|t| t.trim_end_matches([' ', '{', '(']).to_owned())
        .unwrap_or_default()
}

fn count_marks(rows: &[InlineRow]) -> (usize, usize) {
    let n = |mark| rows.iter().filter(|r| r.mark == mark).count();
    (n(Mark::Add), n(Mark::Del))
}

impl FileDiff {
    // From the two texts, so every hidden line can be shown.
    pub fn of_texts(path: &str, old: &str, new: &str) -> Self {
        // The end of the last line is no line of its own.
        let (old, new) = (
            old.strip_suffix('\n').unwrap_or(old),
            new.strip_suffix('\n').unwrap_or(new),
        );
        let rows = inline_rows(old, new);
        let (add, del) = count_marks(&rows);
        let lang = grammar_of(path);
        Self {
            path: path.to_owned(),
            add,
            del,
            cut: None,
            rows,
            holes: vec![],
            whole: true,
            open: HashSet::new(),
            old: Rc::new(Code::new(old, lang)),
            new: Rc::new(Code::new(new, lang)),
        }
    }

    // From its patch. The lines it leaves out are read when somebody asks for them (`fill`).
    pub fn of_patch(path: &str, patch: &str, add: usize, del: usize) -> Self {
        let mut names = sections(patch).into_iter();
        let (mut rows, mut holes): (Vec<InlineRow>, Vec<(usize, Gap)>) = (vec![], vec![]);
        let mut next = 1;
        let mut starts = true;
        for r in patch_rows(patch) {
            let Some(r) = r else {
                starts = true;
                continue;
            };
            if std::mem::take(&mut starts) {
                // A part that begins with removed lines still says where the new file goes on.
                let section = names.next().unwrap_or_default();
                let at = r.new.or(r.old).unwrap_or(next);
                if at > next {
                    let gap = Gap {
                        from: next,
                        count: at - next,
                        section,
                        last: false,
                    };
                    holes.push((rows.len(), gap));
                }
            }
            if let Some(n) = r.new {
                next = n + 1;
            }
            rows.push(r);
        }
        let side = |of: fn(&InlineRow) -> Option<usize>| {
            let lines = rows.iter().filter_map(|r| Some((of(r)?, r.text.as_str())));
            Rc::new(Code::of_lines(lines, grammar_of(path)))
        };
        let (old, new) = (side(|r| r.old), side(|r| r.new));
        Self {
            path: path.to_owned(),
            add,
            del,
            cut: None,
            rows,
            holes,
            whole: false,
            open: HashSet::new(),
            old,
            new,
        }
    }

    // The hidden lines that were opened in an earlier text of the file.
    pub fn keep_open(&mut self, before: &Self) {
        self.open.clone_from(&before.open);
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn row(&self, i: usize) -> &InlineRow {
        &self.rows[i]
    }

    // Puts the lines in that the patch left out. The changed ones stay as the patch has them.
    pub fn fill(&mut self, text: &str) {
        if self.whole {
            return;
        }
        let lines: Vec<&str> = text.lines().collect();
        let (mut out, mut next, mut back) = (Vec::with_capacity(lines.len()), 1, 1);
        let same = |new: usize, old: usize| InlineRow {
            mark: Mark::Same,
            old: Some(old),
            new: Some(new),
            text: lines[new - 1].to_owned(),
        };
        for r in std::mem::take(&mut self.rows) {
            let ahead = match (r.new, r.old) {
                (Some(n), _) => n.saturating_sub(next),
                (None, Some(o)) => o.saturating_sub(back),
                _ => 0,
            };
            for _ in 0..ahead.min((lines.len() + 1).saturating_sub(next)) {
                out.push(same(next, back));
                (next, back) = (next + 1, back + 1);
            }
            next = r.new.map_or(next, |n| n + 1);
            back = r.old.map_or(back, |n| n + 1);
            out.push(r);
        }
        while next <= lines.len() {
            out.push(same(next, back));
            (next, back) = (next + 1, back + 1);
        }
        self.new = Rc::new(Code::new(text, grammar_of(&self.path)));
        let old = out.iter().filter_map(|r| Some((r.old?, r.text.as_str())));
        self.old = Rc::new(Code::of_lines(old, grammar_of(&self.path)));
        self.rows = out;
        self.holes.clear();
        self.whole = true;
    }

    // The pieces that show. A gap is one line until it is opened.
    fn pieces(&self) -> Vec<Piece> {
        if !self.whole {
            let mut holes = self.holes.iter().peekable();
            let mut out = Vec::with_capacity(self.rows.len() + self.holes.len());
            for i in 0..self.rows.len() {
                if let Some((_, gap)) = holes.next_if(|(at, _)| *at == i) {
                    out.push(Piece::Gap(gap.clone()));
                }
                out.push(Piece::Line(i));
            }
            return out;
        }
        let first = |rows: &Range<usize>| self.rows[rows.start].new.unwrap_or_default();
        let lines = folded(&self.rows, inline_changed, |at| {
            self.open.contains(&self.rows[at].new.unwrap_or_default())
        });
        let piece = |l| match l {
            Line::Row(i) => Piece::Line(i),
            Line::Fold(rows) => Piece::Gap(Gap {
                from: first(&rows),
                count: rows.len(),
                section: section_above(&self.rows, rows.end),
                last: rows.end == self.rows.len(),
            }),
        };
        lines.into_iter().map(piece).collect()
    }
}

// How the lines stand: beside each other or under each other, and whether a change in spaces alone counts.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Shape {
    pub split: bool,
    pub no_spaces: bool,
}

impl Shape {
    pub fn mode(self) -> DiffMode {
        if self.split { DiffMode::Split } else { DiffMode::Inline }
    }
}

// One row of the list. `Own` is what the page puts under a line or under the file.
#[derive(Clone, Debug, PartialEq)]
pub enum CardItem<X> {
    // What the page has over the files.
    Top,
    Head(usize),
    // The head of a file that is folded, which is all there is of it.
    Folded(usize),
    Line(usize, usize),
    // The rows of a removed and an added line beside each other.
    Pair(usize, Option<usize>, Option<usize>),
    Gap(usize, Gap),
    Own(usize, X),
    // A file without lines to show, such as a picture.
    Bare(usize),
    Cut(usize),
    End(usize),
}

impl<X> CardItem<X> {
    pub fn file(&self) -> usize {
        match self {
            Self::Top => 0,
            Self::Head(f)
            | Self::Folded(f)
            | Self::Line(f, _)
            | Self::Pair(f, ..)
            | Self::Gap(f, _)
            | Self::Own(f, _)
            | Self::Bare(f)
            | Self::Cut(f)
            | Self::End(f) => *f,
        }
    }
}

pub struct Cards<X> {
    pub files: Vec<FileDiff>,
    pub items: Vec<CardItem<X>>,
    pub list: ListState,
    pub shape: Shape,
    pub sift: Sift,
    // The file to show once the rows are laid out again.
    goes: Option<usize>,
    // The page has something of its own over the files.
    topped: bool,
    // By file, the lines that count as unchanged, as only their spaces are other ones.
    quiet: Vec<HashSet<usize>>,
    // Where its lines can be selected.
    picks: Option<Picks>,
}

impl<X> Default for Cards<X> {
    fn default() -> Self {
        Self {
            files: vec![],
            items: vec![],
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            shape: Shape::default(),
            sift: Sift::default(),
            goes: None,
            topped: false,
            quiet: vec![],
            picks: None,
        }
    }
}

// Pairs of removed and added lines that differ in spaces only, which then count as one unchanged line.
fn spaces_only(rows: &[InlineRow]) -> HashSet<usize> {
    let bare = |r: &InlineRow| r.text.split_whitespace().collect::<String>();
    let mut out = HashSet::new();
    let mut i = 0;
    while i < rows.len() {
        let dels = rows[i..].iter().take_while(|r| r.mark == Mark::Del).count();
        let adds = rows[i + dels..].iter().take_while(|r| r.mark == Mark::Add).count();
        for k in 0..dels.min(adds) {
            if bare(&rows[i + k]) == bare(&rows[i + dels + k]) {
                out.extend([i + k, i + dels + k]);
            }
        }
        i += (dels + adds).max(1);
    }
    out
}

impl<X: Clone + PartialEq> Cards<X> {
    // With a place over the files for what the page has there.
    pub fn topped() -> Self {
        Self {
            topped: true,
            ..Self::default()
        }
    }

    // With lines that can be selected and copied, once the list is drawn through `over`.
    pub fn picked(mut self) -> Self {
        self.picks = Some(Picks::default());
        self
    }

    pub fn over(&self, rows: impl IntoElement) -> AnyElement {
        match &self.picks {
            Some(picks) => picks.over(rows, &self.list),
            None => rows.into_any_element(),
        }
    }

    fn said(&self, item: &CardItem<X>) -> Said {
        let text = |f: usize, i: usize| Some(self.files[f].rows[i].text.clone().into());
        match item {
            CardItem::Line(f, i) => [text(*f, *i), None],
            CardItem::Pair(f, l, r) => [l.and_then(|i| text(*f, i)), r.and_then(|i| text(*f, i))],
            _ => [None, None],
        }
    }

    fn spot(&self, row: usize, side: usize) -> Option<Spot> {
        let picks = self.picks.clone()?;
        Some(Spot { picks, row, side })
    }

    pub fn set(&mut self, files: Vec<FileDiff>) {
        self.files = files;
        self.items.clear();
        self.list.reset(0);
    }

    // The rows again. `under` gives what stands under a line, and `after` what stands after the lines of a file.
    pub fn lay_out(&mut self, under: impl Fn(&FileDiff, &InlineRow) -> Vec<X>, after: impl Fn(&FileDiff) -> Vec<X>) {
        let no_spaces = self.shape.no_spaces;
        let quiet = |file: &FileDiff| {
            if no_spaces {
                spaces_only(&file.rows)
            } else {
                HashSet::new()
            }
        };
        self.quiet = self.files.iter().map(quiet).collect();
        let mut out = vec![];
        if self.topped {
            out.push(CardItem::Top);
        }
        for (f, file) in self.files.iter().enumerate() {
            if !self.sift.shows(&file.path) {
                continue;
            }
            if self.sift.folds(&file.path) {
                out.push(CardItem::Folded(f));
                continue;
            }
            out.push(CardItem::Head(f));
            let quiet = &self.quiet[f];
            let own = |rows: &[Option<usize>], out: &mut Vec<CardItem<X>>| {
                for i in rows.iter().flatten() {
                    out.extend(under(file, &file.rows[*i]).into_iter().map(|x| CardItem::Own(f, x)));
                }
            };
            let pieces = file.pieces();
            let mut at = 0;
            while at < pieces.len() {
                let i = match &pieces[at] {
                    Piece::Gap(gap) => {
                        out.push(CardItem::Gap(f, gap.clone()));
                        at += 1;
                        continue;
                    }
                    Piece::Line(i) => *i,
                };
                let is = |at: usize, mark: Mark| match pieces.get(at) {
                    Some(Piece::Line(i)) => file.rows[*i].mark == mark,
                    _ => false,
                };
                if !self.shape.split {
                    // The added one of the two says it.
                    if !(quiet.contains(&i) && file.rows[i].mark == Mark::Del) {
                        out.push(CardItem::Line(f, i));
                        own(&[Some(i)], &mut out);
                    }
                    at += 1;
                    continue;
                }
                let dels = (at..).take_while(|n| is(*n, Mark::Del)).count();
                let adds = (at + dels..).take_while(|n| is(*n, Mark::Add)).count();
                if dels + adds == 0 {
                    out.push(CardItem::Pair(f, Some(i), Some(i)));
                    own(&[Some(i)], &mut out);
                    at += 1;
                    continue;
                }
                for k in 0..dels.max(adds) {
                    let pair = [(k < dels).then_some(i + k), (k < adds).then_some(i + dels + k)];
                    out.push(CardItem::Pair(f, pair[0], pair[1]));
                    own(&pair, &mut out);
                }
                at += dels + adds;
            }
            if file.cut.is_some() {
                out.push(CardItem::Cut(f));
            } else if file.is_empty() {
                out.push(CardItem::Bare(f));
            }
            out.extend(after(file).into_iter().map(|x| CardItem::Own(f, x)));
            out.push(CardItem::End(f));
        }
        if out != self.items {
            let top = self.list.logical_scroll_top();
            self.list.reset(out.len());
            self.list.scroll_to(top);
            self.items = out;
        }
        if let Some(f) = self.goes.take() {
            self.show_file(f);
        }
        if let Some(picks) = &self.picks {
            picks.say(self.items.iter().map(|i| self.said(i)).collect());
        }
    }

    // Shows other files, or others folded, once it is laid out. What many files change for leaves the one at the top there.
    pub fn sift(&mut self, sifts: Sifts) {
        let one = matches!(sifts, Sifts::Hide(_) | Sifts::Fold(_));
        let top = matches!(
            self.items.get(self.list.logical_scroll_top().item_ix),
            None | Some(CardItem::Top)
        );
        self.goes = (!one && !top).then(|| self.at());
        self.sift.take(sifts);
    }

    pub fn paths(&self) -> Vec<String> {
        self.files.iter().map(|f| f.path.clone()).collect()
    }

    pub fn first(&self) -> Option<usize> {
        self.files.iter().position(|f| self.sift.shows(&f.path))
    }

    // The next file that shows after `f`, or the one before.
    pub fn beside(&self, f: usize, by: isize) -> Option<usize> {
        let shows = |f: &usize| self.sift.shows(&self.files[*f].path);
        if by > 0 {
            (f + 1..self.files.len()).find(shows)
        } else {
            (0..f.min(self.files.len())).rev().find(shows)
        }
    }

    pub fn open_gap(&mut self, f: usize, gap: &Gap) {
        self.files[f].open.insert(gap.from);
    }

    // The gap can be opened without reading the file first.
    pub fn is_whole(&self, f: usize) -> bool {
        self.files[f].whole
    }

    pub fn show_file(&self, f: usize) {
        let is = |i: &CardItem<X>| *i == CardItem::Head(f) || *i == CardItem::Folded(f);
        let at = self.items.iter().position(is);
        self.list.scroll_to(ListOffset {
            item_ix: at.unwrap_or_default(),
            offset_in_item: px(0.),
        });
    }

    // Shows a line with a few above it.
    pub fn show_line(&self, f: usize, is: impl Fn(&InlineRow) -> bool) {
        let at = self.items.iter().position(|item| match item {
            CardItem::Line(of, i) => *of == f && is(&self.files[f].rows[*i]),
            CardItem::Pair(of, l, r) => *of == f && [l, r].into_iter().flatten().any(|i| is(&self.files[f].rows[*i])),
            _ => false,
        });
        match at {
            Some(at) => self.list.scroll_to(ListOffset {
                item_ix: at.saturating_sub(ABOVE),
                offset_in_item: px(0.),
            }),
            None => self.show_file(f),
        }
    }

    // To the first line of the next change, or of the one before.
    pub fn step_change(&self, down: bool) {
        let changed = |at: usize| match self.items.get(at) {
            Some(CardItem::Line(f, i)) => inline_changed(&self.files[*f].rows[*i]),
            Some(CardItem::Pair(f, l, r)) => [l, r]
                .into_iter()
                .flatten()
                .any(|i| inline_changed(&self.files[*f].rows[*i])),
            _ => false,
        };
        // The change that was jumped to stands a few lines under the top.
        let from = self.list.logical_scroll_top().item_ix + ABOVE;
        let starts = |at: &usize| changed(*at) && !changed(at.wrapping_sub(1));
        let to = if down {
            (from + 1..self.items.len()).find(starts)
        } else {
            (0..from).rev().find(starts)
        };
        if let Some(to) = to {
            self.list.scroll_to(ListOffset {
                item_ix: to.saturating_sub(ABOVE),
                offset_in_item: px(0.),
            });
        }
    }

    // The file at the top of what shows.
    pub fn at(&self) -> usize {
        let top = self.list.logical_scroll_top().item_ix;
        self.items.get(top).map_or(0, CardItem::file)
    }

    pub fn page(&self, down: bool) -> bool {
        let before = self.list.logical_scroll_top();
        let page = (self.list.viewport_bounds().size.height - KEPT).max(KEPT);
        self.list.scroll_by(if down { page } else { -page });
        let after = self.list.logical_scroll_top();
        (after.item_ix, after.offset_in_item) != (before.item_ix, before.offset_in_item)
    }

    // The files whose last line is on screen or was scrolled past.
    pub fn ended(&self) -> Vec<usize> {
        let view = self.list.viewport_bounds();
        if view.size.height <= px(0.) {
            return vec![];
        }
        let top = self.list.logical_scroll_top().item_ix;
        let ends = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i, CardItem::End(_)));
        ends.filter(|(at, _)| match self.list.bounds_for_item(*at) {
            Some(b) => b.size.height > px(0.) && b.top() <= view.bottom() + px(1.),
            None => *at < top,
        })
        .map(|(_, i)| i.file())
        .collect()
    }
}

fn num(n: Option<usize>, mark: Mark, c: &Colors) -> Div {
    div()
        .flex_none()
        .w(NUMBER_W)
        .flex()
        .justify_end()
        .text_color(match mark {
            Mark::Same => c.fg_muted.opacity(0.6),
            Mark::Add => c.ok,
            Mark::Del => c.err,
        })
        .child(n.map(|n| n.to_string()).unwrap_or_default())
}

// A thin bar in the colour of the change, at the left edge.
fn edge(mark: Mark, c: &Colors) -> Option<Div> {
    let color = match mark {
        Mark::Same => return None,
        Mark::Add => c.ok,
        Mark::Del => c.err,
    };
    Some(div().absolute().left_0().top_0().h_full().w(tokens::LINE).bg(color))
}

impl<X: Clone + PartialEq> Cards<X> {
    fn ink(&self, f: usize, cx: &App) -> Ink {
        Ink {
            c: Theme::of(cx).c,
            theme: gpui_kit::component::Theme::global(cx).highlight_theme.clone(),
            old: self.files[f].old.clone(),
            new: self.files[f].new.clone(),
            wrap: Prefs::of(cx).word_wrap,
        }
    }

    fn is_quiet(&self, f: usize, i: usize) -> bool {
        self.quiet.get(f).is_some_and(|q| q.contains(&i))
    }

    // One line of code with its number, as the item `at` of the list.
    pub fn line(&self, at: usize, f: usize, i: usize, cx: &App) -> Div {
        let ink = self.ink(f, cx);
        let r = &self.files[f].rows[i];
        let spot = self.spot(at, 0);
        if self.is_quiet(f, i) {
            return code_line(Mark::Same, r.new, &r.text, &ink, spot);
        }
        code_line(
            r.mark,
            if r.mark == Mark::Del { r.old } else { r.new },
            &r.text,
            &ink,
            spot,
        )
    }

    fn half(&self, at: usize, f: usize, i: Option<usize>, side: Mark, ink: &Ink) -> Div {
        let cell: Cell = i.map(|i| {
            let r = &self.files[f].rows[i];
            let n = if side == Mark::Del { r.old } else { r.new };
            let changed = r.mark != Mark::Same && !self.is_quiet(f, i);
            (n.unwrap_or_default(), r.text.clone(), changed)
        });
        let half = div().flex().flex_none().w_1_2().overflow_hidden();
        match cell {
            Some((n, text, changed)) => {
                let mark = if changed { side } else { Mark::Same };
                half.child(code_line_on(
                    side,
                    mark,
                    Some(n),
                    &text,
                    ink,
                    self.spot(at, usize::from(side == Mark::Add)),
                ))
            }
            None => half.bg(ink.c.background_hover),
        }
    }

    pub fn pair(&self, at: usize, f: usize, l: Option<usize>, r: Option<usize>, cx: &App) -> Div {
        let ink = self.ink(f, cx);
        row(&ink.c)
            .items_stretch()
            .child(self.half(at, f, l, Mark::Del, &ink))
            .child(
                self.half(at, f, r, Mark::Add, &ink)
                    .border_l_1()
                    .border_color(ink.c.border),
            )
    }
}

fn code_line(mark: Mark, n: Option<usize>, text: &str, ink: &Ink, spot: Option<Spot>) -> Div {
    let side = if mark == Mark::Del { Mark::Del } else { Mark::Add };
    code_line_on(side, mark, n, text, ink, spot)
}

fn code_line_on(side: Mark, mark: Mark, n: Option<usize>, text: &str, ink: &Ink, spot: Option<Spot>) -> Div {
    let code = if side == Mark::Del { &ink.old } else { &ink.new };
    let air = CODE_AT - NUMBER_W;
    row(&ink.c)
        .relative()
        .when_some(tint(mark, &ink.c), |d, bg| d.bg(bg))
        .child(num(n, mark, &ink.c))
        .child(div().flex_none().w(air))
        .child(line(text, n.unwrap_or_default(), code, ink, spot))
        .pr(tokens::SPACE_12)
        .children(edge(mark, &ink.c))
}

// The head of a card: the name, the folder and the lines gained and lost, with what the page adds at its end.
pub fn card_head(path: &str, add: usize, del: usize, c: &Colors) -> Div {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let folder = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    div()
        .flex()
        .items_center()
        .h(HEAD_H)
        .pl(tokens::SPACE_16)
        .pr(tokens::SPACE_8)
        .gap(tokens::SPACE_6)
        .rounded_t(tokens::R_CONTROL)
        .bg(c.surf_card)
        .text_size(tokens::TEXT_META)
        .child(file_icon::icon(name, false, false))
        .child(
            div()
                .flex_none()
                .max_w(relative(0.5))
                .pl(tokens::SPACE_4)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(kit::cut(name.to_owned())),
        )
        .child(div().flex_1().min_w_0().text_color(c.fg_muted).child(kit::cut(folder)))
        .child(counts(add, del, c))
}

// "+4 −1" in the two colours. Without a change on a side that side is left out.
pub fn counts(add: usize, del: usize, c: &Colors) -> Div {
    let part = |n: usize, sign: &str, color: Hsla| (n > 0).then(|| div().text_color(color).child(format!("{sign}{n}")));
    div()
        .flex()
        .flex_none()
        .gap(tokens::SPACE_4)
        .font_weight(FontWeight::MEDIUM)
        .children(part(add, "+", c.ok))
        .children(part(del, "−", c.err))
}

// The line that stands for the unchanged ones, which a press shows.
pub fn gap_el(id: impl Into<ElementId>, gap: &Gap, c: &Colors) -> Stateful<Div> {
    let mark = if gap.last { "fold-down" } else { "fold-up" };
    let fg = c.fg;
    let n = gap.count;
    let text = if n == 1 {
        "1 unchanged line".to_owned()
    } else {
        format!("{n} unchanged lines")
    };
    let icon = |size| kit::icon(mark, size, c.fg_muted).flex_none();
    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .h(GAP_H)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .cursor_pointer()
        .hover(move |d| d.text_color(fg))
        .child(
            div()
                .flex()
                .flex_none()
                .justify_end()
                .w(NUMBER_W)
                .child(icon(tokens::ICON)),
        )
        .child(div().flex_none().w(CODE_AT - NUMBER_W))
        .child(div().w(relative(0.4)).child(kit::cut(gap.section.clone())))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .gap(tokens::SPACE_8)
                .font_weight(FontWeight::MEDIUM)
                .child(icon(tokens::ICON))
                .child(text),
        )
}

// The frame around a row of a card: its sides, and the round ends at the first and the last one.
pub fn framed<X>(item: &CardItem<X>, inside: impl IntoElement, c: &Colors) -> AnyElement {
    let card = |d: Div| d.bg(c.background_lane_card).border_color(c.border_card).border_x_1();
    match item {
        CardItem::Top => inside.into_any_element(),
        CardItem::Head(_) => card(div())
            .border_y_1()
            .rounded_t(tokens::R_CONTROL)
            .overflow_hidden()
            .child(inside)
            .into_any_element(),
        CardItem::Folded(_) => div()
            .pb(BETWEEN)
            .child(
                card(div())
                    .border_y_1()
                    .rounded(tokens::R_CONTROL)
                    .overflow_hidden()
                    .child(inside),
            )
            .into_any_element(),
        CardItem::End(_) => div()
            .pb(BETWEEN)
            .child(card(div()).h(tokens::SPACE_4).border_b_1().rounded_b(tokens::R_CONTROL))
            .into_any_element(),
        _ => card(div()).child(inside).into_any_element(),
    }
}

// One line of a file that is no diff, such as one side of a conflict: `Add` has the colour of yours and `Del` that of the
// other side, which is no red.
pub fn code_text(path: &str, text: &str, n: usize, mark: Option<Mark>, cx: &App) -> Div {
    let c = Theme::of(cx).c;
    let code = Rc::new(Code::of_lines([(1, text)].into_iter(), grammar_of(path)));
    let ink = Ink {
        c,
        theme: gpui_kit::component::Theme::global(cx).highlight_theme.clone(),
        old: code.clone(),
        new: code,
        wrap: Prefs::of(cx).word_wrap,
    };
    let (ground, number) = match mark {
        None => (None, c.fg_muted.opacity(0.6)),
        Some(Mark::Del) => (Some(c.accent_soft), c.accent),
        Some(_) => (tint(Mark::Add, &c), c.ok),
    };
    row(&c)
        .relative()
        .when_some(ground, |d, bg| d.bg(bg))
        .child(
            div()
                .flex_none()
                .w(NUMBER_W)
                .flex()
                .justify_end()
                .text_color(number)
                .child(n.to_string()),
        )
        .child(div().flex_none().w(CODE_AT - NUMBER_W))
        .child(line(text, 1, &ink.new, &ink, None))
        .pr(tokens::SPACE_12)
        .children(mark.filter(|m| *m == Mark::Add).and_then(|m| edge(m, &c)))
}
