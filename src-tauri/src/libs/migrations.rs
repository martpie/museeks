use serde::{Deserialize, Serialize};
use sqlx::{Connection, SqliteConnection};
use ts_rs::TS;

use super::error::AnyResult;
use super::track::normalize_album_artist_sort;

/// Identifies a scanner improvement that existing libraries benefit from re-scanning.
/// Adding a variant here requires adding its translated label in `src/lib/scan-versions.ts`.
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub enum ScanChange {
    /// Migration 04: `ALBUMARTISTSORT` / `ARTISTSORT` tags for better artist sorting
    #[serde(rename = "04_add_album_artist_sort_column")]
    _04_add_album_artist_sort_column,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub struct ScanStatus {
    pub version: u32,
    pub current_version: u32,
    pub pending_changes: Vec<ScanChange>,
}

/// Ordered history of scanner changes (version -> change).
/// Bump `CURRENT_SCAN_VERSION` whenever a new entry is appended.
const SCAN_CHANGES: &[(u32, ScanChange)] = &[
    // Migration 04: album_artist_sort column + ALBUMARTISTSORT / ARTISTSORT tags
    (1, ScanChange::_04_add_album_artist_sort_column),
];

pub const CURRENT_SCAN_VERSION: u32 = 1;

const SCAN_VERSION_KEY: &str = "scan_version";

pub async fn get_scan_version(connection: &mut SqliteConnection) -> AnyResult<u32> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM app_meta WHERE key = ?")
        .bind(SCAN_VERSION_KEY)
        .fetch_optional(connection)
        .await?;

    Ok(value.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0))
}

pub async fn get_scan_status(connection: &mut SqliteConnection) -> AnyResult<ScanStatus> {
    let version = get_scan_version(connection).await?;
    let pending_changes = SCAN_CHANGES
        .iter()
        .filter(|(change_version, _)| *change_version > version)
        .map(|(_, change)| *change)
        .collect();

    Ok(ScanStatus {
        version,
        current_version: CURRENT_SCAN_VERSION,
        pending_changes,
    })
}

pub async fn set_scan_version(connection: &mut SqliteConnection, version: u32) -> AnyResult<()> {
    sqlx::query(
        "INSERT INTO app_meta (key, value)
         VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(SCAN_VERSION_KEY)
    .bind(version.to_string())
    .execute(connection)
    .await?;

    Ok(())
}

/// Apply all SQLite schema migrations and any interleaved Rust data backfills.
pub async fn run_migrations(connection: &mut SqliteConnection) -> AnyResult<()> {
    let migrator = sqlx::migrate!("src/migrations");

    let has_migrations_table: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations')",
    )
    .fetch_one(&mut *connection)
    .await?;

    let migration_04_already_applied = if has_migrations_table {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM _sqlx_migrations WHERE version = 4 AND success = 1)",
        )
        .fetch_one(&mut *connection)
        .await?
    } else {
        false
    };

    // Apply migrations up through 04 (adds album_artist_sort column + album_artist index)
    migrator.run_direct(Some(4), connection, false).await?;

    // Backfill album_artist_sort once when migration 04 is first applied,
    // avoiding a full table scan on every subsequent launch.
    if !migration_04_already_applied {
        backfill_album_artist_sort(connection).await?;
    }

    // Apply any subsequent migrations (05+, including app_meta table)
    migrator.run_direct(None, connection, false).await?;

    // Fresh / empty databases have no outdated tracks, so mark them as current
    // to avoid showing a "refresh recommended" notice on first install.
    let has_tracks: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM tracks)")
        .fetch_one(&mut *connection)
        .await?;

    if !has_tracks {
        set_scan_version(connection, CURRENT_SCAN_VERSION).await?;
    }

    Ok(())
}

/// Populate `album_artist_sort` for rows where it is still empty, relying on
/// `index_track_album_artist` (added in migration 04) for fast per-artist updates.
async fn backfill_album_artist_sort(connection: &mut SqliteConnection) -> AnyResult<()> {
    let distinct_artists: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT album_artist
         FROM tracks
         WHERE album_artist_sort = '' AND trim(album_artist) != ''",
    )
    .fetch_all(&mut *connection)
    .await?;

    if distinct_artists.is_empty() {
        return Ok(());
    }

    let mut tx = connection.begin().await?;

    for artist in &distinct_artists {
        let sort_as = normalize_album_artist_sort(artist);
        sqlx::query(
            "UPDATE tracks
             SET album_artist_sort = ?
             WHERE album_artist = ? AND album_artist_sort = ''",
        )
        .bind(sort_as)
        .bind(artist)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_scan_version_matches_latest_change() {
        let latest = SCAN_CHANGES.last().map(|(v, _)| *v).unwrap_or(0);
        assert_eq!(CURRENT_SCAN_VERSION, latest);
    }
}
