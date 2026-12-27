// Markets: a line per region with its best and worst index today, which opens its indexes, then currencies and rates, and
// folded the biggest companies (table or map), what moved and US sectors. All tables have the same columns. Each section names its own sync
// time only when it is over an hour from the page's.
mod detail;
pub(super) mod find;
mod watchlist;
pub mod world;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::finance::Finance;
use crate::finance::data::{WorldRow, WorldSection};
use crate::finance::rules::older_day;
use crate::finance::table::{self, Column, Sort, number, table};
use crate::finance::view::{
    fold_head, line, link, muted, named, nb, note, part, pct1, price, rows, section, show_more, tone, when,
};
use crate::theme::Colors;
use crate::theme::chart::{self, HeatTile};
use crate::theme::{Theme, kit, tokens};
use crate::time::{day_text, now_ms, parse};
use world::{
    best_and_worst, change_of, has_data, markets_as_of, movers, no_data_text, own_as_of, sector_rows, watch_mover_rows,
    world_failure,
};

// The columns of every table here: the name, one number of its own and the four changes. A narrow window has two of them.
const fn columns(name: Column, second: Column, sorts: bool) -> [Column; 6] {
    const W: Pixels = px(72.);
    [
        name,
        second,
        Column::new("Today", if sorts { "day" } else { "" }, W),
        Column::new("Month", if sorts { "m1" } else { "" }, W).wide_only(),
        Column::new("This year", if sorts { "ytd" } else { "" }, W),
        Column::new("Past year", if sorts { "y1" } else { "" }, W).wide_only(),
    ]
}

const LAST: Column = Column::new("Last", "", px(96.));
const MACRO: [Column; 6] = columns(Column::first("Name", ""), LAST, false);
const INDEXES: [Column; 6] = columns(Column::first("Name", ""), LAST, false);
const COMPANIES: [Column; 6] = columns(
    Column::first("Name", "name"),
    Column::new("Market value", "cap", px(96.)),
    true,
);
const PRICE: Column = Column::new("Last", "", px(112.));
const GAINERS: [Column; 6] = columns(Column::first("Up", ""), PRICE, false);
const LOSERS: [Column; 6] = columns(Column::first("Down", ""), PRICE, false);
const SECTORS: [Column; 6] = columns(Column::first("Name", ""), LAST, true);
// The best and the worst index of a region.
const SIDE_W: Pixels = px(230.);
// The order the server gives, for a table without headings that sort.
const AS_GIVEN: Sort = Sort::up("");

fn last_text(r: &WorldRow) -> String {
    match r.last {
        Some(l) if r.kind == "rate" => format!("{}%", nb(l, 2, 2)),
        l => price(l),
    }
}

fn cap_text(n: Option<f64>) -> Option<String> {
    match n {
        None => None,
        Some(n) if n >= 1e12 => Some(format!("${}T", nb(n / 1e12, 0, 2))),
        Some(n) => Some(format!("${}B", nb((n / 1e9).round(), 0, 0))),
    }
}

// The newest price of some rows.
fn newest<'a>(rows: impl IntoIterator<Item = &'a WorldRow>) -> Option<i64> {
    rows.into_iter().filter_map(price_at).max()
}

// When a row's price is from. Without a quote it is a stored close, with a day only.
fn price_at(r: &WorldRow) -> Option<i64> {
    let close = || parse(&format!("{}T12:00:00", r.day.as_ref()?));
    r.at.or_else(close)
}

// The day of a price older than the newest of its table.
fn own_day(r: &WorldRow, newest: Option<i64>) -> Option<String> {
    let now = now_ms();
    r.changes.day?;
    older_day(price_at(r), newest.unwrap_or(now), now)
}

fn heading_day(newest: Option<i64>) -> Option<String> {
    let now = now_ms();
    older_day(newest, now, now)
}

// A share's price with its currency.
fn share_price(r: &WorldRow) -> String {
    format!("{} {}", price(r.last), r.currency)
}

fn change(n: Option<f64>, c: &Colors) -> AnyElement {
    number(n.map_or("-".into(), pct1), tone(n, c), None)
}

fn no_data(rows: &[&WorldRow], c: &Colors) -> Option<Div> {
    (!rows.is_empty()).then(|| {
        let list: Vec<String> = rows
            .iter()
            .map(|r| {
                let why = no_data_text(&r.status, r.reason.as_deref());
                format!("{} ({})", r.name, why.trim_end_matches('.'))
            })
            .collect();
        note(format!("No data: {}", list.join(", ")), c).px(tokens::SPACE_8)
    })
}

