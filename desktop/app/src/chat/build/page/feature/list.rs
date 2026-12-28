// A build with several features: what it asks you first, then a row per feature, which opens its page.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::BuildPage;
use super::super::parts::{open_row, page_top, rows, section, state_row};
use super::super::plan::sentence;
use super::rules::{self, FeatureRow};
use crate::protocol::BuildView;
use crate::theme::Colors;

impl BuildPage {
    pub(in super::super) fn features_body(&self, view: &BuildView, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let asks = self.asked_at(view, cx);
        let goal = self.plan_on().map(|p| p.goal.clone()).unwrap_or_default();
        let features = rules::feature_rows(view, &asks)
            .into_iter()
            .map(|row| Self::feature_row(view, row, c, cx));
        let rest = rules::build_rows(view, &asks);
        let rest = rest.iter().map(|row| self.work_row(view, row, c, cx));
        div()
            .flex()
            .flex_col()
            .children(self.waits_panel(view, &self.waits_in(view, cx), true, c, cx))
            .children(Self::night_says(view, c))
            .child(page_top(&view.sum.title, goal, c))
            .child(section("Features", None, c).child(rows(features.chain(rest))))
            .children(self.night_rows(view, c, cx))
            .into_any_element()
    }

    pub(super) fn feature_row(view: &BuildView, row: FeatureRow, c: &Colors, cx: &Context<Self>) -> Stateful<Div> {
        let name = SharedString::from(format!("build-part-{}", row.id));
        let (selector, id) = (name.clone(), row.id);
        let part = view.parts.iter().find(|p| p.id == id);
        // What the build found says why it did.
        let under = part.map(|p| p.found.as_ref().map_or(p.text.as_str(), |f| f.why.as_str()));
        let el = open_row(name, c).debug_selector(move || selector.to_string());
        state_row(
            el,
            row.mark,
            &row.name,
            sentence(under.unwrap_or_default()),
            row.word,
            c,
        )
        .on_click(cx.listener(move |p, _, _, cx| p.open_part(Some(id.clone()), cx)))
    }
}
