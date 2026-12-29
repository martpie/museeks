use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection, sqlite};
use std::path::PathBuf;

use super::database::DB;
use super::migrations::{CURRENT_SCAN_VERSION, ScanChange, get_scan_status, run_migrations};
use super::track::{Artist, Track};

/** ----------------------------------------------------------------------------
 * Test data
 * -------------------------------------------------------------------------- */

fn sample_track_1() -> Track {
    Track {
        id: "1".to_string(),
        path: "/music/artist1/album1/track1.mp3".to_string(),
        title: "Song One".to_string(),
        album: "Album One".to_string(),
        album_artist: "A Perfect Circle".to_string(),
        album_artist_sort: "Perfect Circle, A".to_string(),
        artists: vec!["A Perfect Circle".to_string()],
        genres: vec!["Pop".to_string(), "Rock".to_string()],
        year: Some(2023),
        duration: 210,
        track_no: Some(1),
        track_of: Some(10),
        disk_no: Some(1),
        disk_of: Some(1),
        is_compilation: false,
    }
}

fn sample_track_2() -> Track {
    Track {
        id: "2".to_string(),
        path: "/music/artist2/album2/track2.mp3".to_string(),
        title: "Song Two".to_string(),
        album: "Album Two".to_string(),
        album_artist: "The Beatles".to_string(),
        album_artist_sort: "Beatles, The".to_string(),
        artists: vec!["The Beatles".to_string()],
        genres: vec!["Jazz".to_string()],
        year: None,
        duration: 180,
        track_no: None,
        track_of: None,
        disk_no: None,
        disk_of: None,
        is_compilation: false,
    }
}

fn sample_track_3() -> Track {
    Track {
        id: "3".to_string(),
        path: "/music/artist3/album3/track3.mp3".to_string(),
        title: "Song Three".to_string(),
        album: "Album Three".to_string(),
        album_artist: "#1 Artist".to_string(),
        album_artist_sort: "#1 Artist".to_string(),
        artists: vec!["#1 Artist".to_string()],
        genres: vec!["Hip-Hop".to_string()],
        year: Some(2022),
        duration: 240,
        track_no: Some(3),
        track_of: Some(12),
        disk_no: Some(1),
        disk_of: Some(2),
        is_compilation: false,
    }
}

fn sample_track_beatles_secondary_sort() -> Track {
    Track {
        id: "artist-b-2".to_string(),
        path: "/music/b2.mp3".to_string(),
        title: "Track B2".to_string(),
        album: "Album B".to_string(),
        album_artist: "The Beatles".to_string(),
        album_artist_sort: "Beatles".to_string(),
        artists: vec!["The Beatles".to_string()],
        genres: vec!["Rock".to_string()],
        year: Some(2024),
        duration: 180,
        track_no: Some(1),
        track_of: Some(1),
        disk_no: Some(1),
        disk_of: Some(1),
        is_compilation: false,
    }
}

fn sample_track_compilation() -> Track {
    Track {
        id: "artist-compilation".to_string(),
        path: "/music/compilation.mp3".to_string(),
        title: "Track C".to_string(),
        album: "Compilation".to_string(),
        album_artist: "Various Artists".to_string(),
        album_artist_sort: "Various Artists".to_string(),
        artists: vec!["Various Artists".to_string()],
        genres: vec![],
        year: Some(2024),
        duration: 180,
        track_no: Some(1),
        track_of: Some(1),
        disk_no: Some(1),
        disk_of: Some(1),
        is_compilation: true,
    }
}

async fn get_test_db() -> DB {
    let options = SqliteConnectOptions::new()
        .in_memory(true)
        .auto_vacuum(sqlite::SqliteAutoVacuum::Incremental);

    let mut connection = SqliteConnection::connect_with(&options).await.unwrap();

    run_migrations(&mut connection)
        .await
        .expect("Failed to run migrations");

    DB { connection }
}

/** ----------------------------------------------------------------------------
 * Integration Test - Tracks
 * -------------------------------------------------------------------------- */

