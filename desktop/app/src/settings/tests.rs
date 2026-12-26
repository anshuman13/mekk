use super::GROUPS;
use super::accounts::looks;
use super::data::{ClaudeAccount, Mac, ProviderOption, RouterCatalog, RouterModel, RouterView};
use super::prefs::{KnownMac, Prefs};
use super::rules::{choice, current_provider, found, mac_rows, router_detail, saved_mac, suggestions};
use crate::net::local;
use crate::time::parse;
use serde_json::{Value, json};

fn model(id: &str, billing: &str) -> RouterModel {
    RouterModel {
        id: id.into(),
        billing: billing.into(),
        context: Some(128000),
        tools: true,
    }
}

fn view() -> RouterView {
    RouterView {
        has_key: true,
        favorites: vec!["b/fav".into()],
        selection: None,
        catalog: RouterCatalog {
            stale: false,
            models: vec![
                model("a/free:free", "free"),
                model("a/paid", "paid"),
                model("b/fav", "paid"),
            ],
        },
    }
}

#[test]
fn prefs_fall_back_per_value() {
    let p = Prefs::parse(r#"{"theme":"pink","codeFontSize":40,"tabSize":4,"wordWrap":true,"mac":"ftp://x"}"#);
    assert_eq!(p.theme, "system");
    assert_eq!(p.code_font_size, 13);
    assert_eq!(p.tab_size, 4);
    assert!(p.word_wrap);
    assert_eq!(p.mac, "");
    assert_eq!(Prefs::parse("not json"), Prefs::default());
    assert_eq!(Prefs::parse(r#"{"theme":"dark"}"#).dark(), Some(true));
}

#[test]
fn a_setting_is_found_by_its_name_before_its_group() {
    let names = |query: &str| found(query).into_iter().map(|(_, name)| name).collect::<Vec<_>>();
    assert_eq!(names("WRAP"), ["Word wrap"]);
    assert_eq!(names("size tab"), ["Tab size"]);
    // "mac" names two settings, and the group of one of them.
    assert_eq!(names("mac"), ["Mac in use", "Mac name"]);
    assert_eq!(names("models codex"), ["Codex"]);
    assert_eq!(names("tools"), ["MCP servers", "Design system"]);
    assert!(names("nothing like it").is_empty());
    assert!(found("").iter().all(|(group, _)| GROUPS.contains(group)));
}

#[test]
fn router_choice_bills_and_blocks() {
    let v = view();
    let free = choice(Some(&v), "a/free:free", false);
    assert_eq!((free.billing, free.valid, free.blocked), ("free", true, false));
    let unknown = choice(Some(&v), "x/other:free", false);
    assert_eq!((unknown.billing, unknown.blocked), ("manual", true));
    assert!(!choice(Some(&v), "x/other", false).blocked);
    assert!(choice(Some(&v), "x/other", true).blocked);
    assert!(!choice(Some(&v), "no slash", false).valid);
    assert!(choice(None, "a/paid", false).blocked);
    assert!(choice(Some(&v), "b/fav", false).favorite);
    let mut stale = view();
    stale.catalog.stale = true;
    assert!(choice(Some(&stale), "a/paid", false).blocked);
}

#[test]
fn router_suggestions_and_detail() {
    assert_eq!(suggestions(&view(), "a/"), vec!["a/free:free", "a/paid"]);
    assert_eq!(suggestions(&view(), ""), vec!["b/fav", "a/free:free", "a/paid"]);
    assert_eq!(suggestions(&view(), "a/paid"), Vec::<String>::new());
    assert_eq!(
        router_detail("unknown", true, None),
        "Unverified, charges possible · Chat only · Context unknown"
    );
    assert_eq!(router_detail("paid", true, Some(8)), "Paid · Tools · Context 8");
}

#[test]
fn an_account_row_says_who_and_what_its_button_does() {
    let a = |state: &str, email: Option<&str>| ClaudeAccount {
        state: state.into(),
        email: email.map(Into::into),
        org: email.map(|_| "Example Ltd".into()),
        ..ClaudeAccount::default()
    };
    let sam = Some("sam@example.com");
    let look = |state, email| looks(&a(state, email));
    assert_eq!(
        look("in", sam),
        ("sam@example.com · Example Ltd".into(), "Switch account")
    );
    assert_eq!(look("in", None), ("Signed in".into(), "Switch account"));
    assert_eq!(
        look("lost", sam),
        ("Signed out · sam@example.com · Example Ltd".into(), "Sign in")
    );
    assert_eq!(look("none", None), ("Not signed in".into(), "Sign in"));
}

#[test]
fn new_chats_provider() {
    let p = |id: &str, enabled| ProviderOption {
        id: id.into(),
        label: id.into(),
        enabled,
        note: None,
    };
    let list = [p("claude", true), p("openrouter", false), p("codex", true)];
    assert_eq!(current_provider(&list, Some("codex")).unwrap().id, "codex");
    assert_eq!(current_provider(&list, Some("openrouter")).unwrap().id, "claude");
    assert!(current_provider(&[], None).is_none());
}

#[test]
fn the_list_of_macs_is_that_of_the_phone() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/fixtures/mac-rows.json");
    let all: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let known: Vec<_> = all["known"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| KnownMac {
            name: text(&m["name"]),
            url: text(&m["url"]),
            seen: m["seen"].as_str().and_then(parse).unwrap_or(0),
            used: 0,
        })
        .collect();
    let now = parse(all["now"].as_str().unwrap()).unwrap();
    for c in all["cases"].as_array().unwrap() {
        let used = (c["used"]["name"].as_str().unwrap(), c["used"]["url"].as_str().unwrap());
        let answers = serde_json::from_value(c["answers"].clone()).unwrap();
        let rows = mac_rows(&known, used, c["away"] == true, &answers, now);
        let said = rows.iter().map(|r| {
            let button = r.button.map(|b| format!("{b:?}"));
            json!({ "name": r.name, "under": r.under, "button": button, "removable": !r.on })
        });
        assert_eq!(said.collect::<Value>(), c["rows"], "{}", c["name"]);
    }
}

#[test]
fn a_mac_keeps_its_place_in_the_list() {
    let mac = |name: &str, url: &str, here| Mac {
        name: name.into(),
        url: url.into(),
        here,
        ..Mac::default()
    };
    let mut p = Prefs::default();
    p.found(
        &[
            mac("Studio", "http://studio:7777", false),
            mac("Attic", "http://attic:7777", false),
        ],
        5,
    );
    // Studio has another address, Attic is away, and this computer is listed by an address of its own.
    p.found(
        &[
            mac("Laptop", "http://laptop:7777", true),
            mac("Studio", "http://new:7777", false),
        ],
        9,
    );
    let list: Vec<_> = p
        .macs
        .iter()
        .map(|m| (m.name.as_str(), m.url.as_str(), m.seen))
        .collect();
    assert_eq!(
        list,
        [
            ("Studio", "http://new:7777", 9),
            ("Attic", "http://attic:7777", 5),
            ("Laptop", local(), 9)
        ]
    );
    assert_eq!(
        [saved_mac(local()), saved_mac("http://new:7777/")],
        ["", "http://new:7777"]
    );
}

#[test]
fn a_saved_look_that_no_theme_has_gives_ink() {
    let id = |look: &str| Prefs::parse(&format!(r#"{{"look":"{look}"}}"#)).theme().id();
    assert_eq!([id("teal"), id(""), id("mekk")], ["teal", "ink", "ink"]);
}
