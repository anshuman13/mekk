// Selecting lines of a diff with the mouse and copying them. The rows are a virtual list, so a place is kept as its row, side
// and letter, and what is copied comes from the lines and not from what is drawn.
use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::{
    ElementExt, ScrollbarHandle, TextSelection, TextSelectionContentKey, TextSelectionHandle,
    TextSelectionRegistration, TextSelectionRun,
};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Colors;

// The tabs of a line as they show.
pub(super) const TAB: &str = "    ";
// How far the selection goes past a line whose end is in it, so an empty line shows it too.
const PAST: Pixels = px(5.);

// Where a place in `text` is once its tabs are spaces.
pub(super) fn spaced(text: &str, at: usize) -> usize {
    at + text.as_bytes()[..at].iter().filter(|b| **b == b'\t').count() * (TAB.len() - 1)
}

// The place in `text` of one in the text with spaces.
fn unspaced(text: &str, at: usize) -> usize {
    let ends = text.char_indices().map(|(i, ch)| i + ch.len_utf8());
    ends.take_while(|end| spaced(text, *end) <= at).last().unwrap_or(0)
}

// The text of a row at the left and at the right. A view in one column has it at the left.
pub(super) type Said = [Option<SharedString>; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    pub row: usize,
    pub at: usize,
}

const AT_BITS: u32 = 30;

fn key_of(place: Place, side: usize) -> u64 {
    let at = place.at.min((1 << AT_BITS) - 1);
    (place.row as u64) << (AT_BITS + 1) | (side as u64) << AT_BITS | at as u64
}

fn place_of(key: u64) -> (Place, usize) {
    let at = (key & ((1 << AT_BITS) - 1)) as usize;
    let row = (key >> (AT_BITS + 1)) as usize;
    (Place { row, at }, (key >> AT_BITS & 1) as usize)
}

// What is selected of a row between two places, None for a row outside them.
fn part(text: &str, row: usize, from: Place, to: Place) -> Option<Range<usize>> {
    if row < from.row || row > to.row {
        return None;
    }
    let start = if row == from.row { from.at } else { 0 };
    let end = if row == to.row { to.at } else { text.len() };
    text.get(start..end).map(|_| start..end)
}

// The lines between two places on one side. Rows without a line there, such as a fold, are left out.
pub(super) fn copied(said: &[Said], side: usize, from: Place, to: Place) -> String {
    let rows = said.iter().enumerate().take(to.row + 1).skip(from.row);
    let lines = rows.filter_map(|(i, row)| {
        let text = row[side].as_ref()?;
        part(text, i, from, to).map(|r| &text[r])
    });
    lines.collect::<Vec<_>>().join("\n")
}

// A line that is on screen.
struct Run {
    row: usize,
    side: usize,
    text: SharedString,
    layout: TextLayout,
    bounds: Bounds<Pixels>,
}

#[derive(Default)]
struct Kept {
    handle: OnceCell<(TextSelectionHandle, Subscription)>,
    said: RefCell<Vec<Said>>,
    // The lines are other ones since the selection was made.
    stale: Cell<bool>,
    runs: RefCell<Vec<Run>>,
    // From a point in the text to one in the window.
    shift: Cell<Point<Pixels>>,
}

impl Kept {
    fn key_at(&self, at: Point<Pixels>, side: Option<usize>) -> Option<u64> {
        let at = at + self.shift.get();
        let runs = self.runs.borrow();
        // A line ends where the next one begins, so the one that has the height comes first.
        let far = |r: &&Run| {
            let b = r.bounds;
            let off = at.y < b.top() || at.y >= b.bottom();
            let down = if off {
                f32::from((at.y - b.center().y).abs())
            } else {
                -1.
            };
            let along = f32::from((b.left() - at.x).max(at.x - b.right()).max(px(0.)));
            (down, along)
        };
        let of = runs.iter().filter(|r| side.is_none_or(|s| s == r.side));
        let run = of.min_by(|a, b| far(a).partial_cmp(&far(b)).unwrap_or(std::cmp::Ordering::Equal))?;
        let shown = run.layout.index_for_position(at).unwrap_or_else(|near| near);
        let at = unspaced(&run.text, shown);
        Some(key_of(Place { row: run.row, at }, run.side))
    }

    // Both ends of the selection in order, and its side.
    fn ends(&self, cx: &App) -> Option<(Place, Place, usize)> {
        let (handle, _) = self.handle.get()?;
        let snapshot = handle.snapshot(cx)?;
        let of = |end: gpui_kit::base::TextSelectionEndpoint| {
            let key = end
                .content_key()
                .filter(|_| end.entity_id() == Some(handle.entity_id()))?;
            Some(place_of(key.value()))
        };
        let ((a, side), (b, other)) = (of(snapshot.anchor())?, of(snapshot.cursor())?);
        (side == other && a != b).then(|| (a.min(b), a.max(b), side))
    }

    fn side(&self, cx: &App) -> Option<usize> {
        let (handle, _) = self.handle.get()?;
        let anchor = handle.snapshot(cx)?.anchor();
        let key = anchor
            .content_key()
            .filter(|_| anchor.entity_id() == Some(handle.entity_id()))?;
        Some(place_of(key.value()).1)
    }
}

// The selection of one diff view.
#[derive(Clone, Default)]
pub struct Picks(Rc<Kept>);

impl Picks {
    // The lines that show now. The selection goes away when they are other ones.
    pub(super) fn say(&self, said: Vec<Said>) {
        let mut before = self.0.said.borrow_mut();
        if *before != said {
            self.0.stale.set(true);
            *before = said;
        }
    }