#[tokio::test]
async fn test_tracks_db() {
    let mut db = get_test_db().await;

    // Table should be empty by default
    let mut all_tracks = db.get_all_tracks().await.unwrap();
    assert!(all_tracks.is_empty());

    // Testing insertion of tracks in the DB
    db.insert_tracks(vec![sample_track_1(), sample_track_2(), sample_track_3()])
        .await
        .unwrap();
    all_tracks = db.get_all_tracks().await.unwrap();
    assert!(all_tracks.len() == 3);

    // Inserting a track with the same ID should fail
    assert!(db.insert_tracks(vec![sample_track_1()]).await.is_err());

    // DB.get_tracks should return the track ordered by IDs, and ignored inexisting tracks
    let mut tracks = db
        .get_tracks(&vec!["3".to_string(), "2".to_string()])
        .await
        .unwrap();
    assert_eq!(tracks, vec![sample_track_3(), sample_track_2()]);

    // Test update
    let mut track_to_update = sample_track_2();
    track_to_update.title = "Song Two Point Five".to_string();
    db.update_track(track_to_update).await.unwrap();
    tracks = db.get_tracks(&vec!["2".to_string()]).await.unwrap();
    let mut expected = sample_track_2();
    expected.title = "Song Two Point Five".to_string();
    assert_eq!(tracks, vec![expected]);

    // Test deletion
    db.remove_tracks(&vec!["2".to_string()]).await.unwrap();
    all_tracks = db.get_all_tracks().await.unwrap();
    assert_eq!(all_tracks, vec![sample_track_1(), sample_track_3()]);
}

/** ----------------------------------------------------------------------------
 * Integration Test - Artists Sorting
 * -------------------------------------------------------------------------- */

#[tokio::test]
async fn test_get_artists_uses_sort_as_and_excludes_compilations() {
    let mut db = get_test_db().await;

    db.insert_tracks(vec![
        sample_track_1(),
        sample_track_2(),
        // Duplicate display artist with a lexicographically lower sort key.
        sample_track_beatles_secondary_sort(),
        // Compilation artists must be excluded from get_artists.
        sample_track_compilation(),
        sample_track_3(),
    ])
    .await
    .unwrap();

    let artists: Vec<Artist> = db.get_artists().await.unwrap();

    assert_eq!(artists.len(), 3);
    assert!(
        artists
            .iter()
            .all(|artist| artist.label != "Various Artists")
    );

    // Order is based on sort_as and groups symbols after A-Z labels.
    assert_eq!(artists[0].label, "The Beatles");
    assert_eq!(artists[0].sort_as, "Beatles");

    assert_eq!(artists[1].label, "A Perfect Circle");
    assert_eq!(artists[1].sort_as, "Perfect Circle, A");

    assert_eq!(artists[2].label, "#1 Artist");
    assert_eq!(artists[2].sort_as, "#1 Artist");
}

