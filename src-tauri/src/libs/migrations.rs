use sqlx::{Connection, SqliteConnection};

use super::error::AnyResult;
use super::track::normalize_album_artist_sort;

/// Apply all SQLite schema migrations and any interleaved Rust data backfills.
pub async fn run_migrations(connection: &mut SqliteConnection) -> AnyResult<()> {
    let migrator = sqlx::migrate!("src/migrations");

    // Apply migrations up through 04 (adds album_artist_sort column + album_artist index)
    migrator.run_direct(Some(4), connection, false).await?;

    // Backfill album_artist_sort for pre-existing rows using the same normalization as scans
    backfill_album_artist_sort(connection).await?;

    // Apply any subsequent migrations (05+)
    migrator.run_direct(None, connection, false).await?;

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
