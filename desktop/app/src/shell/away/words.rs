// The words about a Mac that does not answer, as `app/away/AwayWords.kt` on the phone. Both run
// `shared/fixtures/away-line.json`. `seen` is when the Mac last sent anything, None when that is not known.
use crate::time::{clock, day, day_start};

fn day_and(seen: i64, now: i64, on: &str) -> String {
    let (that, today) = (day_start(seen), day_start(now));
    let time = clock(seen);
    if that == today {
        time
    } else if that == day_start(today - 1) {
        format!("yesterday at {time}")
    } else {
        format!("{on}{} at {time}", day(seen, now))
    }
}

fn as_it_was(seen: Option<i64>, now: i64) -> String {
    let Some(seen) = seen else { return String::new() };
    let at = if day_start(seen) == day_start(now) { "at " } else { "" };
    format!(" As it was {at}{}.", day_and(seen, now, "on "))
}

pub fn away_line(mac: &str, seen: Option<i64>, now: i64) -> String {
    format!("{mac} does not answer.{}", as_it_was(seen, now))
}

pub fn since_line(seen: Option<i64>, now: i64) -> Option<String> {
    seen.map(|at| format!("Since {}", day_and(at, now, "")))
}

pub fn not_answered_line(seen: Option<i64>, now: i64) -> String {
    seen.map_or("Does not answer".into(), |at| {
        format!("Has not answered since {}", day_and(at, now, ""))
    })
}

// The Mac app keeps no messages that wait for another Mac.
pub fn now_on_line(mac: &str) -> String {
    format!("Now on {mac}")
}

pub fn refused_line(synced: Option<i64>, now: i64) -> String {
    format!("Mordin could not sync.{}", as_it_was(synced, now))
}

pub fn answer_line(mac: &str) -> String {
    format!("You can answer when {mac} is back.")
}
