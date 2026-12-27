// How OpenRouter's models are named, priced and listed, as `RouterLogic.kt` on the phone: both run against
// `shared/fixtures/router-models.json`.
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::data::{RouterModel, RouterView};

static MODEL_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w~.-]+/[\w.-]+(?::[\w.-]+)*$").unwrap());
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+(?:\.\d+)?o?$").unwrap());
static SIZE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+[bkm]$").unwrap());
static O_SERIES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^o\d+$").unwrap());
const ID_LIMIT: usize = 200;
const POPULAR: usize = 5;

// The makers most people know, whose newest models come first.
const MAKERS: [(&str, &str); 10] = [
    ("anthropic", "Anthropic"),
    ("openai", "OpenAI"),
    ("google", "Google"),
    ("x-ai", "xAI"),
    ("deepseek", "DeepSeek"),
    ("mistralai", "Mistral"),
    ("qwen", "Qwen"),
    ("meta-llama", "Meta"),
    ("moonshotai", "Moonshot"),
    ("z-ai", "Z.ai"),
];
const WORDS: [(&str, &str); 6] = [
    ("gpt", "GPT"),
    ("oss", "OSS"),
    ("vl", "VL"),
    ("ai", "AI"),
    ("glm", "GLM"),
    ("r1", "R1"),
];

fn capital(w: &str) -> String {
    let mut c = w.chars();
    let first = c.next().map(|f| f.to_uppercase().collect::<String>());
    first.unwrap_or_default() + c.as_str()
}

fn maker_key(id: &str) -> &str {
    id.split('/').next().unwrap_or(id).trim_start_matches('~')
}

pub fn maker_name(id: &str) -> String {
    let key = maker_key(id);
    match MAKERS.iter().find(|(k, _)| *k == key) {
        Some((_, name)) => (*name).to_owned(),
        None => key.split(['-', '_']).map(capital).collect::<Vec<_>>().join(" "),
    }
}

fn word(raw: &str) -> String {
    let w = raw.to_lowercase();
    if let Some((_, name)) = WORDS.iter().find(|(k, _)| *k == w) {
        return (*name).to_owned();
    }
    if O_SERIES.is_match(&w) {
        w
    } else if SIZE.is_match(&w) {
        w.to_uppercase()
    } else {
        capital(raw)
    }
}

// "openai/gpt-6" as "GPT-6", "qwen/qwen4-coder:free" as "Qwen4 Coder". Another variant stays after the name, "(beta)".
pub fn model_name(id: &str) -> String {
    let mut parts = id.split_once('/').map_or(id, |(_, name)| name).split(':');
    let words: Vec<String> = parts
        .next()
        .unwrap_or("")
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(word)
        .collect();
    let mut name = String::new();
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            name.push(if words[i - 1] == "GPT" && VERSION.is_match(w) {
                '-'
            } else {
                ' '
            });
        }
        name.push_str(w);
    }
    let variant = parts.filter(|p| *p != "free").collect::<Vec<_>>().join(" ");
    match (name.is_empty(), variant.is_empty()) {
        (true, _) => id.to_owned(),
        (_, true) => name,
        _ => format!("{name} ({variant})"),
    }
}

pub fn is_batch(id: &str) -> bool {
    id.split(':').skip(1).any(|p| p == "batch")
}

fn dollars(v: &Value) -> Option<f64> {
    v.as_str().map_or_else(|| v.as_f64(), |s| s.parse().ok())
}

// Rounded up, so a price never reads as less than it is.
fn money(n: f64) -> String {
    let rounded = (n * 1e4 - 1e-6).ceil() / 1e4;
    let text = format!("{rounded:.4}");
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    let part = part.trim_end_matches('0');
    format!("${whole}.{part:0<2}")
}

// In and out for a million tokens. None when the price is not sure.
fn prices(m: &RouterModel) -> Option<(String, String)> {
    let of = |kind: &str| dollars(&m.pricing[kind]).filter(|n| *n >= 0.0).map(|n| money(n * 1e6));
    (m.billing == "paid").then(|| Some((of("prompt")?, of("completion")?)))?
}

// "$0.40 / $1.60".
pub fn short_price(m: &RouterModel) -> String {
    if m.billing == "free" {
        return "Free".into();
    }
    prices(m).map_or("Price not known".into(), |(a, b)| format!("{a} / {b}"))
}

