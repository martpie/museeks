pub mod audio;
pub mod database;
pub mod error;
pub mod events;
pub mod init;
pub mod migrations;
pub mod playback;
pub mod utils;

/**
 * Structs
 */
pub mod playlist;
pub mod track;

/**
 * Tests
 */
#[cfg(test)]
#[path = "./tests/audio_test.rs"]
mod audio_test;

#[cfg(test)]
#[path = "./tests/database_tests.rs"]
mod database_tests;

#[cfg(test)]
#[path = "./tests/playback_test.rs"]
mod playback_test;

#[cfg(test)]
#[path = "./tests/track_test.rs"]
mod track_test;
