// Settings > General: how Mekk looks, how code reads, and this Mac's name and version.
use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::prefs::{CODE_FONT_SIZES, Prefs, TAB_SIZES, THEMES};
use super::{Settings, parts};
use crate::hub::home::Go;
use crate::sidebar::Page;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, FIRST, Theme, kit, themes, tokens};

type Pick = fn(&mut Prefs, &str);
type Flip = fn(&mut Prefs, bool);

impl Settings {
    // A menu of values, of which one is on.
    fn pick(
        &self,
        id: &'static str,
        values: impl IntoIterator<Item = (String, String, Option<Hsla>)>,
        now: &str,
        pick: Pick,
        cx: &Context<Self>,
    ) -> menu::Choose {
        let entries = values.into_iter().map(|(value, label, dot)| {
            let (me, on) = (cx.entity().downgrade(), value == now);
            let entry = Entry::toggle(label, on, move |window, cx| {
                let _ = me.update(cx, |s, cx| s.set_prefs(|p| pick(p, &value), window, cx));
            });
            match dot {
                Some(color) => entry.mark("circle-filled", color),
                None => entry,
            }
        });
        menu::choose(id, entries.collect())
    }

    fn flip(
        &self,
        id: &'static str,
        label: &'static str,
        on: bool,
        flip: Flip,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        kit::toggle(id, label, on, c)
            .on_click(cx.listener(move |s, _, window, cx| s.set_prefs(|p| flip(p, !on), window, cx)))
    }

    pub(super) fn general_el(&self, cx: &mut Context<Self>) -> Div {
        let theme = Theme::of(cx);
        let (c, dark) = (theme.c, theme.dark);
        let p = Prefs::of(cx).clone();
        let number = |n: String| (n.clone(), n, None);
        let modes = THEMES
            .iter()
            .map(|(id, name)| ((*id).to_owned(), (*name).to_owned(), None));
        let mode = self.pick("st-theme", modes, &p.theme, |p, v| p.theme = v.to_owned(), cx);
        let looks = std::iter::once(FIRST)
            .chain(themes::ALL.into_iter().filter(|t| *t != FIRST))
            .map(|t| {
                let colours = t.palettes();
                let c = if dark { colours.dark } else { colours.light };
                (t.id().to_owned(), t.name().to_owned(), Some(c.primary))
            });
        let look = self.pick("st-look", looks, &p.look, |p, v| p.look = v.to_owned(), cx);
        let sizes = CODE_FONT_SIZES.iter().map(|n| number(n.to_string()));
        let size = |p: &mut Prefs, v: &str| p.code_font_size = v.parse().unwrap_or(p.code_font_size);
        let size = self.pick("st-size", sizes, &p.code_font_size.to_string(), size, cx);
        let tabs = TAB_SIZES.iter().map(|n| number(n.to_string()));
        let tab = |p: &mut Prefs, v: &str| p.tab_size = v.parse().unwrap_or(p.tab_size);
        let tab = self.pick("st-tab", tabs, &p.tab_size.to_string(), tab, cx);
        let spaces = self.flip(
            "st-spaces",
            "Tab inserts spaces",
            p.insert_spaces,
            |p, on| p.insert_spaces = on,
            &c,
            cx,
        );
        let wrap = self.flip("st-wrap", "Word wrap", p.word_wrap, |p, on| p.word_wrap = on, &c, cx);
        let row = |id: &'static str, name: &'static str, under: &'static str| parts::row(id, name, under, &c);
        let look = vec![
            row("st-theme-row", "Theme", "").child(mode).into_any_element(),
            row("st-look-row", "Colours", "").child(look).into_any_element(),
        ];
        let code = vec![
            row("st-size-row", "Code size", "").child(size).into_any_element(),
            row("st-tab-row", "Tab size", "").child(tab).into_any_element(),
            row("st-spaces-row", "Tab inserts spaces", "For files you open from now on")
                .child(spaces)
                .into_any_element(),
            row("st-wrap-row", "Word wrap", "").child(wrap).into_any_element(),
        ];
        parts::column()
            .child(parts::title("General", "How Mekk looks and works on this Mac", &c))
            .child(parts::head("Look", &c))
            .child(parts::card(look, &c))
            .child(parts::head("Code", &c))
            .child(parts::card(code, &c))
            .child(parts::head("This Mac", &c))
            .child(parts::card(self.this_mac(&c, cx), &c))
    }

    fn this_mac(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let saved = self.saved_label().unwrap_or_default();
        let pick = cx.listener(|s, pick, window, cx| s.settle_label(*pick, window, cx));
        let held = self
            .mac_label
            .line("mac-name-line", &saved, crate::held::ELSEWHERE, pick, c, cx);
        let name = parts::row("st-name", "Name", "", c).child(
            div()
                .flex_none()
                .w(px(160.))
                .child(Input::new(&self.mac_label.input).small()),
        );
        let design = parts::row("st-design", "Design system", "Guidelines, colours and parts", c);
        let design =
            kit::stop(parts::opens(design, c), c, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(Go(Page::Design))));
        let version = option_env!("AGENTVIEW_VERSION").unwrap_or("Development build");
        let mut rows = vec![name.into_any_element()];
        rows.extend(held.map(|line| div().px(tokens::SPACE_16).child(line).into_any_element()));
        rows.push(design.into_any_element());
        rows.push(
            parts::row("st-version", "Version", "", c)
                .child(parts::value(version, c))
                .into_any_element(),
        );
        rows
    }
}
