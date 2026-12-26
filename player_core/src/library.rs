//! Ordered library operations. A preview never writes to a Spotify account.
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub uri: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub explicit: bool,
}

#[derive(Debug, Default, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    #[default]
    Original,
    Title,
    Artist,
    Duration,
    SpreadArtists,
}

#[derive(Default, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    pub include_artists: Vec<String>,
    pub exclude_artists: Vec<String>,
    pub exclude_explicit: bool,
    pub title_contains: Option<String>,
    pub min_ms: Option<u64>,
    pub max_ms: Option<u64>,
    pub order: Order,
    pub reverse: bool,
    pub deduplicate: bool,
    pub limit: Option<usize>,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Selection {
    /// Original indices enable zero-copy rendering, including duplicate occurrences.
    pub indices: Vec<usize>,
    pub filtered: usize,
    pub duplicate_indices: Vec<usize>,
    pub truncated: usize,
}

fn key(value: &str) -> String {
    value.trim().to_lowercase()
}

pub fn select(tracks: &[Track], rules: &Rules) -> Result<Selection, &'static str> {
    if rules
        .min_ms
        .zip(rules.max_ms)
        .is_some_and(|(lo, hi)| lo > hi)
    {
        return Err("invalid_duration_range");
    }
    let include: HashSet<_> = rules.include_artists.iter().map(|s| key(s)).collect();
    let exclude: HashSet<_> = rules.exclude_artists.iter().map(|s| key(s)).collect();
    let title = rules.title_contains.as_deref().map(key);
    let mut seen = HashSet::new();
    let mut filtered = 0;
    let mut duplicate_indices = Vec::new();
    let mut indices = Vec::with_capacity(tracks.len());
    for (i, t) in tracks.iter().enumerate() {
        if !track_uri(&t.uri) {
            return Err("invalid_track_uri");
        }
        let matches = |set: &HashSet<String>| {
            !set.is_empty() && t.artists.iter().any(|a| set.contains(&key(a)))
        };
        if (rules.exclude_explicit && t.explicit)
            || rules.min_ms.is_some_and(|min| t.duration_ms < min)
            || rules.max_ms.is_some_and(|max| t.duration_ms > max)
            || title.as_ref().is_some_and(|s| !key(&t.title).contains(s))
            || (!include.is_empty() && !matches(&include))
            || matches(&exclude)
        {
            filtered += 1;
        } else if rules.deduplicate && !seen.insert(&t.uri) {
            duplicate_indices.push(i);
        } else {
            indices.push(i);
        }
    }
    match rules.order {
        Order::Title => indices.sort_by_cached_key(|&i| key(&tracks[i].title)),
        Order::Artist => indices.sort_by_cached_key(|&i| tracks[i].artists.first().map(|a| key(a))),
        Order::Duration => indices.sort_by_key(|&i| tracks[i].duration_ms),
        Order::SpreadArtists => indices = spread(tracks, &indices),
        Order::Original => {}
    }
    if rules.reverse {
        indices.reverse();
    }
    let total = indices.len();
    if let Some(n) = rules.limit {
        indices.truncate(n);
    }
    Ok(Selection {
        truncated: total - indices.len(),
        indices,
        filtered,
        duplicate_indices,
    })
}

// Take the largest remaining artist group except the last one used. A stable
// first-seen tie break makes the same preview reproducible on every platform.
fn spread(tracks: &[Track], indices: &[usize]) -> Vec<usize> {
    let mut groups: Vec<VecDeque<usize>> = Vec::new();
    let mut by_artist = HashMap::new();
    for &i in indices {
        let artist = tracks[i].artists.first().map_or_default(|s| key(s));
        let group = *by_artist.entry(artist).or_insert_with(|| {
            groups.push(VecDeque::new());
            groups.len() - 1
        });
        groups[group].push_back(i);
    }
    let mut heap: BinaryHeap<_> = groups
        .iter()
        .enumerate()
        .map(|(i, g)| (g.len(), Reverse(i)))
        .collect();
    let mut held = None;
    let mut result = Vec::with_capacity(indices.len());
    while let Some((n, Reverse(i))) = heap.pop().or_else(|| held.take()) {
        if let Some(group) = held.take() {
            heap.push(group);
        }
        if let Some(index) = groups[i].pop_front() {
            result.push(index);
        }
        if n > 1 {
            held = Some((n - 1, Reverse(i)));
        }
    }
    result
}

pub(crate) fn track_uri(value: &str) -> bool {
    value
        .strip_prefix("spotify:track:")
        .is_some_and(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncMode {
    Archive,
    Mirror,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub after: Vec<String>,
    pub add: Vec<String>,
    /// Positions in the original destination, highest first.
    pub remove_indices: Vec<usize>,
    /// A pure add/remove edit cannot reproduce the requested order.
    pub reorder: bool,
}

/// Compare ordered multisets. Archiving retains extra occurrences and the
/// destination's existing order. Mirrors include duplicate removals explicitly.
pub fn preview(
    before: &[String],
    desired: &[String],
    mode: SyncMode,
) -> Result<Plan, &'static str> {
    if !before.iter().chain(desired).all(|v| track_uri(v)) {
        return Err("invalid_track_uri");
    }
    let mut counts = HashMap::new();
    for id in desired {
        *counts.entry(id).or_insert(0usize) += 1;
    }
    let mut remove_indices = Vec::new();
    let mut after = Vec::with_capacity(before.len());
    for (i, id) in before.iter().enumerate() {
        let matched = counts.get_mut(id).filter(|n| **n > 0);
        if let Some(n) = matched {
            *n -= 1;
        } else if matches!(mode, SyncMode::Mirror) {
            remove_indices.push(i);
            continue;
        }
        after.push(id.clone());
    }
    remove_indices.reverse();
    let mut add = Vec::new();
    // Keep earliest occurrences matched and append deficits in source order.
    for id in desired.iter().rev() {
        if let Some(n) = counts.get_mut(id).filter(|n| **n > 0) {
            add.push(id.clone());
            *n -= 1;
        }
    }
    add.reverse();
    after.extend(add.iter().cloned());
    let reorder = matches!(mode, SyncMode::Mirror) && after != desired;
    if reorder {
        after = desired.to_vec();
    }
    Ok(Plan {
        after,
        add,
        remove_indices,
        reorder,
    })
}

fn cell(out: &mut String, value: &str) {
    out.push('"');
    if value.trim_start().starts_with(['=', '@', '+', '-']) || value.starts_with(['\t', '\r', '\n'])
    {
        out.push('\'');
    }
    out.push_str(&value.replace('"', "\"\""));
    out.push('"');
}

/// CSV for spreadsheet use. Use JSON for a lossless round trip.
#[must_use]
pub fn csv(tracks: &[Track]) -> String {
    let mut out =
        String::from("Track URI,Track Name,Artist Name(s),Album Name,Duration (ms),Explicit\r\n");
    for t in tracks {
        for s in [
            &t.uri,
            &t.title,
            &t.artists.join("; "),
            t.album.as_deref().unwrap_or_default(),
        ] {
            cell(&mut out, s);
            out.push(',');
        }
        let _ = write!(out, "{},{}\r\n", t.duration_ms, t.explicit);
    }
    out
}
