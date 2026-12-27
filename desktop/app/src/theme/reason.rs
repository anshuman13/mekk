// Which words of a failed load the user reads, and which stand behind Details.

// Words of a decoder, a status code or the system: they say nothing to the user.
const RAW: [&str; 11] = [
    "invalid type",
    "invalid value",
    "invalid length",
    "missing field",
    "unknown field",
    "unknown variant",
    "duplicate field",
    "expected ",
    " at line ",
    "os error",
    "HTTP ",
];

// The reasons for a failed load that are ours and say what is wrong. Any other is the server's own text.
const KNOWN: [&str; 3] = [
    "The Mac does not answer",
    "The Mac took too long",
    "Mordin's Mac does not answer",
];

// The line to show for "Could not load trips: <why>", and the reason alone when it is raw.
pub fn plain(text: &str) -> (String, Option<String>) {
    let loads = text.starts_with("Could not ");
    let raw = |s: &str| RAW.iter().any(|r| s.contains(r));
    if let Some((what, why)) = text.split_once(": ").filter(|(what, _)| loads && !raw(what)) {
        let known = KNOWN.iter().any(|k| why.starts_with(k)) && !raw(why);
        return if known {
            (text.to_owned(), None)
        } else {
            (what.to_owned(), Some(why.to_owned()))
        };
    }
    if !raw(text) {
        return (text.to_owned(), None);
    }
    let (line, why) = match text.split_once(": ") {
        Some((what, why)) if !what.is_empty() && !raw(what) => (what, why),
        _ => ("Could not load this", text),
    };
    (line.to_owned(), Some(why.to_owned()))
}
