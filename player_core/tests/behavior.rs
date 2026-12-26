use serde_json::{json, Value};
use spotify_player_core::{
    history::{summarize, Listen},
    library::{csv, preview, select, Order, Rules, SyncMode, Track},
    playback::{volume, Seek, SleepTimer, Snapshot, Timeline},
    protocol::{handle, serve},
};
use std::collections::HashMap;

fn state() -> Snapshot {
    Snapshot {
        uri: Some(uri(1)),
        title: Some("Fixture".into()),
        artists: vec!["A".into()],
        artwork: None,
        device_id: Some("local".into()),
        device_name: "Test".into(),
        position_ms: Some(12_000),
        duration_ms: Some(60_000),
        playing: true,
        volume_percent: Some(85),
        can_seek: true,
        can_set_volume: true,
    }
}
fn uri(i: usize) -> String {
    format!("spotify:track:{i:022}")
}
fn track(i: usize, artist: &str) -> Track {
    Track {
        uri: uri(i),
        title: format!("Example {i}"),
        artists: vec![artist.to_string()],
        album: None,
        duration_ms: i as u64 * 1000,
        explicit: false,
    }
}

#[test]
fn absolute_and_relative_scrubbing_cannot_wrap_or_skip() {
    let mut s = state();
    assert_eq!(s.seek(Seek::Absolute(9000)), Ok(9000));
    assert_eq!(s.seek(Seek::Relative(i64::MIN)), Ok(0));
    assert_eq!(s.seek(Seek::Relative(i64::MAX)), Ok(59999));
    assert_eq!(s.seek(Seek::Absolute(u64::MAX)), Ok(59999));
    s.position_ms = None;
    assert_eq!(s.seek(Seek::Relative(1)), Err("position_unknown"));
    assert_eq!(s.seek(Seek::Absolute(123)), Ok(123));
    s.duration_ms = Some(0);
    assert!(s.seek(Seek::Absolute(0)).is_err());
    s.can_seek = false;
    assert_eq!(s.seek(Seek::Relative(0)), Err("seek_unavailable"));
}

#[test]
fn volume_fits_devices_even_when_offset_would_overflow_i8() {
    for before in 0..=100u32 {
        for offset in -100..=100i8 {
            let expected = (i64::from(before) + i64::from(offset)).clamp(0, 100) as u8;
            assert_eq!(volume(Some(before), offset, true), Ok(expected));
        }
    }
    assert!(volume(None, 12, true).is_err());
    assert!(volume(Some(2), -1, false).is_err());
    assert!(volume(Some(2), 101, false).is_err());
    assert_eq!(volume(Some(0), 100, false), Ok(100));
}

#[test]
fn events_cannot_resurrect_old_device_state() {
    let mut timeline = Timeline::default();
    assert_eq!(timeline.position_at(0), None);
    assert!(timeline.observe(4, 100, Some(state())));
    assert_eq!(timeline.position_at(50), Some(12000));
    assert_eq!(timeline.position_at(600), Some(12500));
    assert_eq!(timeline.position_at(u64::MAX), Some(60000));
    let mut paused = state();
    paused.playing = false;
    paused.position_ms = Some(30);
    assert!(timeline.observe(6, 3000, Some(paused)));
    assert!(!timeline.observe(5, 3200, Some(state())));
    assert!(!timeline.observe(6, 3300, Some(state())));
    assert_eq!(timeline.position_at(9000), Some(30));
    assert!(timeline.observe(7, 9000, None));
    assert!(!timeline.observe(2, 9500, Some(state())));
    assert_eq!(timeline.snapshot(), None);
}

#[test]
fn timer_is_one_shot_and_does_not_pause_another_device() {
    let mut t = SleepTimer::default();
    let s = state();
    assert!(t.arm(1, u64::MAX, "local").is_err());
    t.arm(15, 5, "local").unwrap();
    assert!(!t.take_pause(19, Some(&s)));
    assert!(t.take_pause(20, Some(&s)));
    assert!(!t.take_pause(21, Some(&s)));
    t.arm(30, 20, "office").unwrap();
    assert!(!t.take_pause(50, Some(&s)));
    t.arm(100, 10, "local").unwrap();
    t.cancel();
    assert!(!t.take_pause(120, Some(&s)));
}

#[test]
fn filter_before_dedup_and_cap_after_sort() {
    let mut a = track(2, "First");
    a.explicit = true;
    let mut b = track(8, "first");
    b.artists.push("Other".into());
    let tracks = vec![
        a,
        track(2, "First"),
        track(2, "First"),
        track(9, "second"),
        track(3, "First"),
        b,
    ];
    let rules = Rules {
        include_artists: vec![" FIRST ".into()],
        exclude_artists: vec!["other".into()],
        exclude_explicit: true,
        order: Order::Duration,
        reverse: true,
        deduplicate: true,
        limit: Some(1),
        ..Rules::default()
    };
    let view = select(&tracks, &rules).unwrap();
    assert_eq!(view.indices, [4]);
    assert_eq!(view.filtered, 3);
    assert_eq!(view.duplicate_indices, [2]);
    assert_eq!(view.truncated, 1);
    assert_eq!(
        select(&tracks, &Rules::default()).unwrap().indices,
        [0, 1, 2, 3, 4, 5]
    );
    assert!(select(
        &[],
        &Rules {
            min_ms: Some(7),
            max_ms: Some(6),
            ..Rules::default()
        }
    )
    .is_err());
}

