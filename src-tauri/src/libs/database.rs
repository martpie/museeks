use indexmap::IndexMap;
use itertools::Itertools;
use log::{info, warn};
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Connection, SqliteConnection};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ts_rs::TS;

use super::error::{AnyResult, MuseeksError};
use super::migrations::{self, CURRENT_SCAN_VERSION};
use super::playlist::Playlist;
use super::track::{
    Artist, Track, TrackGroup, fold_ascii, get_track_from_file, get_track_id_for_path,
    grouping_label_for, normalize_album_artist_sort,
};
use super::utils::{TimeLogger, scan_dirs};

const SQL_BATCH_SIZE: usize = 500;

/**
 * Scan progress
 */
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub struct ScanProgress {
    pub current: usize,
    pub total: usize,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub struct ScanResult {
    pub track_count: usize,
    pub track_failures: usize,
    pub playlist_count: usize,
    pub playlist_failures: usize,
}

// Single source of truth for supported audio formats (extension, MIME type).
// KEEP IN SYNC with Tauri's file associations in tauri.conf.json
pub const SUPPORTED_AUDIO_FORMATS: [(&str, &str); 9] = [
    ("mp3", "audio/mpeg"), /* mp3 / mp4 */
    ("aac", "audio/aac"),
    ("m4a", "audio/mp4"),
    ("3gp", "audio/3gpp"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"), /* Opus */
    ("opus", "audio/opus"),
    ("flac", "audio/flac"), /* Flac */
    ("weba", "audio/webm"), /* Web media */
];

// Derived at compile time from SUPPORTED_AUDIO_FORMATS
pub const SUPPORTED_TRACKS_EXTENSIONS: [&str; 9] = {
    let mut exts = [""; 9];
    let mut i = 0;
    while i < 9 {
        exts[i] = SUPPORTED_AUDIO_FORMATS[i].0;
        i += 1;
    }
    exts
};

pub const SUPPORTED_PLAYLISTS_EXTENSIONS: [&str; 1] = ["m3u"];

/** ----------------------------------------------------------------------------
 * Databases
 * exposes databases for tracks and playlists
 * * -------------------------------------------------------------------------- */

pub struct DB {
    pub connection: SqliteConnection,
}

impl DB {
    /** Get only the IDs of all tracks in the database */
    pub async fn get_all_track_ids(&mut self) -> AnyResult<Vec<String>> {
        let ids = sqlx::query_scalar("SELECT id FROM tracks")
            .fetch_all(&mut self.connection)
            .await?;
        Ok(ids)
    }

    /**
     * Get only the file paths of all tracks in the database (cheaper than get_all_tracks)
     */
    pub async fn get_all_track_paths(&mut self) -> AnyResult<Vec<String>> {
        let paths = sqlx::query_scalar("SELECT path FROM tracks")
            .fetch_all(&mut self.connection)
            .await?;
        Ok(paths)
    }

    /**
     * Get all the tracks (and their content) from the database
     */
    pub async fn get_all_tracks(&mut self) -> AnyResult<Vec<Track>> {
        let tracks = sqlx::query_as::<_, Track>("SELECT * FROM tracks")
            .fetch_all(&mut self.connection)
            .await?;
        Ok(tracks)
    }

    /**
     * Get tracks (and their content) given a set of document IDs.
     * Results are returned in the same order as the requested IDs.
     * Duplicate IDs are deduplicated and missing IDs are skipped.
     * Queries are batched to avoid SQLite parameter limits on large ID lists.
     */
    pub async fn get_tracks(&mut self, track_ids: &[String]) -> AnyResult<Vec<Track>> {
        if track_ids.is_empty() {
            return Ok(vec![]);
        }

        let unique_ids: Vec<&String> = track_ids.iter().unique().collect();
        let mut tracks_by_id: HashMap<String, Track> = HashMap::with_capacity(unique_ids.len());

        for chunk in unique_ids.chunks(SQL_BATCH_SIZE) {
            let in_placeholders = chunk.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
            let sql = format!("SELECT * FROM tracks WHERE id IN ({})", in_placeholders);

            let mut query = sqlx::query_as::<_, Track>(sqlx::AssertSqlSafe(sql.as_str()));
            for id in chunk {
                query = query.bind(*id);
            }

            for track in query.fetch_all(&mut self.connection).await? {
                tracks_by_id.insert(track.id.clone(), track);
            }
        }

        // Reorder tracks to match the requested ID order.
        // tracks_by_id.remove() returns None for already-removed (duplicate) IDs,
        // which handles deduplication without a separate seen-set.
        let mut ordered = Vec::with_capacity(tracks_by_id.len());
        for id in track_ids {
            if let Some(track) = tracks_by_id.remove(id) {
                ordered.push(track);
            }
        }

        Ok(ordered)
    }

    /**
     * Get a single track by ID
     */
    pub async fn get_track(&mut self, track_id: &str) -> AnyResult<Option<Track>> {
        let track = sqlx::query_as::<_, Track>("SELECT * FROM tracks WHERE id = ?")
            .bind(track_id)
            .fetch_optional(&mut self.connection)
            .await?;

        Ok(track)
    }

    /**
     * Get tracks (and their content) given a set of document IDs
     */
    pub async fn update_track(&mut self, mut track: Track) -> AnyResult<Track> {
        let trimmed_sort = track.album_artist_sort.trim();
        track.album_artist_sort = if trimmed_sort.is_empty() {
            normalize_album_artist_sort(&track.album_artist)
        } else {
            trimmed_sort.to_string()
        };

        sqlx::query(
            r#"
            UPDATE tracks SET
                path = ?,
                title = ?,
                album = ?,
                album_artist = ?,
                album_artist_sort = ?,
                artists = ?,
                genres = ?,
                year = ?,
                duration = ?,
                track_no = ?,
                track_of = ?,
                disk_no = ?,
                disk_of = ?,
                is_compilation = ?
            WHERE id = ?
            "#,
        )
        .bind(&track.path)
        .bind(&track.title)
        .bind(&track.album)
        .bind(&track.album_artist)
        .bind(&track.album_artist_sort)
        .bind(json!(&track.artists))
        .bind(json!(&track.genres))
        .bind(track.year)
        .bind(track.duration)
        .bind(track.track_no)
        .bind(track.track_of)
        .bind(track.disk_no)
        .bind(track.disk_of)
        .bind(track.is_compilation)
        .bind(&track.id)
        .execute(&mut self.connection)
        .await?;

        Ok(track)
    }

    /** Delete multiple tracks by ID, and prune them from any playlist referencing them */
    pub async fn remove_tracks(&mut self, track_ids: &[String]) -> AnyResult<()> {
        if track_ids.is_empty() {
            return Ok(());
        }

        let removed_set: HashSet<&str> = track_ids.iter().map(String::as_str).collect();
        let mut tx = self.connection.begin().await?;

        for chunk in track_ids.chunks(SQL_BATCH_SIZE) {
            let placeholders = chunk.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
            let query = format!("DELETE FROM tracks WHERE id IN ({})", placeholders);

            let mut query_builder = sqlx::query(sqlx::AssertSqlSafe(query.as_str()));
            for id in chunk {
                query_builder = query_builder.bind(id);
            }

            query_builder.execute(&mut *tx).await?;
        }

        let playlists = sqlx::query_as::<_, Playlist>("SELECT * FROM playlists")
            .fetch_all(&mut *tx)
            .await?;

        for playlist in playlists {
            if playlist
                .tracks
                .iter()
                .any(|id| removed_set.contains(id.as_str()))
            {
                let remaining: Vec<String> = playlist
                    .tracks
                    .into_iter()
                    .filter(|id| !removed_set.contains(id.as_str()))
                    .collect();

                sqlx::query("UPDATE playlists SET tracks = ? WHERE id = ?")
                    .bind(json!(&remaining))
                    .bind(&playlist.id)
                    .execute(&mut *tx)
                    .await?;
            }
        }

        tx.commit().await?;

        Ok(())
    }

    /**
     * Insert multiple tracks in the DB, will fail in case there is a duplicate
     * unique key (like track.path)
     */
    pub async fn insert_tracks(&mut self, tracks: Vec<Track>) -> AnyResult<()> {
        let mut tx = self.connection.begin().await?;

        for track in tracks {
            sqlx::query(
                r#"
                INSERT INTO tracks (
                    id,
                    path,
                    title,
                    album,
                    album_artist,
                    album_artist_sort,
                    artists,
                    genres,
                    year,
                    duration,
                    track_no,
                    track_of,
                    disk_no,
                    disk_of,
                    is_compilation
                ) VALUES (
                    ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?
                )
                "#,
            )
            .bind(&track.id)
            .bind(&track.path)
            .bind(&track.title)
            .bind(&track.album)
            .bind(&track.album_artist)
            .bind(&track.album_artist_sort)
            .bind(json!(&track.artists))
            .bind(json!(&track.genres))
            .bind(track.year)
            .bind(track.duration)
            .bind(track.track_no)
            .bind(track.track_of)
            .bind(track.disk_no)
            .bind(track.disk_of)
            .bind(track.is_compilation)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    /**
     * Upsert a list of tracks in the database.
     * Inserts new tracks and updates existing ones (matched by ID).
     */
    pub async fn update_tracks(&mut self, tracks: Vec<Track>) -> AnyResult<()> {
        let mut tx = self.connection.begin().await?;

        for track in tracks {
            sqlx::query(
                r#"
                INSERT INTO tracks (
                    id,
                    path,
                    title,
                    album,
                    album_artist,
                    album_artist_sort,
                    artists,
                    genres,
                    year,
                    duration,
                    track_no,
                    track_of,
                    disk_no,
                    disk_of,
                    is_compilation
                ) VALUES (
                    ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?
                )
                ON CONFLICT(id) DO UPDATE SET
                    path = excluded.path,
                    title = excluded.title,
                    album = excluded.album,
                    album_artist = excluded.album_artist,
                    album_artist_sort = excluded.album_artist_sort,
                    artists = excluded.artists,
                    genres = excluded.genres,
                    year = excluded.year,
                    duration = excluded.duration,
                    track_no = excluded.track_no,
                    track_of = excluded.track_of,
                    disk_no = excluded.disk_no,
                    disk_of = excluded.disk_of,
                    is_compilation = excluded.is_compilation
                "#,
            )
            .bind(&track.id)
            .bind(&track.path)
            .bind(&track.title)
            .bind(&track.album)
            .bind(&track.album_artist)
            .bind(&track.album_artist_sort)
            .bind(json!(&track.artists))
            .bind(json!(&track.genres))
            .bind(track.year)
            .bind(track.duration)
            .bind(track.track_no)
            .bind(track.track_of)
            .bind(track.disk_no)
            .bind(track.disk_of)
            .bind(track.is_compilation)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    /**
     * Get the list of artists registered in the database, excluding compilation tracks.
     */
    pub async fn get_artists(&mut self) -> AnyResult<Vec<Artist>> {
        let mut result = sqlx::query_as::<_, Artist>(
            "SELECT
                album_artist AS label,
                COALESCE(
                    min(NULLIF(trim(album_artist_sort), '') COLLATE NOCASE),
                    album_artist
                ) AS sort_as
            FROM tracks
            WHERE is_compilation = 0
            GROUP BY album_artist;",
        )
        .fetch_all(&mut self.connection)
        .await?;

        for artist in &mut result {
            let folded_sort = fold_ascii(artist.sort_as.trim());
            artist.grouping_label = grouping_label_for(&folded_sort);
        }

        // Sort in Rust with ASCII folding so accented Latin characters (e.g. "Édith Piaf")
        // sort alongside their base letters (A-Z) instead of falling into the "#" bucket.
        result.sort_by_cached_key(|artist| {
            let folded_sort = fold_ascii(artist.sort_as.trim());
            let bucket = u8::from(artist.grouping_label == "#");

            (
                bucket,
                folded_sort,
                fold_ascii(&artist.label),
                artist.label.clone(),
            )
        });

        Ok(result)
    }

    /**
     * Returns true if any tracks are flagged as compilations.
     */
    pub async fn has_compilations(&mut self) -> AnyResult<bool> {
        let result: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM tracks WHERE is_compilation = 1)")
                .fetch_one(&mut self.connection)
                .await?;

        Ok(result)
    }

    /**
     * Get all tracks for a given artist, excluding compilation tracks.
     */
    pub async fn get_artist_tracks(&mut self, artist: String) -> AnyResult<Vec<TrackGroup>> {
        let tracks = sqlx::query_as::<_, Track>(
            "SELECT * FROM tracks WHERE album_artist = ? AND is_compilation = 0 ORDER BY album, disk_no, track_no",
        )
        .bind(&artist)
        .fetch_all(&mut self.connection)
        .await?;

        let mut groups: IndexMap<String, Vec<Track>> = IndexMap::new();

        for item in tracks {
            groups.entry(item.album.clone()).or_default().push(item);
        }

        let mut track_groups = groups
            .into_iter()
            .map(|(album, tracks)| TrackGroup {
                label: album,
                genres: tracks
                    .iter()
                    .flat_map(|s| &s.genres)
                    .cloned()
                    .unique()
                    .collect(),
                duration: tracks.iter().map(|t| t.duration).sum(),
                year: tracks.first().and_then(|t| t.year),
                tracks,
            })
            .collect::<Vec<TrackGroup>>();

        // Sort by group year, we only use the first track's year and different
        // tracks can have different years. If no year is provided, put the group
        // at the end, as it's probably a library management issue, and we want
        // clean lists!
        track_groups.sort_by_key(|group| group.year.unwrap_or(u16::MAX));

        Ok(track_groups)
    }

    /**
     * Get all compilation albums, grouped by album name, sorted by year.
     */
    pub async fn get_compilation_albums(&mut self) -> AnyResult<Vec<TrackGroup>> {
        let tracks = sqlx::query_as::<_, Track>(
            "SELECT * FROM tracks WHERE is_compilation = 1 ORDER BY album, disk_no, track_no",
        )
        .fetch_all(&mut self.connection)
        .await?;

        let mut groups: IndexMap<String, Vec<Track>> = IndexMap::new();

        for item in tracks {
            groups.entry(item.album.clone()).or_default().push(item);
        }

        let mut track_groups = groups
            .into_iter()
            .map(|(album, tracks)| TrackGroup {
                label: album,
                genres: tracks
                    .iter()
                    .flat_map(|s| &s.genres)
                    .cloned()
                    .unique()
                    .collect(),
                duration: tracks.iter().map(|t| t.duration).sum(),
                year: tracks.first().and_then(|t| t.year),
                tracks,
            })
            .collect::<Vec<TrackGroup>>();

        track_groups.sort_by_key(|group| group.year.unwrap_or(u16::MAX));

        Ok(track_groups)
    }

    /** Get all the playlists (and their content) from the database */
    pub async fn get_all_playlists(&mut self) -> AnyResult<Vec<Playlist>> {
        let mut playlists = sqlx::query_as::<_, Playlist>("SELECT * FROM playlists ORDER BY name")
            .fetch_all(&mut self.connection)
            .await?;

        for playlist in &mut playlists {
            let folded = fold_ascii(playlist.name.trim());
            playlist.grouping_label = grouping_label_for(&folded);
        }

        // Sort alphabetically with ASCII folding so grouping_label and ordering stay in sync
        playlists.sort_by_cached_key(|playlist| {
            let folded = fold_ascii(playlist.name.trim());
            let bucket = u8::from(playlist.grouping_label == "#");

            (bucket, folded, playlist.name.clone())
        });

        Ok(playlists)
    }

    /** Get a single playlist by ID */
    pub async fn get_playlist(&mut self, playlist_id: &String) -> AnyResult<Option<Playlist>> {
        let mut playlist = sqlx::query_as::<_, Playlist>("SELECT * FROM playlists WHERE id = ?")
            .bind(playlist_id)
            .fetch_optional(&mut self.connection)
            .await?;

        if let Some(ref mut p) = playlist {
            p.grouping_label = grouping_label_for(&fold_ascii(p.name.trim()));
        }

        Ok(playlist)
    }

    /**
     * Create a playlist given a name and a set of track IDs.
     * Duplicate track IDs are deduplicated (first occurrence wins).
     */
    pub async fn create_playlist(
        &mut self,
        name: String,
        tracks_ids: Vec<String>,
        import_path: Option<PathBuf>,
    ) -> AnyResult<Playlist> {
        let playlist_path: Option<String> =
            import_path.map(|path| path.to_str().unwrap().to_string());

        let grouping_label = grouping_label_for(&fold_ascii(name.trim()));
        let playlist = Playlist {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            grouping_label,
            tracks: tracks_ids.into_iter().unique().collect(),
            import_path: playlist_path,
        };

        sqlx::query(
            r#"
            INSERT INTO playlists (id, name, tracks, import_path)
            VALUES (?, ?, ?, ?)
            "#,
        )
        .bind(&playlist.id)
        .bind(&playlist.name)
        .bind(json!(&playlist.tracks))
        .bind(&playlist.import_path)
        .execute(&mut self.connection)
        .await?;

        Ok(playlist)
    }

    /**
     * Set the tracks of a playlist given its ID and tracks IDs.
     * Duplicate track IDs are deduplicated (first occurrence wins).
     */
    pub async fn set_playlist_tracks(
        &mut self,
        id: &String,
        tracks: Vec<String>,
    ) -> AnyResult<Playlist> {
        let tracks: Vec<String> = tracks.into_iter().unique().collect();

        sqlx::query("UPDATE playlists SET tracks = ? WHERE id = ?")
            .bind(json!(&tracks))
            .bind(id)
            .execute(&mut self.connection)
            .await?;

        let mut playlist = sqlx::query_as::<_, Playlist>("SELECT * FROM playlists WHERE id = ?")
            .bind(id)
            .fetch_one(&mut self.connection)
            .await?;

        playlist.grouping_label = grouping_label_for(&fold_ascii(playlist.name.trim()));

        Ok(playlist)
    }

    /** Update a playlist name by ID */
    pub async fn rename_playlist(&mut self, id: &String, name: String) -> AnyResult<Playlist> {
        sqlx::query("UPDATE playlists SET name = ? WHERE id = ?")
            .bind(&name)
            .bind(id)
            .execute(&mut self.connection)
            .await?;

        let mut playlist = sqlx::query_as::<_, Playlist>("SELECT * FROM playlists WHERE id = ?")
            .bind(id)
            .fetch_one(&mut self.connection)
            .await?;

        playlist.grouping_label = grouping_label_for(&fold_ascii(playlist.name.trim()));

        Ok(playlist)
    }

    /** Delete a playlist by ID */
    pub async fn delete_playlist(&mut self, id: &String) -> AnyResult<()> {
        sqlx::query("DELETE FROM playlists WHERE id = ?")
            .bind(id)
            .execute(&mut self.connection)
            .await?;

        Ok(())
    }

    /** Delete all tracks and playlists from the database, and reset the scan version */
    pub async fn reset(&mut self) -> AnyResult<()> {
        sqlx::query("DELETE FROM tracks;")
            .execute(&mut self.connection)
            .await?;
        sqlx::query("DELETE FROM playlists;")
            .execute(&mut self.connection)
            .await?;
        sqlx::query("VACUUM;").execute(&mut self.connection).await?;
        self.set_scan_version(CURRENT_SCAN_VERSION).await?;

        Ok(())
    }

    /**
     * Scan the selected folders, extract all ID3 tags from them, and update the DB
     * accordingly. Also imports any M3U playlists found in the scanned directories.
     *
     * When `refresh` is true, existing tracks are updated in place and new ones inserted.
     * When `refresh` is false, only new tracks are inserted.
     */
    pub async fn scan_library<F>(
        &mut self,
        import_paths: &[PathBuf],
        refresh: bool,
        on_progress: F,
    ) -> AnyResult<ScanResult>
    where
        F: Fn(ScanProgress) + Send + Sync,
    {
        info!("Importing paths to library:");
        for path in import_paths {
            info!("  - {:?}", path)
        }

        let mut scan_result = ScanResult::default();

        // Scan all directories for valid files to be scanned and imported
        let mut track_paths = scan_dirs(import_paths, &SUPPORTED_TRACKS_EXTENSIONS);
        let scanned_paths_count = track_paths.len();

        // Remove files that are already in the DB (speedup scan + prevent duplicate errors)
        let existing_ids: HashSet<String> = if refresh {
            HashSet::new()
        } else {
            let existing_paths = self
                .get_all_track_paths()
                .await?
                .into_iter()
                .map(PathBuf::from)
                .collect::<HashSet<_>>();

            info!(
                "Skipping {} files that are already in the library",
                existing_paths.len()
            );
            track_paths.retain(|path| !existing_paths.contains(path));

            self.get_all_track_ids().await?.into_iter().collect()
        };

        info!("Found {} files to import", track_paths.len());
        info!(
            "{} tracks already imported (they will be skipped)",
            scanned_paths_count - track_paths.len()
        );

        // Setup progress tracking for the UI
        let progress = Arc::new(AtomicUsize::new(1));
        let total = track_paths.len();

        on_progress(ScanProgress { current: 0, total });

        // Let's get all tracks ID3
        info!("Importing ID3 tags from {} files", total);
        let scan_logger = TimeLogger::new("Scanned all id3 tags".into());

        let scanned_tracks = track_paths
            .par_iter()
            .map(|path| -> AnyResult<Track> {
                let p_current = progress.fetch_add(1, Ordering::SeqCst);

                if p_current % 200 == 0 || p_current == total {
                    info!("Processing tracks {:?}/{:?}", p_current, total);
                    on_progress(ScanProgress {
                        current: p_current,
                        total,
                    });
                }

                get_track_from_file(path)
            })
            .filter_map(Result::ok)
            .collect::<Vec<Track>>();

        let track_failures = track_paths.len() - scanned_tracks.len();

        // Deduplicate scanned track IDs against both the current batch and existing DB IDs
        // so symlinks pointing to an already-scanned file no longer collide on UUIDv3
        let mut seen_ids = existing_ids;
        let tracks: Vec<Track> = scanned_tracks
            .into_iter()
            .filter(|track| seen_ids.insert(track.id.clone()))
            .collect();

        scan_result.track_count = tracks.len();
        scan_result.track_failures = track_failures;
        info!("{} tracks successfully scanned", tracks.len());
        info!("{} tracks failed to be scanned", track_failures);

        scan_logger.complete();

        // Insert all tracks in the DB
        let db_insert_logger: TimeLogger = TimeLogger::new("Inserted tracks".into());

        if refresh {
            let refreshed_count = tracks.len();
            self.update_tracks(tracks).await?;
            if refreshed_count > 0 || self.get_all_track_paths().await?.is_empty() {
                self.set_scan_version(CURRENT_SCAN_VERSION).await?;
            }
        } else {
            self.insert_tracks(tracks).await?;
        }

        db_insert_logger.complete();

        // Now that all tracks are inserted, let's scan for playlists, and import them
        let mut playlist_paths = scan_dirs(import_paths, &SUPPORTED_PLAYLISTS_EXTENSIONS);

        // Ignore playlists that are already in the DB (speedup scan + prevent duplicate errors)
        let existing_playlists_paths = self
            .get_all_playlists()
            .await?
            .iter()
            .filter_map(|playlist| playlist.import_path.to_owned())
            .map(PathBuf::from)
            .collect::<HashSet<_>>();

        playlist_paths.retain(|path| !existing_playlists_paths.contains(path));

        info!("Found {} playlist(s) to import", playlist_paths.len());

        // Start scanning the content of the playlists and adding them to the DB
        for playlist_path in playlist_paths {
            let res: AnyResult<()> = async {
                let mut reader = m3u::Reader::open(&playlist_path)?;
                let playlist_dir_path = playlist_path.parent().ok_or_else(|| {
                    MuseeksError::IO(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "Playlist has no parent directory",
                    ))
                })?;

                let track_paths: Vec<PathBuf> = reader
                    .entries()
                    .filter_map(|entry| match entry.ok()? {
                        m3u::Entry::Path(path) => Some(playlist_dir_path.join(path)),
                        _ => None, // We don't support (yet?) URLs in playlists
                    })
                    .collect();

                // To avoid having to create a TrackByPath DB View,
                // let's guess the ID of the track with UUID::v3
                let candidate_track_ids = track_paths
                    .iter()
                    .flat_map(get_track_id_for_path)
                    .collect::<Vec<String>>();

                let playlist_name = playlist_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown playlist")
                    .to_owned();

                // Filter imported playlist entries to tracks present in the library DB
                let existing_tracks = self.get_tracks(&candidate_track_ids).await?;
                let existing_track_ids: HashSet<String> = existing_tracks
                    .into_iter()
                    .map(|track| track.id)
                    .collect();

                let track_ids: Vec<String> = candidate_track_ids
                    .into_iter()
                    .filter(|id| existing_track_ids.contains(id))
                    .unique()
                    .collect();

                if track_ids.len() != track_paths.len() {
                    warn!(
                        "Playlist track mismatch ({} from playlist, {} from library)",
                        track_paths.len(),
                        track_ids.len()
                    );
                }

                info!(
                    r#"Creating playlist "{}" ({} tracks)"#,
                    playlist_name,
                    track_ids.len()
                );

                self.create_playlist(playlist_name, track_ids, Some(playlist_path))
                    .await?;
                Ok(())
            }
            .await;

            match res {
                Ok(_) => {
                    scan_result.playlist_count += 1;
                }
                Err(err) => {
                    warn!("Failed to import playlist: {}", err);
                    scan_result.playlist_failures += 1;
                }
            }
        }

        Ok(scan_result)
    }

    /** Return the database's library scan status from `app_meta`. */
    pub async fn get_scan_status(&mut self) -> AnyResult<migrations::ScanStatus> {
        migrations::get_scan_status(&mut self.connection).await
    }

    /** Update the database's library scan version in `app_meta`. */
    pub async fn set_scan_version(&mut self, version: u32) -> AnyResult<()> {
        migrations::set_scan_version(&mut self.connection, version).await
    }
}

/** Write a list of tracks to an M3U playlist file, using paths relative to the playlist directory */
pub fn write_m3u_playlist(playlist_path: &Path, tracks: &[Track]) -> AnyResult<()> {
    let playlist_dir_path = playlist_path.parent().ok_or_else(|| {
        MuseeksError::IO(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Playlist path has no parent directory",
        ))
    })?;

    let entries = tracks
        .iter()
        .map(|track| {
            let entry_path = pathdiff::diff_paths(&track.path, playlist_dir_path)
                .unwrap_or_else(|| PathBuf::from(&track.path));
            m3u::path_entry(entry_path)
        })
        .collect::<Vec<m3u::Entry>>();

    let mut file = std::fs::File::create(playlist_path)?;
    let mut writer = m3u::Writer::new(&mut file);
    for entry in &entries {
        writer.write_entry(entry)?;
    }

    Ok(())
}