// What using it costs, as sentences.
pub fn costs_text(m: &RouterModel) -> String {
    if m.billing == "free" {
        return "It is free.".into();
    }
    let Some((input, output)) = prices(m) else {
        return "OpenRouter does not say what it costs.".into();
    };
    let mut text = format!("It costs {input} in and {output} out for a million tokens.");
    if let Some(each) = dollars(&m.pricing["request"]).filter(|n| *n > 0.0) {
        text += &format!(" Each request costs {} more.", money(each));
    }
    if m.pricing["overrides"].as_array().is_some_and(|o| !o.is_empty()) {
        text += " Long prompts cost more.";
    }
    text
}

pub fn asks_first(m: &RouterModel) -> bool {
    m.billing != "free"
}

// What the server takes as the user's consent to a price.
pub fn consent(m: &RouterModel) -> &str {
    if matches!(m.billing.as_str(), "free" | "paid") {
        &m.billing
    } else {
        "manual"
    }
}

// The server refuses a free id whose price it could not check.
fn refused(m: &RouterModel) -> bool {
    consent(m) == "manual" && (m.id.ends_with(":free") || m.id == "openrouter/free")
}

fn typed(id: &str) -> RouterModel {
    RouterModel {
        id: id.to_owned(),
        billing: "unknown".into(),
        ..RouterModel::default()
    }
}

fn of(view: &RouterView, id: &str) -> RouterModel {
    let known = view.catalog.models.iter().find(|m| m.id == id);
    known.cloned().unwrap_or_else(|| typed(id))
}

// The starred models, the one in use, the newest of the well-known makers, then the rest. Models for delayed jobs show
// only when the query names them, and a whole id that the catalog does not have is offered without a price.
pub fn listed(view: &RouterView, query: &str) -> Vec<RouterModel> {
    let models = &view.catalog.models;
    let query = query.trim();
    if query.is_empty() {
        let plain = |m: &&RouterModel| !m.id.contains(':') && m.billing != "unknown";
        let newest = |maker: &str| models.iter().filter(plain).find(|m| maker_key(&m.id) == maker);
        let popular = MAKERS
            .iter()
            .filter_map(|(maker, _)| newest(maker))
            .take(POPULAR)
            .cloned();
        let mine = view.favorites.iter().chain(view.selection.as_ref().map(|s| &s.id));
        let rest = models.iter().filter(|m| !is_batch(&m.id) && !refused(m)).cloned();
        let mut out: Vec<RouterModel> = vec![];
        for m in mine.map(|id| of(view, id)).chain(popular).chain(rest) {
            if !out.iter().any(|o| o.id == m.id) {
                out.push(m);
            }
        }
        return out;
    }
    let lower = query.to_lowercase();
    let batch = lower.contains("batch");
    let fits = |m: &&RouterModel| {
        let said = format!("{} {} {}", model_name(&m.id), maker_name(&m.id), m.id).to_lowercase();
        !refused(m) && (batch || !is_batch(&m.id)) && lower.split_whitespace().all(|w| said.contains(w))
    };
    let whole = typed(query);
    let whole = MODEL_ID.is_match(query)
        && query.chars().count() <= ID_LIMIT
        && !refused(&whole)
        && !models.iter().any(|m| m.id == query);
    let whole = whole.then(|| typed(query));
    whole.into_iter().chain(models.iter().filter(fits).cloned()).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn a_model_has_the_name_and_price_the_phone_gives() {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../../../../shared/fixtures/router-models.json")).unwrap();
        for c in cases {
            let m: RouterModel = serde_json::from_value(c["model"].clone()).unwrap();
            let got = json!([model_name(&m.id), maker_name(&m.id), short_price(&m), costs_text(&m)]);
            assert_eq!(got, json!([c["name"], c["maker"], c["price"], c["costs"]]));
        }
    }

    #[test]
    fn a_whole_id_that_is_not_listed_asks_first() {
        let view = RouterView::default();
        let found = listed(&view, " new-lab/model-1 ");
        assert!(found.len() == 1 && asks_first(&found[0]) && consent(&found[0]) == "manual");
        assert!(listed(&view, "new/thing:free").is_empty());
    }
}
