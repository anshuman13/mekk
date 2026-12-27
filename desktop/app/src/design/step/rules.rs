// What the design beside a chat says and shows. What a build does with an answer is the server's
// (`server/src/session/build/design/designActs.ts`); nothing here changes that.
use crate::design::pins::Spot;
use crate::protocol::{
    BuildDesign, BuildRun, BuiltPicture, DesignNote, DesignScreen, DesignStage, DesignVersion, ScreenVersion,
};

// The least width of the chat beside the design, and of the design.
const CHAT_MIN: f32 = 380.;
const AREA_MIN: f32 = 560.;
const CHAT_MAX: f32 = 520.;
// How close to a pin a click opens its note, in percent of the page.
const NEAR: f64 = 1.5;

pub const STEPS: [(DesignStage, &str); 4] = [
    (DesignStage::Design, "Design"),
    (DesignStage::Spec, "Spec"),
    (DesignStage::Build, "Build"),
    (DesignStage::Compare, "Compare"),
];

// The chat's width beside the design, none when only one of them fits.
pub fn chat_width(room: f32) -> Option<f32> {
    (room >= CHAT_MIN + AREA_MIN).then(|| (room * 3. / 10.).clamp(CHAT_MIN, CHAT_MAX))
}

// The design has a place beside the chat: the choice waits, or there are screens to show.
pub fn has_place(d: &BuildDesign) -> bool {
    let designs = d.path.as_deref() == Some("design") && d.screens.iter().any(|s| s.designed);
    matches!(d.step, DesignStage::Choose | DesignStage::Compare) || designs
}

// It opens by itself while an answer to it is next; the build's own list is what counts after that.
pub fn opens(step: DesignStage) -> bool {
    !matches!(step, DesignStage::Build | DesignStage::Done)
}

pub fn order(step: DesignStage) -> usize {
    match step {
        DesignStage::Choose | DesignStage::Design => 0,
        DesignStage::Spec => 1,
        DesignStage::Build => 2,
        DesignStage::Compare => 3,
        DesignStage::Done => 4,
    }
}

// "5 screens: 2 new, 2 new layouts, 1 small change"
pub fn counted(screens: &[DesignScreen]) -> String {
    let count = |change: &str| screens.iter().filter(|s| s.change == change).count();
    let part = |n: usize, one: &str, many: &str| (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { many }));
    let parts: Vec<String> = [
        part(count("new"), "new", "new"),
        part(count("layout"), "new layout", "new layouts"),
        part(count("small"), "small change", "small changes"),
    ]
    .into_iter()
    .flatten()
    .collect();
    match screens.len() {
        0 => String::new(),
        1 => format!("1 screen: {}", parts.join(", ")),
        n => format!("{n} screens: {}", parts.join(", ")),
    }
}

// What you picked in the window and the server does not show yet: a screen, and one of its versions.
pub type Pick = Option<(String, Option<u32>)>;

// What the area shows of a screen.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Choose,
    // The built screens beside their designs.
    Compare,
    // An agent draws it.
    Drawing(u32),
    // The turn that drew it did not finish.
    Unfinished(u32),
    Version(DesignVersion),
    // Nothing drawn yet.
    Empty,
}

pub fn screen<'a>(d: &'a BuildDesign, pick: &Pick) -> Option<&'a DesignScreen> {
    let named = |id: &str| d.screens.iter().find(|s| s.id == id && s.designed);
    let picked = pick.as_ref().and_then(|(id, _)| named(id));
    let shown = d.shown.as_ref();
    // Of a first draft nothing is on show, and the screen drawn next to the one on show is what you wait for.
    let shown = shown.filter(|s| d.drawing.is_empty() || d.drawing.iter().any(|x| x.screen == s.screen));
    picked
        .or_else(|| shown.and_then(|s| named(&s.screen)))
        .or_else(|| d.drawing.first().and_then(|s| named(&s.screen)))
        .or_else(|| d.screens.iter().find(|s| s.designed))
}