#[test]
fn artist_spacing_is_optimal_for_small_multisets() {
    let rules = Rules {
        order: Order::SpreadArtists,
        ..Rules::default()
    };
    for a in 0..=6 {
        for b in 0..=6 {
            for c in 0..=6 {
                let n = a + b + c;
                let tracks: Vec<_> = (0..n)
                    .map(|i| {
                        track(
                            i,
                            if i < a {
                                "A"
                            } else if i < a + b {
                                "B"
                            } else {
                                "C"
                            },
                        )
                    })
                    .collect();
                let view = select(&tracks, &rules).unwrap();
                assert_eq!(view, select(&tracks, &rules).unwrap());
                let mut permutation = view.indices.clone();
                permutation.sort_unstable();
                assert_eq!(permutation, (0..n).collect::<Vec<_>>());
                let adjacent = view
                    .indices
                    .windows(2)
                    .filter(|w| tracks[w[0]].artists == tracks[w[1]].artists)
                    .count();
                assert_eq!(adjacent, (2 * a.max(b).max(c)).saturating_sub(n + 1));
            }
        }
    }
}

#[test]
fn sync_plans_preserve_multiplicity_and_reach_a_fixed_point() {
    let lists: Vec<Vec<_>> = (1..32usize)
        .map(|mut mask| {
            let mut list = Vec::new();
            while mask > 1 {
                list.push(uri(mask % 2));
                mask /= 2;
            }
            list
        })
        .collect();
    for before in &lists {
        for desired in &lists {
            for mode in [SyncMode::Archive, SyncMode::Mirror] {
                let plan = preview(before, desired, mode).unwrap();
                let mut replay = before.clone();
                for &i in &plan.remove_indices {
                    replay.remove(i);
                }
                replay.extend_from_slice(&plan.add);
                let counts = |v: &[String]| {
                    let mut map = HashMap::new();
                    for id in v {
                        *map.entry(id.clone()).or_insert(0) += 1;
                    }
                    map
                };
                assert_eq!(counts(&replay), counts(&plan.after));
                assert_eq!(replay != plan.after, plan.reorder);
                match mode {
                    SyncMode::Archive => {
                        assert_eq!(plan.remove_indices, [] as [usize; 0]);
                        assert!(plan.after.starts_with(before));
                        for (id, count) in counts(desired) {
                            assert!(counts(&plan.after)[&id] >= count);
                        }
                    }
                    SyncMode::Mirror => assert_eq!(&plan.after, desired),
                }
                let again = preview(&plan.after, desired, mode).unwrap();
                assert!(!again.reorder && again.remove_indices.is_empty() && again.add.is_empty());
            }
        }
    }
    assert!(preview(&["file:///tmp".into()], &[], SyncMode::Archive).is_err());
}

#[test]
fn csv_protects_formula_like_fields_and_quotes_multiline_unicode() {
    let mut t = track(1, "=SUM(1,2)");
    t.title = "שלום, \"hi\"\r\n世界".to_string();
    t.album = Some("  +cmd".to_string());
    let export = csv(&[t]);
    assert!(
        export.ends_with("\"שלום, \"\"hi\"\"\r\n世界\",\"'=SUM(1,2)\",\"'  +cmd\",1000,false\r\n")
    );
}

#[test]
fn history_ignores_non_tracks_and_sensitive_fields() {
    let events = json!([
        {"spotify_track_uri":uri(1),"ms_played":20,"skipped":true,"ip_addr":"sensitive"},
        {"spotify_track_uri":uri(1),"ms_played":10},
        {"spotify_track_uri":uri(2),"ms_played":31,"skipped":false},
        {"spotify_track_uri":null,"ms_played":4}
    ]);
    let summary = summarize(serde_json::from_value(events).unwrap()).unwrap();
    assert_eq!((summary.ms_played, summary.ignored), (61, 1));
    assert_eq!(summary.tracks[0].uri, uri(2));
    assert_eq!(summary.tracks[1].skip_unknown, 1);
    assert_eq!(summary.tracks[1].skipped, 1);
    assert!(!serde_json::to_string(&summary)
        .unwrap()
        .contains("sensitive"));
    let listen = |ms_played| Listen {
        spotify_track_uri: Some(uri(1)),
        ms_played,
        skipped: None,
    };
    assert!(summarize(vec![listen(u64::MAX), listen(1)]).is_err());
}

#[test]
fn protocol_is_versioned_strict_and_recovers_after_invalid_input() {
    let frames=[
        b"invalid".to_vec(),
        serde_json::to_vec(&json!({"version":2,"id":1,"command":{"op":"csv","tracks":[]}})).unwrap(),
        serde_json::to_vec(&json!({"version":1,"id":2,"command":{"op":"preview","before":[],"desired":[],"mode":"mirror","apply":true}})).unwrap(),
        serde_json::to_vec(&json!({"version":1,"id":3,"command":{"op":"project","state":state(),"elapsed_ms":25}})).unwrap(),
    ];
    let stream = frames.join(&b'\n');
    let mut out = Vec::new();
    serve(&stream[..], &mut out).unwrap();
    let rows: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0]["error"], "invalid_request");
    assert_eq!(rows[1]["error"], "unsupported_version");
    assert_eq!(rows[2]["error"], "invalid_request");
    assert_eq!(
        rows[3],
        json!({"id":3,"version":1,"ok":{"type":"position","value":12025}})
    );
    assert!(serde_json::to_string(&handle(b"secret"))
        .unwrap()
        .find("secret")
        .is_none());
}
