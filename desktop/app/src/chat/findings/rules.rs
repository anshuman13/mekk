// What a review found as a list you step through, the most serious first as the server orders it. The phone has the same
// rules in chat/findings/FindingSteps.kt (`shared/fixtures/findings.json`).
use crate::protocol::{Finding, ReviewFindings};

// `findingKey` of the server, which counts in UTF-16 units.
pub fn key(f: &Finding) -> String {
    let short: Vec<u16> = f.summary.encode_utf16().take(60).collect();
    format!("{}:{}:{}", f.file, f.line, String::from_utf16_lossy(&short))
}

pub fn weight(f: &Finding) -> &'static str {
    match f.weight.as_deref() {
        Some("serious") => "Serious",
        _ => "Small",
    }
}

pub fn file(f: &Finding) -> &str {
    f.file.rsplit('/').next().unwrap_or_default()
}

// The one to answer after `at`, else the first of the others.
pub fn next<'a>(open: &'a [Finding], at: &str) -> Option<&'a Finding> {
    match open.iter().position(|f| key(f) == at) {
        None => open.first(),
        Some(i) => open.get(i + 1).or_else(|| open.first().filter(|_| i > 0)),
    }
}

// Over the box, None when none wait.
pub fn line(review: &ReviewFindings) -> Option<String> {
    let n = review.findings.len();
    let s = if n == 1 { "" } else { "s" };
    match (n, review.done) {
        (0, _) => None,
        (_, 0) => Some(format!("The review found {n} thing{s}")),
        _ => Some(format!("{n} finding{s} {} left", if n == 1 { "is" } else { "are" })),
    }
}

pub fn none(done: usize) -> &'static str {
    match done {
        0 => "The review found nothing",
        _ => "No findings are left",
    }
}

pub fn found<'a>(open: &'a [Finding], query: &str) -> Vec<&'a Finding> {
    let query = query.to_lowercase();
    let has = |f: &&Finding| {
        let failure = f.failure.as_deref().unwrap_or_default();
        let text = format!("{} {} {failure}", f.summary, f.file).to_lowercase();
        query.split_whitespace().all(|w| text.contains(w))
    };
    open.iter().filter(has).collect()
}
