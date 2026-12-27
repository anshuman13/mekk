// The picture of the open page, with the real drawing of the Mac: these compare pixels.
use std::sync::Arc;

use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, HeadlessAppContext, px, size};
use image::RgbaImage;

use super::Shell;
use super::page_text_tests::store;
use super::quick::QuickEntry;
use crate::page_picture::{Taken, take};
use crate::sidebar::Page;

const W: f32 = 1440.;
const H: f32 = 900.;

struct Drawn {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    shell: Entity<Shell>,
}

impl Drawn {
    fn new() -> Self {
        let text = Arc::new(gpui_platform_apple::AppleTextSystem::new());
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.allow_parking();
        let dir = std::env::temp_dir().join(format!("agentview-picture-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = cx.update(|cx| store(&dir, cx));
        let mut shell = None;
        let window = cx
            .open_window(size(px(W), px(H)), |window, cx| {
                let made = cx.new(|cx| Shell::new(store, QuickEntry::default(), dir, window, cx));
                shell = Some(made.clone());
                made
            })
            .unwrap();
        cx.run_until_parked();
        Self {
            cx,
            window: window.into(),
            shell: shell.unwrap(),
        }
    }

    fn go(&mut self, page: Page) {
        let shell = self.shell.clone();
        self.cx.update(|cx| {
            let sidebar = shell.read(cx).sidebar.clone();
            sidebar.update(cx, |b, cx| b.open_page(page, cx));
        });
        self.cx.run_until_parked();
    }

    fn take(&mut self) -> Result<Taken, &'static str> {
        self.cx
            .update_window(self.window, |_, window, cx| take(window, cx))
            .unwrap()
    }

    // As it is on the screen.
    fn screen(&mut self) -> RgbaImage {
        let drawn = self.cx.update_window(self.window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            window.render_to_image()
        });
        drawn.unwrap().unwrap()
    }

    fn type_key(&mut self, key: &str) {
        let shell = self.shell.clone();
        self.cx
            .update_window(self.window, |_, window, cx| {
                let settings = shell.read(cx).settings.clone();
                settings.update(cx, |s, cx| {
                    // Its answer is here, so opening the group asks for nothing that changes the picture.
                    s.router = Some(Default::default());
                    s.open("Accounts", window, cx);
                    s.public = Some(Default::default());
                    s.key.update(cx, |k, cx| k.set_value(key.to_owned(), window, cx));
                });
            })
            .unwrap();
        self.cx.run_until_parked();
    }
}

#[test]
fn a_key_that_is_typed_is_covered_in_the_picture() {
    let mut app = Drawn::new();
    app.go(Page::Settings);
    app.type_key("key");
    let (short, short_screen) = (app.take().expect("a picture").image, app.screen());
    app.type_key("a-much-longer-key");
    let (long, long_screen) = (app.take().expect("a picture").image, app.screen());
    // On the screen its dots tell how long it is.
    assert!(short_screen != long_screen);
    assert!(short == long);
}
