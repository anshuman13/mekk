// A sketch: a JSON description of a screen, drawn with the real parts of Tilework. `Screen::read` refuses a part, word or
// icon that does not exist, and `live` draws the screen in light or dark whatever the app around it has.
mod live;
mod parts;
mod work;

pub use live::{Live, live};
pub use parts::{For, Screen};
