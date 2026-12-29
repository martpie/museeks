use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, TS, strum::Display, strum::AsRefStr)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub enum IPCEvent<'a> {
    Unknown(&'a str),
    PlayerStateChanged,
    PlayerTimeUpdate,
    PlayerTrackEnded,
    PlayerError,
    LibraryScanProgress,
    GoToLibrary,
    GoToPlaylists,
    GoToSettings,
    JumpToPlayingTrack,
}
