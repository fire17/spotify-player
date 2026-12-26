//! Clock and transport math independent of the device API and UI refresh rate.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub uri: Option<String>,
    pub title: Option<String>,
    pub artists: Vec<String>,
    pub artwork: Option<String>,
    pub device_id: Option<String>,
    pub device_name: String,
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub playing: bool,
    pub volume_percent: Option<u8>,
    pub can_seek: bool,
    pub can_set_volume: bool,
}

impl Snapshot {
    /// Pass monotonic time since receiving this snapshot, not a wall-clock timestamp.
    #[must_use]
    pub fn position_at(&self, elapsed_ms: u64) -> Option<u64> {
        let position = self.position_ms?;
        let offset = if self.playing { elapsed_ms } else { 0 };
        Some(
            position
                .saturating_add(offset)
                .min(self.duration_ms.unwrap_or(u64::MAX)),
        )
    }

    /// Never issue an end-of-track seek, which could advance the queue.
    pub fn seek(&self, target: Seek) -> Result<u64, &'static str> {
        if !self.can_seek {
            return Err("seek_unavailable");
        }
        let duration = self
            .duration_ms
            .filter(|&n| n > 0)
            .ok_or("duration_unknown")?;
        let position = match target {
            Seek::Absolute(ms) => ms,
            Seek::Relative(delta) => self
                .position_ms
                .ok_or("position_unknown")?
                .saturating_add_signed(delta),
        };
        Ok(position.min(duration - 1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Seek {
    Absolute(u64),
    Relative(i64),
}

/// Offsets saturate. A malformed absolute value is an error, never a surprise mute.
pub fn volume(current: Option<u32>, value: i8, relative: bool) -> Result<u8, &'static str> {
    if relative {
        let n = current.filter(|&v| v <= 100).ok_or("volume_unavailable")?;
        return Ok(n.saturating_add_signed(i32::from(value)).min(100) as u8);
    }
    if !(0..=100).contains(&value) {
        return Err("volume_out_of_range");
    }
    Ok(value as u8)
}

/// A single consumer owns this clock. Late provider responses cannot rewind a
/// newer observation. A newer, intentional backward seek remains valid.
#[derive(Default)]
pub struct Timeline {
    latest: Option<(u64, u64, Option<Snapshot>)>,
}
impl Timeline {
    /// The adapter assigns a strictly increasing sequence before each request.
    pub fn observe(&mut self, sequence: u64, received_ms: u64, state: Option<Snapshot>) -> bool {
        if self
            .latest
            .as_ref()
            .is_some_and(|(last, _, _)| *last >= sequence)
        {
            return false;
        }
        self.latest = Some((sequence, received_ms, state));
        true
    }
    #[must_use]
    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.latest.as_ref()?.2.as_ref()
    }
    #[must_use]
    pub fn position_at(&self, now_ms: u64) -> Option<u64> {
        let (_, received, state) = self.latest.as_ref()?;
        state
            .as_ref()?
            .position_at(now_ms.saturating_sub(*received))
    }
}

/// A one-shot timer emits a pause intent only for the same playback device.
/// Hosts provide monotonic time and perform the actual I/O.
#[derive(Default)]
pub struct SleepTimer {
    deadline: Option<(u64, String)>,
}
impl SleepTimer {
    pub fn arm(&mut self, now_ms: u64, after_ms: u64, device_id: &str) -> Result<(), &'static str> {
        if device_id.is_empty() || after_ms == 0 {
            return Err("invalid_timer");
        }
        let deadline = now_ms.checked_add(after_ms).ok_or("invalid_timer")?;
        self.deadline = Some((deadline, device_id.to_owned()));
        Ok(())
    }
    pub fn cancel(&mut self) {
        self.deadline = None;
    }
    #[must_use]
    pub fn take_pause(&mut self, now_ms: u64, state: Option<&Snapshot>) -> bool {
        let Some((deadline, device)) = &self.deadline else {
            return false;
        };
        if now_ms < *deadline {
            return false;
        }
        let pause = state.is_some_and(|s| s.playing && s.device_id.as_ref() == Some(device));
        self.cancel();
        pause
    }
}
