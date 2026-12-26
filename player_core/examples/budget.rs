//! A release-mode regression check. Run on an otherwise idle development machine.
use spotify_player_core::library::{preview, select, Order, Rules, SyncMode, Track};
use std::{
    hint::black_box,
    io::{self, Write},
    time::{Duration, Instant},
};

fn main() -> io::Result<()> {
    let tracks: Vec<_> = (0..50_000)
        .map(|n| Track {
            uri: format!("spotify:track:{n:022}"),
            title: format!("Test {n}"),
            artists: vec![format!("Artist {}", n % 500)],
            album: None,
            duration_ms: 180_000,
            explicit: false,
        })
        .collect();
    let rules = Rules {
        order: Order::SpreadArtists,
        deduplicate: true,
        ..Rules::default()
    };
    let ids: Vec<_> = tracks.iter().map(|t| t.uri.clone()).collect();
    let mut samples = Vec::new();
    for _ in 0..11 {
        let start = Instant::now();
        let selection = select(black_box(&tracks), &rules).unwrap();
        let plan = preview(&ids[..25_000], black_box(&ids), SyncMode::Archive).unwrap();
        assert_eq!(selection.indices.len(), tracks.len());
        assert_eq!(plan.add.len(), 25_000);
        assert_eq!(plan.after, ids);
        samples.push(start.elapsed());
    }
    samples.sort_unstable();
    writeln!(
        io::stdout(),
        "50k select + archive preview (11 samples), median {:?}, max {:?}",
        samples[5],
        samples[10]
    )?;
    assert!(
        samples[5] < Duration::from_millis(250),
        "library operations exceeded the 250 ms median regression budget"
    );
    Ok(())
}