// The version of a screen that is looked at, also while its next one is drawn. A screen picked by its tab shows its
// newest version, and after the design step the approved one.
pub fn version<'a>(d: &BuildDesign, s: &'a DesignScreen, pick: &Pick) -> Option<&'a DesignVersion> {
    let shown = d.shown.as_ref().filter(|x| x.screen == s.id).map(|x| x.version);
    let n = match picked(s, pick) {
        Some(Some(n)) => Some(n),
        Some(None) if d.step == DesignStage::Design => None,
        Some(None) => s.approved,
        None => shown.or(s.approved),
    };
    n.and_then(|n| s.versions.iter().find(|v| v.version == n))
        .or_else(|| s.versions.iter().rfind(|v| v.problem.is_none()))
        .or_else(|| s.versions.last())
}

// None when another screen is picked, else the version you picked of this one, if any.
fn picked(s: &DesignScreen, pick: &Pick) -> Option<Option<u32>> {
    pick.as_ref().filter(|(id, _)| *id == s.id).map(|(_, v)| *v)
}

// The version of this screen that is drawn, or was not finished.
pub fn drawn(d: &BuildDesign, s: &DesignScreen) -> Option<u32> {
    d.drawing.iter().find(|x| x.screen == s.id).map(|x| x.version)
}

pub fn body(d: &BuildDesign, running: bool, pick: &Pick) -> Body {
    match d.step {
        DesignStage::Choose => return Body::Choose,
        DesignStage::Compare => return Body::Compare,
        _ => {}
    }
    let Some(s) = screen(d, pick) else { return Body::Empty };
    let drawn = drawn(d, s);
    // What you pick stays on show while the next version is drawn, and so does a version that is changed.
    let new = drawn.filter(|n| s.versions.iter().all(|v| v.version != *n));
    let looks = picked(s, pick).is_some_and(|v| v.is_none() || v != new);
    match (drawn, version(d, s, pick)) {
        (_, Some(v)) if looks || new.is_none() => Body::Version(v.clone()),
        (Some(n), _) if running => Body::Drawing(n),
        (Some(n), _) => Body::Unfinished(n),
        (None, _) => Body::Empty,
    }
}

// What happens to a screen while one of its finished versions is on show.
pub fn note(d: &BuildDesign, running: bool, pick: &Pick) -> Option<String> {
    let Body::Version(_) = body(d, running, pick) else {
        return None;
    };
    let s = screen(d, pick)?;
    let n = drawn(d, s)?;
    Some(match s.versions.iter().any(|v| v.version == n) {
        _ if !running => format!("Version {n} is not finished"),
        true => format!("Changing version {n}"),
        false => format!("Drawing version {n}"),
    })
}

// Why a finished version of this screen cannot be approved now. Any other turn leaves Approve open.
pub fn locked(d: &BuildDesign, s: &DesignScreen, running: bool) -> Option<String> {
    let n = drawn(d, s).filter(|_| running)?;
    Some(format!("Approve waits for version {n}"))
}

// The screen to look at once this one is approved: the next that waits for you and is not being drawn.
pub fn next<'a>(d: &'a BuildDesign, running: bool, approved: &str) -> Option<&'a DesignScreen> {
    let waits = |s: &&DesignScreen| s.designed && s.approved.is_none() && !s.versions.is_empty() && s.id != approved;
    d.screens
        .iter()
        .filter(waits)
        .find(|s| !running || drawn(d, s).is_none())
}

// The state a version is shown in: the one picked, or its first when it has no such state.
pub fn state(v: &DesignVersion, picked: &str) -> String {
    let own = v.states.iter().find(|s| *s == picked).or(v.states.first());
    own.cloned().unwrap_or_else(|| "filled".to_owned())
}

pub fn notes(s: &DesignScreen, version: u32) -> &[DesignNote] {
    let own = s.notes.iter().find(|n| n.version == version);
    own.map_or(&[], |n| &n.notes)
}

