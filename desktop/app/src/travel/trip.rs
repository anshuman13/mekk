// One trip: its plan by day, the checklist, the receipts, which are only read here, and the notes.
use gpui_kit::component::input::Textarea;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::data::{PlanItem, Receipt, Trip};
use super::{Travel, notes_key, rules, today};
use crate::held::{ELSEWHERE, Unsaved};
use crate::pane;
use crate::theme::kit::Tip as _;
use crate::theme::{Colors, Theme, kit, tokens};

const TIME_W: Pixels = px(92.);
const EARLIER: &str = "Earlier days";

fn kind_icon(kind: &str, c: &Colors) -> Svg {
    let name = match kind {
        "flight" => "plane",
        "train" => "train",
        "hotel" => "bed",
        "event" => "calendar",
        "meal" => "coffee",
        "other" => "ticket",
        _ => "location",
    };
    kit::icon(name, tokens::ICON_ROW, c.fg_muted)
}

impl Travel {
    pub(super) fn trip_el(&self, trip: &Trip, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let head = div()
            .px(tokens::SPACE_16 + tokens::SPACE_4)
            .pt(tokens::SPACE_16)
            .pb(tokens::SPACE_12)
            .child(kit::item_title(trip.name.clone(), &c))
            .child(
                div()
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(c.fg_muted)
                    .child(rules::trip_when(trip, &today())),
            );
        let body = match self.sub {
            Some("Checklist") => self.checklist_el(trip, &c, cx),
            Some("Receipts") => self.receipts_el(trip, &c, cx),
            Some(_) => self.notes_el(trip, &c, cx),
            None => self.plan_el(trip, &c, cx),
        };
        div().flex().flex_col().pb(tokens::SPACE_24).child(head).child(body)
    }

    fn ask_button(&self, id: &'static str, cx: &mut Context<Self>) -> tilework_gpui::Button {
        pane::button(id, "Ask an agent", cx, |t, _, cx| t.ask(cx))
    }

    fn plan_el(&self, trip: &Trip, c: &Colors, cx: &mut Context<Self>) -> Div {
        let day = today();
        let trips = self.data.as_ref().map_or(&[][..], |d| &d.trips);
        let also: Vec<AnyElement> = rules::also_now(trips, trip, &day)
            .iter()
            .map(|t| self.trip_row(format!("Also now: {}", t.name), t, cx))
            .collect();
        let page = div().flex().flex_col().children(also);
        if trip.plan.is_empty() {
            let find =
                pane::button("tv-plan-find", "Find in calendar", cx, |t, _, cx| t.find(cx)).loading(self.finding);
            return page.child(pane::empty(
                "calendar",
                "Nothing planned yet",
                "Look in the calendar, or let an agent plan the trip with you.",
                [find, self.ask_button("tv-plan-ask", cx).primary()],
                c,
            ));
        }
        let under_way = rules::trip_state(&trip.from, &trip.to, &day) == "now";
        let now = crate::time::local(crate::time::now_ms())
            .strftime("%Y-%m-%d %H:%M")
            .to_string();
        let next = under_way.then(|| rules::next_item(&trip.plan, &now)).flatten();
        let next = next.map(|i| i.id);
        let (ahead, over) = if under_way {
            rules::days_ahead(&trip.plan, &now)
        } else {
            (rules::group_plan(&trip.plan), vec![])
        };
        let earlier = (!over.is_empty()).then(|| {
            let mut rows = Vec::new();
            for (d, items) in &over {
                let label = pane::still(SharedString::from(format!("tv-day-{d}")));
                rows.push(
                    label
                        .child(pane::meta(rules::day_label(d, &day), c.fg_muted))
                        .into_any_element(),
                );
                rows.extend(items.iter().map(|i| self.item_el(i, false, true, c, cx)));
            }
            self.group_el(EARLIER.into(), Some(over.len()), true, rows, cx)
        });
        let nothing = ahead
            .is_empty()
            .then(|| pane::foot("Nothing more planned", c).into_any_element());
        let days: Vec<Div> = ahead
            .iter()
            .map(|(d, items)| {
                let rows = items
                    .iter()
                    .map(|i| self.item_el(i, next.as_ref() == Some(&i.id), false, c, cx))
                    .collect();
                self.group_el(rules::day_label(d, &day), None, false, rows, cx)
            })
            .collect();
        page.children(earlier).children(nothing).children(days)
    }

