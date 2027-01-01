pub mod cover;
pub mod database;
pub mod error;
pub mod events;
pub mod init;
pub mod migrations;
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
#[path = "./tests/cover_test.rs"]
mod cover_test;

#[cfg(test)]
#[path = "./tests/database_tests.rs"]
mod database_tests;

#[cfg(test)]
#[path = "./tests/track_test.rs"]
mod track_test;