#[tokio::test]
async fn test_get_artists_accent_folding_and_min_sensitivity() {
    let mut db = get_test_db().await;

    let make_track = |id: &str, artist: &str, sort_as: &str| Track {
        id: id.to_string(),
        path: format!("/music/{id}.mp3"),
        title: format!("Title {id}"),
        album: "Album".to_string(),
        album_artist: artist.to_string(),
        album_artist_sort: sort_as.to_string(),
        artists: vec![artist.to_string()],
        genres: vec![],
        year: None,
        duration: 180,
        track_no: None,
        track_of: None,
        disk_no: None,
        disk_of: None,
        is_compilation: false,
    };

    db.insert_tracks(vec![
        // Accented artist should sort under E between Ed Sheeran and Elton John
        make_track("1", "Elton John", "Elton John"),
        make_track("2", "Édith Piaf", "Édith Piaf"),
        make_track("3", "Ed Sheeran", "Ed Sheeran"),
        // Empty/whitespace sort_as on one track must not override a valid sort_as
        make_track("4", "The Beatles", "   "),
        make_track("5", "The Beatles", "Beatles"),
        // Case-insensitive min() should pick "abba" over "Zebra"
        make_track("6", "Mixed Case", "Zebra"),
        make_track("7", "Mixed Case", "abba"),
        // Digits & non-Latin scripts go into the "#" bucket after A-Z
        make_track("8", "50 Cent", "50 Cent"),
        make_track("9", "東京事変", "東京事変"),
    ])
    .await
    .unwrap();

    let artists = db.get_artists().await.unwrap();
    let labels: Vec<&str> = artists.iter().map(|a| a.label.as_str()).collect();

    assert_eq!(
        labels,
        vec![
            "Mixed Case",
            "The Beatles",
            "Ed Sheeran",
            "Édith Piaf",
            "Elton John",
            "50 Cent",
            "東京事変",
        ]
    );
    assert_eq!(artists[0].sort_as, "abba");
    assert_eq!(artists[0].grouping_label, "A");
    assert_eq!(artists[1].sort_as, "Beatles");
    assert_eq!(artists[1].grouping_label, "B");
    assert_eq!(artists[3].grouping_label, "E");
    assert_eq!(artists[5].grouping_label, "#");
    assert_eq!(artists[6].grouping_label, "#");
}

#[tokio::test]
async fn test_update_track_normalizes_empty_and_padded_album_artist_sort() {
    let mut db = get_test_db().await;
    db.insert_tracks(vec![sample_track_2()]).await.unwrap();

    // Clearing album_artist_sort to empty/whitespace recomputes normalized value
    let mut cleared = sample_track_2();
    cleared.album_artist = "The Strokes".to_string();
    cleared.album_artist_sort = "   ".to_string();
    let updated = db.update_track(cleared).await.unwrap();
    assert_eq!(updated.album_artist_sort, "Strokes");

    let fetched = db.get_tracks(&vec!["2".to_string()]).await.unwrap();
    assert_eq!(fetched[0].album_artist_sort, "Strokes");

    // Custom sort key is trimmed on save
    let mut custom = fetched[0].clone();
    custom.album_artist_sort = "  Strokes, The  ".to_string();
    let updated_custom = db.update_track(custom).await.unwrap();
    assert_eq!(updated_custom.album_artist_sort, "Strokes, The");
}

#[tokio::test]
async fn test_migration_04_backfills_album_artist_sort() {
    let options = SqliteConnectOptions::new().in_memory(true);
    let mut connection = SqliteConnection::connect_with(&options).await.unwrap();

    // Apply migrations 01..03 to simulate an existing DB before migration 04
    sqlx::migrate!("src/migrations")
        .run_direct(Some(3), &mut connection, false)
        .await
        .unwrap();

    for (id, artist) in [
        ("pre-1", "The Beatles"),
        ("pre-2", "-M-"),
        ("pre-3", "50 Cent"),
        ("pre-4", "   "),
    ] {
        sqlx::query(
            "INSERT INTO tracks (id, path, title, album, album_artist, artists, genres, duration, is_compilation)
             VALUES (?, ?, 'Song', 'Album', ?, '[]', '[]', 200, 0)",
        )
        .bind(id)
        .bind(format!("/music/{id}.mp3"))
        .bind(artist)
        .execute(&mut connection)
        .await
        .unwrap();
    }

    // Run full migration pipeline (migration 04 + Rust backfill)
    run_migrations(&mut connection).await.unwrap();

    let get_sort = async |conn: &mut SqliteConnection, id: &str| -> String {
        sqlx::query_scalar("SELECT album_artist_sort FROM tracks WHERE id = ?")
            .bind(id)
            .fetch_one(conn)
            .await
            .unwrap()
    };

    assert_eq!(get_sort(&mut connection, "pre-1").await, "Beatles");
    assert_eq!(get_sort(&mut connection, "pre-2").await, "M-");
    assert_eq!(get_sort(&mut connection, "pre-3").await, "50 Cent");
    assert_eq!(get_sort(&mut connection, "pre-4").await, "");

    // A manual edit is preserved and a second run_migrations call is a no-op
    sqlx::query("UPDATE tracks SET album_artist_sort = 'Beatles, The' WHERE id = 'pre-1'")
        .execute(&mut connection)
        .await
        .unwrap();

    run_migrations(&mut connection).await.unwrap();
    assert_eq!(get_sort(&mut connection, "pre-1").await, "Beatles, The");

    // Existing DB with tracks stays at version 0 (dirty) until a metadata refresh
    let status = get_scan_status(&mut connection).await.unwrap();
    assert_eq!(status.version, 0);
    assert_eq!(status.current_version, CURRENT_SCAN_VERSION);
    assert_eq!(status.pending_changes, vec![ScanChange::_04_add_album_artist_sort_column]);
}

