// The commit graph's lane layout: a commit takes the first lane waiting for it (or a free
// one), its first parent keeps the lane, other parents join a lane already waiting for them or open one, and a stash
// sits on a lane right of its parent's. The lanes carry over, so a next page lays out as if it came with the first.
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Half {
    Top,
    Bottom,
}

// A line in the row's top half (lane `from` at the top edge to `to` at the middle) or bottom half (`from` at the
// middle to `to` at the bottom edge); `tone` is the lane whose colour it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneLine {
    pub half: Half,
    pub from: usize,
    pub to: usize,
    pub tone: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneRow {
    pub lane: usize,
    pub width: usize,
    pub lines: Vec<LaneLine>,
}

pub struct Laid<'a> {
    pub hash: &'a str,
    pub parents: &'a [String],
    pub stash: bool,
}

type Lanes = Vec<Option<String>>;

fn slot(lanes: &mut Lanes, hash: &str) -> usize {
    side_slot(lanes, None, hash)
}

fn side_slot(lanes: &mut Lanes, after: Option<usize>, hash: &str) -> usize {
    let free = lanes
        .iter()
        .enumerate()
        .position(|(i, h)| h.is_none() && after.is_none_or(|a| i > a));
    match free {
        Some(i) => {
            lanes[i] = Some(hash.to_owned());
            i
        }
        None => {
            lanes.push(Some(hash.to_owned()));
            lanes.len() - 1
        }
    }
}

fn find(lanes: &Lanes, hash: &str) -> Option<usize> {
    lanes.iter().position(|h| h.as_deref() == Some(hash))
}

fn stash_slot(lanes: &mut Lanes, reserved: &mut HashSet<String>, c: &Laid) -> usize {
    let base = c.parents.first().map_or("", String::as_str);
    if find(lanes, base).is_none() {
        slot(lanes, base);
        reserved.insert(base.to_owned());
    }
    let at = find(lanes, base);
    side_slot(lanes, at, c.hash)
}

pub fn layout(prev: &Lanes, commits: &[Laid]) -> (Vec<LaneRow>, Lanes) {
    let mut lanes = prev.clone();
    let mut reserved = HashSet::new();
    let rows = commits
        .iter()
        .map(|c| {
            let above = lanes.clone();
            let lane = match find(&above, c.hash) {
                Some(l) => l,
                None if c.stash => stash_slot(&mut lanes, &mut reserved, c),
                None => slot(&mut lanes, c.hash),
            };
            let mut lines = Vec::new();
            for (i, h) in above.iter().enumerate() {
                let Some(h) = h else { continue };
                let line = |half, to| LaneLine {
                    half,
                    from: i,
                    to,
                    tone: i,
                };
                if h == c.hash {
                    lines.push(line(Half::Top, lane));
                    if i != lane {
                        lanes[i] = None;
                    }
                } else {
                    lines.push(line(Half::Top, i));
                    lines.push(line(Half::Bottom, i));
                }
            }
            // A reserved lane starts at this dot, so nothing comes down into it.
            if reserved.remove(c.hash)
                && let Some(at) = lines.iter().position(|l| l.half == Half::Top && l.from == lane)
            {
                lines.remove(at);
            }
            lanes[lane] = None;
            for (n, p) in c.parents.iter().enumerate() {
                let known = if n == 0 { Some(lane) } else { find(&lanes, p) };
                let to = known.unwrap_or_else(|| slot(&mut lanes, p));
                lanes[to] = Some(p.clone());
                lines.push(LaneLine {
                    half: Half::Bottom,
                    from: lane,
                    to,
                    tone: to,
                });
            }
            while lanes.last().is_some_and(Option::is_none) {
                lanes.pop();
            }
            let width = above.len().max(lanes.len()).max(lane + 1);
            LaneRow { lane, width, lines }
        })
        .collect();
    (rows, lanes)
}