// The note whose pin a click on this spot means.
pub fn near(notes: &[DesignNote], state: &str, spot: &Spot) -> Option<usize> {
    let (x, y) = (spot.x, spot.y);
    let close =
        |n: &DesignNote| n.state == state && n.view == spot.view && (n.x - x).abs() <= NEAR && (n.y - y).abs() <= NEAR;
    notes.iter().rposition(close)
}

// The notes with this one written: a new one last, and a note without text goes.
pub fn written(notes: &[DesignNote], at: Option<usize>, note: DesignNote) -> Vec<DesignNote> {
    let mut all = notes.to_vec();
    match at.filter(|i| *i < all.len()) {
        Some(i) if note.text.is_empty() => drop(all.remove(i)),
        Some(i) => all[i].text = note.text,
        None if note.text.is_empty() => {}
        None => all.push(note),
    }
    all
}

pub fn foot(d: &BuildDesign, running: bool, pick: &Pick) -> String {
    let designed = d.screens.iter().filter(|s| s.designed);
    let (n, yes) = designed.fold((0, 0), |(n, yes), s| (n + 1, yes + usize::from(s.approved.is_some())));
    let all = if n == 1 {
        "The screen is approved".to_owned()
    } else {
        format!("All {n} screens are approved")
    };
    match d.step {
        DesignStage::Design => {
            let counts = if n == 1 && yes == 0 {
                "Not approved yet".to_owned()
            } else {
                format!("{yes} of {n} approved")
            };
            let lock = screen(d, pick).and_then(|s| locked(d, s, running));
            [Some(counts), lock]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(". ")
        }
        DesignStage::Spec if running => format!("{all}. The spec is being written."),
        DesignStage::Spec => format!("{all}. Build all starts the build."),
        _ => format!("{all}."),
    }
}

const LOOK_AT_BUILT: &str = "Look at the built screens";
const STATES: [&str; 4] = ["filled", "empty", "loading", "failed"];

// The screen Compare shows: the one you picked, else the first that waits for you.
pub fn compared<'a>(d: &'a BuildDesign, pick: &Pick) -> Option<&'a DesignScreen> {
    let all = || d.screens.iter();
    let picked = pick.as_ref().and_then(|(id, _)| all().find(|s| s.id == *id));
    picked
        .or_else(|| all().find(|s| s.waits && !s.accepted && s.back.is_none()))
        .or_else(|| all().find(|s| s.built.is_some()))
        .or_else(|| all().next())
}

// Your answer is taken, also in place of a Send back that has not started.
pub fn takes_look(s: &DesignScreen, run: &BuildRun, running: bool) -> bool {
    let asks = !s.accepted && (s.waits || s.back.is_some());
    asks && !running && run.state == "paused" && run.why == LOOK_AT_BUILT
}

// The states Compare has something to show of: those of the approved version, and any other that was built.
pub fn built_states(s: &DesignScreen) -> Vec<String> {
    let Some(b) = &s.built else { return Vec::new() };
    let drawn = approved(s).map_or(&[][..], |v| &v.states);
    let has = |state: &str| {
        drawn.iter().any(|x| x == state)
            || b.pictures.iter().any(|p| p.state == state)
            || b.differences.iter().any(|x| x.state == state)
    };
    let all = STATES.iter().filter(|state| has(state));
    all.map(|state| (*state).to_owned()).collect()
}

pub fn approved(s: &DesignScreen) -> Option<&DesignVersion> {
    s.approved.and_then(|n| s.versions.iter().find(|v| v.version == n))
}

// The built picture of a state in the app's theme, else in the other one.
pub fn built_picture<'a>(s: &'a DesignScreen, state: &str, theme: &str) -> Option<&'a BuiltPicture> {
    let own = || s.built.iter().flat_map(|b| &b.pictures).filter(|p| p.state == state);
    own().find(|p| p.theme == theme).or_else(|| own().next())
}