impl Finance {
    // When a part is from, only when it is not as new as the page.
    fn own_time(as_of: Option<i64>, at: Option<i64>) -> Option<String> {
        match as_of {
            None => Some("Not synced yet".to_string()),
            Some(t) if own_as_of(Some(t), at) => Some(format!("From {}", when(t))),
            _ => None,
        }
    }

    // A part that folds, with `body` while it is open.
    fn folds(
        &self,
        id: &'static str,
        label: &str,
        time: Option<String>,
        body: impl FnOnce(&mut Context<Self>) -> Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = Theme::of(cx).c;
        let open = self.fold(id);
        let head = fold_head(SharedString::from(format!("fn-head-{id}")), label, time, open, &c)
            .on_click(cx.listener(move |f, _, _, cx| f.toggle(id, cx)));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_4)
            .child(head)
            .children(open.then(|| body(cx)))
    }

    fn opener(&self, el: impl Into<kit::Stop>, key: &str, cx: &mut Context<Self>) -> kit::Stop {
        let key = key.to_string();
        el.into()
            .cursor_pointer()
            .on_click(cx.listener(move |f, _, window, cx| f.open(key.clone(), window, cx)))
    }

    // A row of any table here: the name over `under`, the table's own number, then the changes.
    fn world_row(
        &self,
        r: &WorldRow,
        under: Option<String>,
        second: AnyElement,
        newest: Option<i64>,
        cx: &mut Context<Self>,
    ) -> table::Row {
        let c = Theme::of(cx).c;
        let name = if r.name.is_empty() { &r.symbol } else { &r.name };
        let frame = div().id(SharedString::from(format!("fn-world-{}", r.key)));
        let ch = &r.changes;
        table::Row {
            frame: self.opener(link(frame, &c, cx), &r.key, cx),
            cells: vec![
                named(name.clone(), under, &c).into_any_element(),
                second,
                number(
                    ch.day.map_or("-".into(), pct1),
                    tone(ch.day, &c),
                    own_day(r, newest).map(|day| format!("Price from {day}")),
                ),
                change(ch.m1, &c),
                change(ch.ytd, &c),
                change(ch.y1, &c),
            ],
        }
    }

    // The rows with a number in the server's order, and the others named under them.
    fn plain_table(
        &self,
        id: &'static str,
        columns: &'static [Column],
        rows: &[WorldRow],
        cx: &mut Context<Self>,
    ) -> table::Table {
        let c = Theme::of(cx).c;
        let (known, missing): (Vec<&WorldRow>, Vec<&WorldRow>) = rows.iter().partition(|r| has_data(r));
        let rows: Vec<WorldRow> = known.into_iter().cloned().collect();
        let (n, at) = (rows.len(), newest(&rows));
        let draw = move |f: &mut Self, i: usize, _: &mut Window, cx: &mut Context<Self>| {
            let (r, c) = (&rows[i], Theme::of(cx).c);
            // One without data of its own says whose number it shows.
            f.world_row(r, r.via.clone(), number(last_text(r), c.fg_strong, None), at, cx)
        };
        table(id, columns, AS_GIVEN, |_, _, _| {}, n, cx.processor(draw))
            .day(heading_day(at))
            .foot(no_data(&missing, &c))
    }

    fn macro_el(&self, s: &WorldSection, at: Option<i64>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let time = Self::own_time(s.as_of, at).map(|t| muted(t, &c).into_any_element());
        part(
            section("Currencies and rates", time, &c),
            self.plain_table("fn-macro", &MACRO, &s.rows, cx),
        )
    }

    // A line per region, and under the one that is open its indexes.
    fn regions_el(&self, regions: &[WorldSection], at: Option<i64>, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let shown: Vec<&WorldSection> = regions.iter().filter(|r| !r.rows.is_empty()).collect();
        if shown.is_empty() {
            return None;
        }
        let best = newest(shown.iter().flat_map(|r| &r.rows));
        let list: Vec<AnyElement> = shown
            .into_iter()
            .map(|r| {
                let open = (r.name == self.region()).then(|| {
                    let time = Self::own_time(r.as_of, at).map(|t| note(t, &c));
                    div()
                        .pl(tokens::SPACE_24)
                        .pr(tokens::SPACE_8)
                        .pb(tokens::SPACE_12)
                        .children(time)
                        .child(self.plain_table("fn-indexes", &INDEXES, &r.rows, cx))
                });
                let row = self.region_row(r, best, &c, cx);
                div().child(row).children(open).into_any_element()
            })
            .collect();
        let day = heading_day(best).map(|day| muted(format!("From {day}"), &c).into_any_element());
        Some(part(section("Indexes", day, &c), rows(list, &c)))
    }

    fn region_row(&self, s: &WorldSection, newest: Option<i64>, c: &Colors, cx: &mut Context<Self>) -> kit::Stop {
        let open = s.name == self.region();
        let side = |label: &'static str, r: Option<&WorldRow>| {
            let side = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens::SPACE_8)
                .w(SIDE_W)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted);
            let Some(r) = r else { return side.into_any_element() };
            let n = r.changes.day;
            let day = own_day(r, newest).map(|day| format!("Price from {day}"));
            side.child(label)
                .child(kit::cut(r.name.clone()).flex_1().text_color(c.fg))
                .child(number(n.map_or("-".into(), pct1), tone(n, c), day))
                .into_any_element()
        };
        let (best, worst) = best_and_worst(&s.rows);
        let region = s.name.clone();
        let row = line(SharedString::from(format!("fn-region-{region}")))
            .child(named(region.clone(), None, c))
            .child(side("Best", best))
            .child(side("Worst", worst))
            .child(kit::icon(
                if open { "chevron-down" } else { "chevron-right" },
                tokens::ICON,
                c.fg_muted,
            ));
        link(row, c, cx).on_click(cx.listener(move |f, _, _, cx| f.toggle_region(region.clone(), cx)))
    }

    fn heat_map(&self, sized: &[&WorldRow], cx: &mut Context<Self>) -> chart::HeatMap {
        let tiles = sized.iter().map(|r| {
            let name = if r.name.is_empty() { &r.symbol } else { &r.name };
            HeatTile::new(r.key.clone(), r.cap.unwrap_or(0.0), name.clone())
                .short(r.symbol.clone())
                .change(r.changes.day)
        });
        let page = cx.entity();
        chart::heat_map("fn-heat", "Biggest companies", tiles.collect())
            .on_open(move |key, window, cx| page.update(cx, |f, cx| f.open(key.to_string(), window, cx)))
    }

    fn companies_el(&self, s: &WorldSection, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let on_table = self.fold("table");
        let views = self.seg(
            "fn-companies-view",
            &[("table", "Table"), ("map", "Map")],
            if on_table { "table" } else { "map" },
            |f, v, cx| {
                if (v == "table") != f.fold("table") {
                    f.toggle("table", cx);
                }
            },
            cx,
        );
        let out = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(div().flex().child(views));
        if on_table {
            return out.child(self.companies_table(s, cx));
        }
        let sized: Vec<&WorldRow> = s.rows.iter().filter(|r| r.status == "ok" && r.cap.is_some()).collect();
        let not_sized = s.rows.len() - sized.len();
        if sized.is_empty() {
            return out.child(note("No market values yet", &c));
        }
        let missing = if not_sized > 0 {
            format!(" · {not_sized} not sized")
        } else {
            String::new()
        };
        let of = day_text(&s.shares_as_of, now_ms());
        out.child(self.heat_map(&sized, cx))
            .child(chart::heat_legend(&c))
            .child(note(format!("Size: shares outstanding as of {of}{missing}"), &c))
    }

    fn companies_table(&self, s: &WorldSection, cx: &mut Context<Self>) -> table::Table {
        let c = Theme::of(cx).c;
        let sort = self.company_sort;
        let (mut known, missing): (Vec<&WorldRow>, Vec<&WorldRow>) = s.rows.iter().partition(|r| has_data(r));
        known.sort_by(|a, b| match sort.by {
            "name" => sort.words(&a.name, &b.name),
            "cap" => sort.numbers(a.cap, b.cap),
            by => sort.numbers(change_of(a, by), change_of(b, by)),
        });
        let n = known.len();
        let at = newest(known.iter().copied());
        let shown = if self.all_companies { n } else { n.min(kit::FOLD) };
        let rows: Vec<WorldRow> = known.into_iter().take(shown).cloned().collect();
        let more = (shown < n).then(|| {
            show_more("fn-all-companies", format!("Show {} more", n - shown), &c, cx).on_click(cx.listener(
                |f, _, _, cx| {
                    f.all_companies = true;
                    cx.notify();
                },
            ))
        });
        let none = no_data(&missing, &c);
        let foot = (more.is_some() || none.is_some()).then(|| div().flex().flex_col().children(more).children(none));
        table(
            "fn-companies",
            &COMPANIES,
            sort,
            cx.processor(|f, sort: Sort, _, cx| {
                f.company_sort = sort;
                cx.notify();
            }),
            shown,
            cx.processor(move |f, i: usize, _, cx| f.company_row(&rows[i], at, cx)),
        )
        .day(heading_day(at))
        .foot(foot)
    }

    fn company_row(&self, r: &WorldRow, newest: Option<i64>, cx: &mut Context<Self>) -> table::Row {
        let c = Theme::of(cx).c;
        let cap = cap_text(r.cap).unwrap_or_else(|| "-".into());
        let cap = number(cap, c.fg_strong, Some(format!("Price {}", share_price(r))));
        self.world_row(r, Some(r.symbol.clone()), cap, newest, cx)
    }

    fn movers_table(
        &self,
        id: &'static str,
        columns: &'static [Column],
        rows: Vec<WorldRow>,
        cx: &mut Context<Self>,
    ) -> table::Table {
        let c = Theme::of(cx).c;
        let none = rows.is_empty().then(|| note("None", &c).px(tokens::SPACE_8));
        let at = newest(&rows);
        table(
            id,
            columns,
            AS_GIVEN,
            |_, _, _| {},
            rows.len(),
            cx.processor(move |f, i: usize, _, cx| {
                let (r, c) = (&rows[i], Theme::of(cx).c);
                let last = number(share_price(r), c.fg_strong, None);
                f.world_row(r, Some(r.symbol.clone()), last, at, cx)
            }),
        )
        .day(heading_day(at))
        .foot(none)
    }

    fn movers_el(&self, s: &WorldSection, cx: &mut Context<Self>) -> Div {
        let watch = self.market.data.as_ref().map(watch_mover_rows).unwrap_or_default();
        let (up, down) = movers(&s.rows, 5, &watch);
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(self.movers_table("fn-gainers", &GAINERS, up, cx))
            .child(self.movers_table("fn-losers", &LOSERS, down, cx))
    }

    fn sectors_el(&self, cx: &mut Context<Self>) -> Div {
        let sort = self.sector_sort;
        let mut rows = self
            .world
            .data
            .as_ref()
            .map(|w| sector_rows(w, sort.by))
            .unwrap_or_default();
        rows.sort_by(|a, b| sort.numbers(a.1, b.1));
        let at = newest(rows.iter().map(|r| &r.0));
        let list = table(
            "fn-sectors",
            &SECTORS,
            sort,
            cx.processor(|f, sort: Sort, _, cx| {
                f.sector_sort = sort;
                cx.notify();
            }),
            rows.len(),
            cx.processor(move |f, i: usize, _, cx| {
                let (r, c) = (&rows[i].0, Theme::of(cx).c);
                f.world_row(r, None, number(last_text(r), c.fg_strong, None), at, cx)
            }),
        )
        .day(heading_day(at));
        div().child(list)
    }

    pub(super) fn markets_el(&self, cx: &mut Context<Self>) -> Div {
        let Some(w) = self.world.data.clone() else {
            return match &self.world.error {
                Some(e) => self.failed(format!("Could not load markets: {e}"), cx),
                None => kit::loading_lines("fn-markets-loading", 8),
            };
        };
        let c = Theme::of(cx).c;
        let at = markets_as_of(&w);
        // The line about a failed sync has the time.
        let as_of = at
            .filter(|_| world_failure(&w, now_ms()).is_none())
            .map(|t| note(format!("Prices from {}", when(t)), &c));
        let time = Self::own_time(w.companies.as_of, at);
        let companies = self.folds(
            "companies",
            "Biggest companies",
            time.clone(),
            |cx| self.companies_el(&w.companies, cx),
            cx,
        );
        let moved = self.folds("movers", "What moved", time, |cx| self.movers_el(&w.companies, cx), cx);
        let sectors = (!w.sectors.rows.is_empty()).then(|| {
            let time = Self::own_time(w.sectors.as_of, at);
            self.folds("sectors", "US sectors", time, |cx| self.sectors_el(cx), cx)
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_32)
            .children(self.regions_el(&w.regions, at, cx))
            .child(self.macro_el(&w.macro_, at, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_4)
                    .child(companies)
                    .child(moved)
                    .children(sectors),
            )
            .children(as_of)
    }
}
