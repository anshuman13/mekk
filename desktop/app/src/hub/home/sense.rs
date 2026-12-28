// What Mordin found to be one matter, such as a question that a pull request answers (assistant/src/sense/sense.ts), and how
// the things of Home go together by it.
use std::collections::HashMap;

use gpui_kit::Context;
use hubstore::sync::{Row, text};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::front::pull_key;
use super::inbox::Card;
use super::{Home, Said};
use crate::hub::rows::{deleted, key};
use crate::hub::undo::Change;
use crate::ops::data::PullRequest;

const KIND: &str = "sense";

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Matter {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub why: String,
    pub keys: Vec<String>,
    // You took it apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<u8>,
}

#[derive(Default, Deserialize, Serialize)]
struct Kept {
    matters: Vec<Matter>,
}

#[derive(Clone)]
pub enum Thing {
    Need(Card),
    Pull(PullRequest),
    // A task of today, which only shows here when it belongs to a matter.
    Task(Row),
}

impl Thing {
    pub fn key(&self) -> String {
        match self {
            Self::Need(card) => card.key.clone(),
            Self::Pull(p) => pull_key(p),
            Self::Task(r) => format!("task:{}", key(r)),
        }
    }
}

// One thing, or the things of a matter in the order to do them.
pub struct Block {
    pub matter: Option<Matter>,
    pub things: Vec<Thing>,
}

fn kept(row: &Row) -> Kept {
    serde_json::from_str(text(row, "rows")).unwrap_or_default()
}

fn rows_of(briefs: &[Row]) -> impl Iterator<Item = &Row> {
    briefs.iter().filter(|b| !deleted(b) && text(b, "kind") == KIND)
}

pub fn matters(briefs: &[Row]) -> Vec<Matter> {
    let all = rows_of(briefs).flat_map(|b| kept(b).matters);
    all.filter(|m| m.split.is_none()).collect()
}

// A matter stands where its first thing would. With one thing left it is that thing alone, and one that has none of
// `things` does not show.
pub fn blocks(
    things: Vec<Thing>,
    matters: &[Matter],
    tasks: &HashMap<String, Row>,
    pulls: &[PullRequest],
) -> Vec<Block> {
    let mut left: Vec<Option<Thing>> = things.into_iter().map(Some).collect();
    let mut out = Vec::new();
    for i in 0..left.len() {
        let Some(k) = left[i].as_ref().map(Thing::key) else {
            continue;
        };
        let matter = matters.iter().find(|m| m.keys.contains(&k));
        let found = matter.map(|m| {
            let of = m.keys.iter().filter_map(|k| {
                let here = left.iter_mut().find(|t| t.as_ref().is_some_and(|t| t.key() == *k));
                let task = || Some(Thing::Task(tasks.get(k.strip_prefix("task:")?)?.clone()));
                let pull = || pulls.iter().find(|p| pull_key(p) == *k).cloned().map(Thing::Pull);
                here.and_then(Option::take).or_else(task).or_else(pull)
            });
            (m.clone(), of.collect::<Vec<Thing>>())
        });
        out.push(match found {
            Some((m, things)) => Block {
                matter: (things.len() > 1).then_some(m),
                things,
            },
            None => Block {
                matter: None,
                things: left[i].take().into_iter().collect(),
            },
        });
    }
    out
}

impl Home {
    // Mordin does not put them together again.
    pub(super) fn take_apart(&mut self, m: &Matter, cx: &mut Context<Self>) {
        let hub = self.hub.read(cx);
        let change = rows_of(hub.rows("briefs")).find_map(|b| {
            let mut all = kept(b);
            all.matters.iter_mut().find(|x| x.id == m.id)?.split = Some(1);
            Some(Change::new(
                "briefs",
                b,
                json!({ "rows": serde_json::to_string(&all).ok()? }),
            ))
        });
        let Some(change) = change else { return };
        let (hub, undo) = (self.hub.downgrade(), vec![change.clone()]);
        self.hub.update(cx, |hub, cx| hub.apply(&[change], cx));
        cx.emit(Said {
            text: "They stand on their own now".to_owned(),
            back: Some(std::rc::Rc::new(move |cx| {
                let _ = hub.update(cx, |hub, cx| hub.take_back(undo.clone(), cx));
            })),
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn need(k: &str) -> Thing {
        Thing::Need(Card {
            key: k.to_owned(),
            ..Card::default()
        })
    }

    // A thing that got lost here would never be answered.
    #[test]
    fn every_thing_shows_once_in_a_matter_or_alone() {
        let matter = |keys: &[&str]| Matter {
            id: keys.join(""),
            title: "m".into(),
            why: String::new(),
            keys: keys.iter().map(|k| (*k).to_owned()).collect(),
            split: None,
        };
        let all = blocks(
            ["a", "b", "c", "d"].map(need).into(),
            &[matter(&["c", "a"]), matter(&["d", "gone"]), matter(&["a", "b"])],
            &HashMap::new(),
            &[],
        );
        let keys: Vec<Vec<String>> = all.iter().map(|b| b.things.iter().map(Thing::key).collect()).collect();
        assert_eq!(keys, [vec!["c", "a"], vec!["b"], vec!["d"]]);
        assert_eq!(all.iter().filter(|b| b.matter.is_some()).count(), 1);
    }
}