#[tokio::test]
async fn test_fresh_db_sets_current_scan_version() {
    let mut db = get_test_db().await;
    let fresh = db.get_scan_status().await.unwrap();
    assert_eq!(fresh.version, CURRENT_SCAN_VERSION);
    assert!(fresh.pending_changes.is_empty());

    // Simulating an outdated DB and clearing it after refresh
    db.set_scan_version(0).await.unwrap();
    let outdated = db.get_scan_status().await.unwrap();
    assert_eq!(outdated.version, 0);
    assert_eq!(
        outdated.pending_changes,
        vec![ScanChange::_04_add_album_artist_sort_column]
    );

    db.set_scan_version(CURRENT_SCAN_VERSION).await.unwrap();
    let refreshed = db.get_scan_status().await.unwrap();
    assert_eq!(refreshed.version, CURRENT_SCAN_VERSION);
    assert!(refreshed.pending_changes.is_empty());
}

/** ----------------------------------------------------------------------------
 * Integration Test - Playlists
 * -------------------------------------------------------------------------- */

#[tokio::test]
async fn test_playlists_db() {
    let mut db = get_test_db().await;

    // Tables should be empty by default
    let mut all_playlists = db.get_all_playlists().await.unwrap();
    assert!(all_playlists.is_empty());

    let all_tracks = db.get_all_tracks().await.unwrap();
    assert!(all_tracks.is_empty());
    db.insert_tracks(vec![sample_track_1(), sample_track_2(), sample_track_3()])
        .await
        .unwrap();

    // Test insertion + order
    let playlist_a = db
        .create_playlist(
            "Playlist A".to_string(),
            vec![
                sample_track_1().id,
                sample_track_3().id,
                sample_track_2().id,
                sample_track_1().id,
            ],
            Some(PathBuf::from("/tmp/playlist_a".to_string())),
        )
        .await
        .unwrap();
    db.create_playlist("Playlist b".to_string(), vec![], None)
        .await
        .unwrap();

    all_playlists = db.get_all_playlists().await.unwrap();
    assert_eq!(
        all_playlists
            .into_iter()
            .map(|playlist| playlist.name)
            .collect::<Vec<String>>(),
        vec!["Playlist A".to_string(), "Playlist b".to_string()]
    );

    // Test tracks update
    db.set_playlist_tracks(
        &playlist_a.id,
        vec![sample_track_3().id, sample_track_2().id],
    )
    .await
    .unwrap();
    let mut playlist = db.get_playlist(&playlist_a.id).await.unwrap();
    assert!(playlist.is_some());
    assert_eq!(
        playlist.unwrap().tracks,
        vec!["3".to_string(), "2".to_string()]
    );

    // Test rename
    db.rename_playlist(&playlist_a.id, "My Playlist".to_string())
        .await
        .unwrap();
    playlist = db.get_playlist(&playlist_a.id).await.unwrap();
    assert!(playlist.is_some());
    assert_eq!(playlist.unwrap().name, "My Playlist".to_string());

    // Test deletion
    db.delete_playlist(&playlist_a.id).await.unwrap();
    all_playlists = db.get_all_playlists().await.unwrap();
    assert_eq!(
        all_playlists
            .into_iter()
            .map(|playlist| playlist.name)
            .collect::<Vec<String>>(),
        vec!["Playlist b".to_string()]
    );
}