    fn item_el(&self, i: &PlanItem, next: bool, over: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let strong = c.fg_strong;
        let code = (!i.reference.is_empty()).then(|| {
            let code = i.reference.clone();
            let ground = c.background_row_hover;
            div()
                .id(SharedString::from(format!("tv-code-{}", i.id)))
                .flex_none()
                .px(tokens::SPACE_6)
                .rounded(tokens::R_ROW)
                .cursor_pointer()
                .font_family(tokens::FONT_CODE)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .hover(move |d| d.bg(ground).text_color(strong))
                .child(code.clone())
                .tip("Copy the booking code")
                .on_click(cx.listener(move |t, _, _, cx| t.copy_code(&code, cx)))
        });
        pane::still(SharedString::from(format!("tv-item-{}", i.id)))
            .child(pane::meta(rules::item_time(i), c.fg_muted).w(TIME_W))
            .child(kind_icon(&i.kind, c))
            .child(pane::name(i.title.clone(), c).when(over, |d| d.text_color(c.fg_muted)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(tokens::TEXT_META)
                    .text_color(c.fg_muted)
                    .child(kit::cut(i.place.clone())),
            )
            .children(next.then(|| pane::meta("Next", c.accent).font_weight(FontWeight::MEDIUM)))
            .children(code)
            .into_any_element()
    }

    fn checklist_el(&self, trip: &Trip, c: &Colors, cx: &mut Context<Self>) -> Div {
        if trip.checklist.is_empty() {
            let ask = self.ask_button("tv-list-ask", cx);
            return pane::empty("checklist", "No checklist", "An agent makes one with you.", [ask], c);
        }
        let rows = trip.checklist.iter().map(|x| {
            let (trip_id, id) = (trip.id.clone(), x.id.clone());
            kit::stop(pane::row(SharedString::from(format!("tv-check-{id}")), c), c, cx)
                .child(kit::pick_mark(x.done, true, c))
                .child(
                    pane::name(x.text.clone(), c)
                        .flex_1()
                        .when(x.done, |d| d.text_color(c.fg_muted)),
                )
                .on_click(cx.listener(move |t, _, _, cx| t.flip(trip_id.clone(), id.clone(), cx)))
        });
        div().flex().flex_col().children(rows)
    }

    fn receipts_el(&self, trip: &Trip, c: &Colors, cx: &mut Context<Self>) -> Div {
        let mut receipts = self.receipts_of(&trip.id);
        if receipts.is_empty() {
            let text = "Take a photo of them on the phone.";
            return pane::empty("receipt", "No receipts", text, [], c);
        }
        receipts.sort_by(|a, b| b.added_at.total_cmp(&a.added_at));
        let total = rules::totals_text(&receipts).replace(" + ", " and ");
        let (fill, counted): (Vec<Receipt>, Vec<Receipt>) = receipts.into_iter().partition(rules::to_fill_in);
        let day = today();
        let groups: Vec<Div> = [("To fill in", fill), ("Counted", counted)]
            .into_iter()
            .filter(|(_, of)| !of.is_empty())
            .map(|(label, of)| {
                let todo = label == "To fill in";
                let rows = of.iter().map(|r| receipt_row(r, todo, &day, c)).collect();
                self.group_el(label.into(), Some(of.len()), false, rows, cx)
            })
            .collect();
        let added = "Receipts are added on the phone.";
        let text = if total.is_empty() {
            added.to_owned()
        } else {
            format!("Together {total}. {added}")
        };
        div().flex().flex_col().children(groups).child(pane::foot(text, c))
    }

    fn notes_el(&self, trip: &Trip, c: &Colors, cx: &mut Context<Self>) -> Div {
        let kept = Unsaved::has(&notes_key(&trip.id), cx).then(|| {
            div()
                .pt(tokens::SPACE_12)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.warn)
                .child("Not saved yet. It is kept on this Mac.")
        });
        let line = self.notes.line(
            "tv-notes-line",
            &trip.notes,
            ELSEWHERE,
            cx.listener(|t, pick, window, cx| t.settle_notes(*pick, window, cx)),
            c,
            cx,
        );
        let text = Textarea::new(&self.notes.input)
            .appearance(false)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING);
        div()
            .max_w(tokens::W_COLUMN)
            .px(tokens::SPACE_16 + tokens::SPACE_4)
            .child(div().m(-tokens::SPACE_8).child(text))
            .children(line)
            .children(kept)
    }
}

fn receipt_row(r: &Receipt, todo: bool, today: &str, c: &Colors) -> AnyElement {
    let amount = rules::receipt_amount(r);
    let (beside, tone, end) = if todo {
        let tone = if r.read == "pending" { c.fg_muted } else { c.err };
        (amount, tone, String::new())
    } else {
        (rules::receipt_meta(r), c.fg_muted, amount)
    };
    pane::still(SharedString::from(format!("tv-receipt-{}", r.id)))
        .child(kit::icon("receipt", tokens::ICON_ROW, c.fg_muted))
        .child(pane::name(rules::receipt_name(r, today), c))
        .child(pane::meta(beside, tone))
        .child(div().flex_1())
        .child(pane::meta(end, c.fg))
        .into_any_element()
}
