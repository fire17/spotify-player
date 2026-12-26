//! Portable logic shared by Spotify adapters, apps and the local JSON bridge.
//! No network, account storage, device handles, global clocks or UI dependencies.

pub mod history;
pub mod library;
pub mod playback;
pub mod protocol;
