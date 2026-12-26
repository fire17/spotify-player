//! The Spotify adapter owns SDK and cache types. Shells receive portable DTOs.
use rspotify::model::{CurrentPlaybackContext, DisallowKey, Id, PlayableItem};
use spotify_player_core::{library, playback::Snapshot};

pub(super) fn track(t: crate::state::Track) -> library::Track {
    library::Track {
        uri: t.id.uri(),
        title: t.name,
        artists: t.artists.into_iter().map(|a| a.name).collect(),
        album: t.album.map(|a| a.name),
        duration_ms: u64::try_from(t.duration.as_millis()).unwrap_or(u64::MAX),
        explicit: t.explicit,
    }
}

pub(super) fn snapshot(p: &CurrentPlaybackContext) -> Snapshot {
    let (title, artists, artwork, length) = match p.item.as_ref() {
        Some(PlayableItem::Track(t)) => (
            Some(t.name.clone()),
            t.artists.iter().map(|a| a.name.clone()).collect(),
            t.album.images.first().map(|i| i.url.clone()),
            Some(t.duration),
        ),
        Some(PlayableItem::Episode(e)) => (
            Some(e.name.clone()),
            vec![e.show.name.clone()],
            e.images.first().map(|i| i.url.clone()),
            Some(e.duration),
        ),
        Some(PlayableItem::Unknown(_)) | None => (None, vec![], None, None),
    };
    let duration_ms = length
        .and_then(|d| u64::try_from(d.num_milliseconds()).ok())
        .filter(|&n| n > 0);
    let volume_percent = p
        .device
        .volume_percent
        .filter(|&v| v <= 100)
        .map(|v| v as u8);
    Snapshot {
        uri: p
            .item
            .as_ref()
            .and_then(PlayableItem::id)
            .map(|id| id.uri()),
        title,
        artists,
        artwork,
        duration_ms,
        position_ms: p
            .progress
            .map(|d| (d.num_milliseconds().max(0) as u64).min(duration_ms.unwrap_or(u64::MAX))),
        device_name: p.device.name.clone(),
        device_id: p.device.id.clone(),
        playing: p.is_playing,
        volume_percent,
        can_seek: !p.device.is_restricted
            && duration_ms.is_some()
            && !p.actions.disallows.contains(&DisallowKey::Seeking),
        can_set_volume: !p.device.is_restricted && volume_percent.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::PlayerState;
    use serde_json::json;

    #[test]
    fn unknown_item_never_leaks_provider_fields_or_enables_seeking() {
        let playback: CurrentPlaybackContext = serde_json::from_value(json!({
            "device":{"id":"d","name":"desk","type":"Computer","volume_percent":73,
             "is_private_session":false,"is_active":true,"is_restricted":true},
            "repeat_state":"off","shuffle_state":false,"context":null,"timestamp":0,
            "progress_ms":1700,"is_playing":true,"currently_playing_type":"unknown",
            "item":{"private":"untrusted"},"actions":{"disallows":{"seeking":true}}
        }))
        .unwrap();
        let state = PlayerState {
            playback: Some(playback),
            ..PlayerState::default()
        };
        let data = snapshot(&state.current_playback().unwrap());
        assert_eq!(data.position_ms, Some(1700));
        assert_eq!(data.duration_ms, None);
        assert_eq!(data.volume_percent, Some(73));
        assert!(!data.can_set_volume && !data.can_seek);
        assert!(!serde_json::to_string(&data).unwrap().contains("untrusted"));
    }
}
