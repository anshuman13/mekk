// The page of a file that Mekk cannot show: what it is, how large, and what Mekk does show. The phone's
// `workspace/CannotShow.kt` says the same (`shared/fixtures/cannot-show.json`).
const KINDS: [(&str, &[&str]); 7] = [
    ("a film", &["mp4", "mov", "mkv", "webm", "avi", "m4v"]),
    ("a sound file", &["mp3", "wav", "m4a", "flac", "ogg", "aac"]),
    ("an archive", &["zip", "gz", "tgz", "tar", "7z", "rar", "dmg", "jar"]),
    ("a table", &["csv", "tsv"]),
    ("a spreadsheet", &["xlsx", "xls", "numbers"]),
    ("a PDF", &["pdf"]),
    ("a text file", &["txt", "log", "json", "xml", "sql", "md"]),
];
pub const SHOWS: &str = "Mekk shows text, tables and pictures, text and tables up to 5 MB.";

fn amount(size: u64) -> String {
    match size {
        0..1_000 => format!("{size} bytes"),
        1_000..1_000_000 => format!("{} kB", (size + 500) / 1_000),
        _ => format!("{} MB", (size + 500_000) / 1_000_000),
    }
}

// "photos.zip is an archive of 1 MB".
pub fn title(path: &str, size: Option<u64>) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ending = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase());
    let kind = KINDS.iter().find(|(_, list)| list.contains(&ending.as_str()));
    let size = size.map(amount);
    match (kind, size) {
        (Some((kind, _)), Some(size)) => format!("{name} is {kind} of {size}"),
        (Some((kind, _)), None) => format!("{name} is {kind}"),
        (None, Some(size)) => format!("{name} is a file Mekk does not know, of {size}"),
        (None, None) => format!("{name} is a file Mekk does not know"),
    }
}

// The size the server names when it refuses one that is too large: "File is 7 MB, too large to show".
pub fn too_large(error: &str) -> Option<u64> {
    let size = error.strip_prefix("File is ")?.strip_suffix(" MB, too large to show")?;
    size.parse::<u64>().ok().map(|mb| mb * 1_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_the_file_is() {
        let path = format!("{}/../../shared/fixtures/cannot-show.json", env!("CARGO_MANIFEST_DIR"));
        let cases: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for c in cases.as_array().unwrap() {
            assert_eq!(
                title(c["path"].as_str().unwrap(), c["size"].as_u64()),
                c["title"],
                "{}",
                c["name"]
            );
        }
        assert_eq!(too_large("File is 7 MB, too large to show"), Some(7_000_000));
        assert_eq!(too_large("path outside project"), None);
    }
}
