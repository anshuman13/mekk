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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::parse;
    use serde_json::Value;

    #[test]
    fn the_line_says_what_it_says_on_the_phone() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/fixtures/away-line.json");
        let all: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let now = parse(all["now"].as_str().unwrap()).unwrap();
        for c in all["cases"].as_array().unwrap() {
            let (mac, seen) = (c["mac"].as_str().unwrap(), c["seen"].as_str().and_then(parse));
            assert_eq!(away_line(mac, seen, now), c["line"], "{}", c["name"]);
            assert_eq!(since_line(seen, now).unwrap_or_default(), c["since"]);
            assert_eq!(not_answered_line(seen, now), c["listed"]);
        }
        for n in all["nowOn"].as_array().unwrap().iter().filter(|n| n["waiting"] == 0) {
            assert_eq!(now_on_line(n["mac"].as_str().unwrap()), n["line"]);
        }
        for w in all["waits"].as_array().unwrap() {
            if let Some(mac) = w["mac"].as_str() {
                assert_eq!(answer_line(mac), w["answer"]);
            }
        }
    }
}
