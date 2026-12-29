// The places in the code an answer explains: a numbered list, where a click opens the review at that place.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use serde::Deserialize;

use crate::protocol::{ChatEvent, Place};
use crate::store::{Explain, Store};
use crate::theme::{Colors, keys, kit, tokens};

pub fn places_of(event: &ChatEvent) -> Rc<[Place]> {
    let ChatEvent::ToolUse { input, .. } = event else {
        return Rc::default();
    };
    let places = input.get("places").and_then(|p| p.as_array());
    places
        .into_iter()
        .flatten()
        .filter_map(|p| Place::deserialize(p).ok())
        .collect()
}

// "seats.py 12-14".
fn lines_of(place: &Place) -> String {
    let name = place.path.rsplit('/').next().unwrap_or(&place.path);
    if place.from == place.to {
        format!("{name} {}", place.from)
    } else {
        format!("{name} {}-{}", place.from, place.to)
    }
}

pub fn places(
    store: &Entity<Store>,
    key: &str,
    places: Rc<[Place]>,
    told: Option<&(Rc<[Place]>, usize)>,
    mark: Option<&FocusHandle>,
    c: &Colors,
) -> AnyElement {
    let shown = told.filter(|(of, _)| *of == places).map(|(_, at)| *at);
    let row = |at: usize, place: &Place| {
        let (store, places) = (store.clone(), places.clone());
        let row = kit::row(ElementId::Name(format!("place-{key}-{at}").into()), c)
            .when(shown == Some(at), |d| d.bg(c.list_selected))
            .child(
                div()
                    .flex_none()
                    .w(tokens::SPACE_12)
                    .text_color(c.fg_muted)
                    .child((at + 1).to_string()),
            )
            .child(kit::lines(place.title.clone(), None, c))
            .child(kit::meta(lines_of(place), c.fg_muted))
            .on_click(move |_, _, cx| {
                let (places, asked) = (places.clone(), true);
                store.update(cx, |_, cx| cx.emit(Explain { places, at, asked }));
            });
        match mark.filter(|_| at == 0) {
            Some(keys) => keys::at(row, Some(keys), c).into_any_element(),
            None => row.into_any_element(),
        }
    };
    let rows = places.iter().enumerate().map(|(at, place)| row(at, place)).collect();
    kit::list(rows, px(0.), c).into_any_element()
}