// What stands over the left side.
pub fn designed_label(s: &DesignScreen) -> String {
    match s.approved {
        Some(n) => format!("Approved, version {n}"),
        None if !s.before_build.is_empty() && !s.undesigned => "Before".into(),
        None => "Not designed".into(),
    }
}

pub fn compare_foot(d: &BuildDesign, s: &DesignScreen) -> String {
    let at = d.screens.iter().position(|x| x.id == s.id).map_or(1, |i| i + 1);
    let of = match d.screens.len() {
        1 => String::new(),
        n => format!(", {at} of {n} screens"),
    };
    let checked = if s.built.is_some() {
        "Checked by an agent that did not build it."
    } else {
        "Not compared yet."
    };
    format!("{}{of}. {checked}", s.name)
}

// The turn that compares ended without its result.
pub fn compare_stopped(run: &BuildRun) -> bool {
    run.state == "paused" && run.why != LOOK_AT_BUILT
}

// A turn of the design step or of the spec ended without what it was for, and the body does not say so.
pub fn is_stuck(d: &BuildDesign, run: &BuildRun) -> bool {
    let asks = ["Look at ", "Approve the spec"].iter().any(|w| run.why.starts_with(w));
    let step = matches!(d.step, DesignStage::Design | DesignStage::Spec);
    step && d.drawing.is_empty() && run.state == "paused" && !asks
}

// Whether what is typed is about the design on show. An approval or a command is for the server to read.
pub fn asks_for_version(text: &str) -> bool {
    let text = text.trim_start();
    let approves = text.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("approve"));
    !approves && !text.starts_with('/')
}

// A version's card in the chat.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub at: ScreenVersion,
    pub title: String,
    pub right: &'static str,
    pub summary: String,
    pub shown: bool,
}

// The cards of every version, each with the number of the last row whose time is before it. `rows` are the times of
// the chat's rows; a version older than the first of them has no card while older rows are not `whole`.
pub fn cards(d: &BuildDesign, pick: &Pick, rows: &[i64], whole: bool) -> Vec<(usize, Card)> {
    let mut all: Vec<(&DesignScreen, &DesignVersion)> = d
        .screens
        .iter()
        .flat_map(|s| s.versions.iter().map(move |v| (s, v)))
        .collect();
    all.sort_by(|a, b| a.1.at.total_cmp(&b.1.at));
    let several = d.screens.iter().filter(|s| s.designed).count() > 1;
    let on = screen(d, pick).and_then(|s| Some((s.id.as_str(), version(d, s, pick)?.version)));
    let card = |s: &DesignScreen, v: &DesignVersion| Card {
        at: ScreenVersion {
            screen: s.id.clone(),
            version: v.version,
        },
        title: if several {
            format!("{} · Version {}", s.name, v.version)
        } else {
            format!("Version {}", v.version)
        },
        right: match v.version {
            n if s.approved == Some(n) => "approved",
            1 => "first idea",
            _ => "",
        },
        summary: v.summary.clone(),
        shown: on == Some((s.id.as_str(), v.version)),
    };
    let place = |v: &DesignVersion| {
        let before = rows.iter().rposition(|at| *at as f64 <= v.at);
        before.or_else(|| (whole && !rows.is_empty()).then_some(0))
    };
    all.into_iter()
        .filter_map(|(s, v)| Some((place(v)?, card(s, v))))
        .collect()
}

// The line above the chat's box while the design is closed: whether it needs you, and what it says after "Design".
pub fn line(d: &BuildDesign, run: &BuildRun) -> (bool, String) {
    let waits = run.state == "paused" && run.next_at.is_none() && run.why != "Paused by you";
    let says = match (run.state.as_str(), d.drawing.as_slice()) {
        ("paused", _) => run.why.clone(),
        ("running", [one]) => format!("Drawing version {}", one.version),
        ("running", [_, _, ..]) => format!("Drawing {} screens", d.drawing.len()),
        _ => String::new(),
    };
    let parts = [d.title.as_str(), says.as_str()];
    let said: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    (waits, said.join(" · "))
}