    fn handle(&self, window: &Window, cx: &mut App) -> TextSelectionHandle {
        if let Some((handle, _)) = self.0.handle.get() {
            return handle.clone();
        }
        let handle = TextSelectionHandle::new("", cx);
        let kept = Rc::downgrade(&self.0);
        handle.resolve_content_key_with(
            move |at, cx| {
                let kept = kept.upgrade()?;
                kept.key_at(at, kept.side(cx)).map(TextSelectionContentKey::new)
            },
            cx,
        );
        let kept = Rc::downgrade(&self.0);
        handle.copy_with(
            move |cx| {
                let Some(kept) = kept.upgrade() else {
                    return String::new();
                };
                let ends = kept.ends(cx);
                ends.map_or_else(String::new, |(from, to, side)| {
                    copied(&kept.said.borrow(), side, from, to)
                })
            },
            cx,
        );
        let redraw = handle.refresh_window_on_change(window, cx);
        let _ = self.0.handle.set((handle.clone(), redraw));
        handle
    }

    // `rows`, the list of the lines, with a selection that stays inside it.
    pub fn over(&self, rows: impl IntoElement, list: &ListState) -> AnyElement {
        let (first, last, list) = (self.0.clone(), self.clone(), list.clone());
        let begin = canvas(
            move |_, window, cx| {
                first.runs.borrow_mut().clear();
                if first.stale.take() && first.handle.get().is_some_and(|(h, _)| h.snapshot(cx).is_some()) {
                    TextSelection::clear(window, cx);
                }
            },
            |_, _, _, _| {},
        );
        let end = canvas(
            move |bounds, window, cx| {
                let handle = last.handle(window, cx);
                let scrolled = ScrollbarHandle::offset(&list);
                last.0.shift.set(bounds.origin + scrolled);
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                let texts = last.0.runs.borrow().iter().map(|r| r.bounds).collect();
                let here = TextSelectionRegistration::new(hitbox, bounds)
                    .with_scroll_offset(scrolled)
                    .with_text_bounds(texts)
                    .with_rendered_element(&handle, window, cx);
                handle.register(here, window, cx);
                // A double click finds its word in these.
                let runs = last.0.runs.borrow();
                let runs = runs.iter().map(|r| {
                    let order = key_of(Place { row: r.row, at: 0 }, r.side);
                    TextSelectionRun::new(r.text.replace('\t', TAB), r.layout.clone(), r.bounds)
                        .with_document_order(order)
                });
                handle.update_runs(&runs.collect::<Vec<_>>(), cx);
            },
            |_, _, _, _| {},
        );
        let inside = div()
            .relative()
            .size_full()
            .child(begin.absolute().size_0())
            .child(rows)
            .child(end.absolute().inset_0());
        inside.contain_text_selection("diff-picks").into_any_element()
    }
}

// Where a line stands, so it can be selected.
#[derive(Clone)]
pub(super) struct Spot {
    pub picks: Picks,
    pub row: usize,
    pub side: usize,
}

impl Spot {
    // `line` with its text `shown`, under which the selection is painted.
    pub fn hold(self, line: Div, shown: StyledText, text: &str, c: &Colors) -> Div {
        let (layout, color) = (shown.layout().clone(), c.selection);
        let (drawn, kept, row, side) = (layout.clone(), self.picks.0.clone(), self.row, self.side);
        let text = SharedString::from(text.to_owned());
        let said = text.clone();
        let ground = canvas(
            |_, _, _| {},
            move |_, _, window, cx| {
                let Some((from, to, _)) = kept.ends(cx).filter(|e| e.2 == side) else {
                    return;
                };
                let Some(part) = part(&said, row, from, to) else { return };
                let past = if row < to.row { PAST } else { px(0.) };
                let part = spaced(&said, part.start)..spaced(&said, part.end);
                for b in grounds(&drawn, part, past) {
                    window.paint_quad(fill(b, color));
                }
            },
        );
        let kept = self.picks.0;
        line.relative()
            .cursor_text()
            .child(ground.absolute().inset_0())
            .child(shown)
            .on_prepaint(move |b, window, _| {
                let bounds = b.intersect(&window.content_mask().bounds);
                if bounds.size.height > px(0.) && bounds.size.width > px(0.) {
                    kept.runs.borrow_mut().push(Run {
                        row,
                        side,
                        text,
                        layout,
                        bounds,
                    });
                }
            })
    }
}

// The ground behind a part of a text, which can be wrapped.
fn grounds(layout: &TextLayout, part: Range<usize>, past: Pixels) -> Vec<Bounds<Pixels>> {
    let at = |i| layout.position_for_index(i);
    let (Some(start), Some(end)) = (at(part.start), at(part.end)) else {
        return vec![];
    };
    let (all, high) = (layout.bounds(), layout.line_height());
    let row = |left: Pixels, right: Pixels, top: Pixels, bottom: Pixels| {
        Bounds::from_corners(point(left, top), point(right, bottom))
    };
    if start.y == end.y {
        return vec![row(start.x, end.x + past, start.y, start.y + high)];
    }
    vec![
        row(start.x, all.right(), start.y, start.y + high),
        row(all.left(), all.right(), start.y + high, end.y),
        row(all.left(), end.x + past, end.y, end.y + high),
    ]
}

// ⌘C for text that is selected outside a field. The spaces before the first line stay, unlike in the kit's own copy.
pub fn copy_selected(window: &mut Window, cx: &mut App) -> bool {
    let text = TextSelection::selected_text(window, cx);
    if text.trim().is_empty() {
        return false;
    }
    cx.write_to_clipboard(ClipboardItem::new_string(text.trim_matches('\n').to_owned()));
    true
}
