// Draws a sketch, a JSON description of a screen, with the real parts of Tilework, and saves it as a picture.
// scripts/sketch.ts runs it as `sketch <file> <folder>`, with <folder>/<state>-light.png and -dark.png as the result.
// A part or word that does not exist is an error with its line. A sketch for the phone is only checked here, since
// android/sketch draws it.
mod offscreen;

use std::path::Path;
use std::process::ExitCode;

use gpui_kit::{Context, IntoElement, Render, Window, px, size};
use sketch::{For, Screen};
use tilework_gpui::Mode;

struct View(Screen, usize);

impl Render for View {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0.draw(self.1, cx)
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (Some(file), Some(folder)) = (args.next(), args.next()) else {
        return Err("Usage: sketch <file> <folder>".into());
    };
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let screen = Screen::read(&text)?;
    if screen.app == For::Phone {
        return Ok(());
    }
    for (state, label) in screen.states().iter().enumerate() {
        let label = label.to_lowercase().replace(|ch: char| !ch.is_alphanumeric(), "-");
        for (mode, look) in [(Mode::Light, "light"), (Mode::Dark, "dark")] {
            let screen = screen.clone();
            let picture = offscreen::picture(size(px(1280.), px(800.)), mode, move || View(screen, state))?;
            let out = Path::new(&folder).join(format!("{label}-{look}.png"));
            picture.save(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
