//! Import only the fields needed for a local listening summary. Account
//! identifiers, IP addresses, locations and device details are discarded.
use crate::library::track_uri;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize, Debug)]
pub struct Listen {
    pub spotify_track_uri: Option<String>,
    pub ms_played: u64,
    pub skipped: Option<bool>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Total {
    pub uri: String,
    pub events: usize,
    pub ms_played: u64,
    pub skipped: usize,
    pub skip_unknown: usize,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Summary {
    pub tracks: Vec<Total>,
    pub ms_played: u64,
    pub ignored: usize,
}

/// Count events rather than inferring a completed play from an arbitrary threshold.
pub fn summarize(events: Vec<Listen>) -> Result<Summary, &'static str> {
    let mut totals = HashMap::new();
    let mut ignored = 0;
    let mut ms_played = 0_u64;
    for event in events {
        let Some(uri) = event.spotify_track_uri.filter(|u| track_uri(u)) else {
            ignored += 1;
            continue;
        };
        ms_played = ms_played
            .checked_add(event.ms_played)
            .ok_or("duration_overflow")?;
        let total = totals.entry(uri.clone()).or_insert_with(|| Total {
            uri,
            events: 0,
            ms_played: 0,
            skipped: 0,
            skip_unknown: 0,
        });
        total.events += 1;
        total.ms_played += event.ms_played;
        total.skipped += usize::from(event.skipped == Some(true));
        total.skip_unknown += usize::from(event.skipped.is_none());
    }
    let mut tracks: Vec<_> = totals.into_values().collect();
    tracks.sort_unstable_by(|a, b| {
        b.ms_played
            .cmp(&a.ms_played)
            .then_with(|| a.uri.cmp(&b.uri))
    });
    Ok(Summary {
        tracks,
        ms_played,
        ignored,
    })
}
