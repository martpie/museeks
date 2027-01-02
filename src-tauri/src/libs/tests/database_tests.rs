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

#[tokio::test]
async fn test_playlist_track_ids_are_deduplicated() {
    let mut db = get_test_db().await;
    db.insert_tracks(vec![sample_track_1(), sample_track_2(), sample_track_3()])
        .await
        .unwrap();

    // create_playlist deduplicates duplicate track IDs (first occurrence wins)
    let playlist = db
        .create_playlist(
            "Dedup Test".to_string(),
            vec![
                "1".to_string(),
                "2".to_string(),
                "1".to_string(),
                "3".to_string(),
                "2".to_string(),
            ],
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        playlist.tracks,
        vec!["1".to_string(), "2".to_string(), "3".to_string()]
    );

    // set_playlist_tracks also deduplicates
    let updated = db
        .set_playlist_tracks(
            &playlist.id,
            vec![
                "3".to_string(),
                "1".to_string(),
                "3".to_string(),
                "2".to_string(),
                "1".to_string(),
            ],
        )
        .await
        .unwrap();
    assert_eq!(
        updated.tracks,
        vec!["3".to_string(), "1".to_string(), "2".to_string()]
    );

    // Verify persistence: reading back from DB also shows deduplicated tracks
    let fetched = db.get_playlist(&playlist.id).await.unwrap().unwrap();
    assert_eq!(
        fetched.tracks,
        vec!["3".to_string(), "1".to_string(), "2".to_string()]
    );
}

#[tokio::test]
async fn test_remove_tracks_handles_empty_list_and_prunes_playlists() {
    let mut db = get_test_db().await;
    db.insert_tracks(vec![sample_track_1(), sample_track_2(), sample_track_3()])
        .await
        .unwrap();

    db.remove_tracks(&[]).await.unwrap();
    assert_eq!(db.get_all_tracks().await.unwrap().len(), 3);

    let playlist = db
        .create_playlist(
            "Mixed".to_string(),
            vec!["1".to_string(), "2".to_string(), "3".to_string()],
            None,
        )
        .await
        .unwrap();

    db.remove_tracks(&["2".to_string()]).await.unwrap();

    let updated = db.get_playlist(&playlist.id).await.unwrap().unwrap();
    assert_eq!(updated.tracks, vec!["1".to_string(), "3".to_string()]);
}

#[tokio::test]
async fn test_get_tracks_handles_large_id_lists_and_preserves_order() {
    let mut db = get_test_db().await;

    let tracks: Vec<Track> = (0..600)
        .map(|i| Track {
            id: format!("id-{i}"),
            path: format!("/music/track-{i}.mp3"),
            title: format!("Track {i}"),
            album: "Big Album".to_string(),
            album_artist: "Artist".to_string(),
            album_artist_sort: "Artist".to_string(),
            artists: vec!["Artist".to_string()],
            genres: vec![],
            year: Some(2025),
            duration: 120,
            track_no: Some(i),
            track_of: Some(600),
            disk_no: Some(1),
            disk_of: Some(1),
            is_compilation: false,
        })
        .collect();

    db.insert_tracks(tracks).await.unwrap();

    let mut requested: Vec<String> = (0..600).rev().map(|i| format!("id-{i}")).collect();
    requested.push("id-599".to_string());
    requested.push("missing-id".to_string());

    let fetched = db.get_tracks(&requested).await.unwrap();
    assert_eq!(fetched.len(), 600);
    assert_eq!(fetched[0].id, "id-599");
    assert_eq!(fetched[599].id, "id-0");
}

#[tokio::test]
async fn test_playlist_mutations_populate_grouping_label() {
    let mut db = get_test_db().await;
    db.insert_tracks(vec![sample_track_1()]).await.unwrap();

    let playlist = db
        .create_playlist("Alpha".to_string(), vec![], None)
        .await
        .unwrap();
    assert_eq!(playlist.grouping_label, "A");

    let renamed = db
        .rename_playlist(&playlist.id, "Édith".to_string())
        .await
        .unwrap();
    assert_eq!(renamed.grouping_label, "E");

    let renamed_symbol = db
        .rename_playlist(&playlist.id, "99 Hits".to_string())
        .await
        .unwrap();
    assert_eq!(renamed_symbol.grouping_label, "#");

    let with_tracks = db
        .set_playlist_tracks(&playlist.id, vec![sample_track_1().id])
        .await
        .unwrap();
    assert_eq!(with_tracks.grouping_label, "#");
    assert_eq!(with_tracks.tracks, vec![sample_track_1().id]);
}

#[tokio::test]
async fn test_scan_library_handles_uppercase_symlinks_refresh_and_m3u_edge_cases() {
    use lofty::config::WriteOptions;
    use lofty::tag::{ItemKey, Tag, TagExt, TagType};
    use uuid::Uuid;

    fn write_mp3(path: &std::path::Path, title: Option<&str>) {
        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        let mut data = Vec::with_capacity(frame.len() * 2);
        data.extend_from_slice(&frame);
        data.extend_from_slice(&frame);
        std::fs::write(path, &data).unwrap();

        if let Some(title) = title {
            let mut tag = Tag::new(TagType::Id3v2);
            tag.insert_text(ItemKey::TrackTitle, title.to_string());
            tag.insert_text(ItemKey::TrackArtist, "Test Artist".to_string());
            tag.save_to_path(path, WriteOptions::default()).unwrap();
        }
    }

    let root = std::env::temp_dir().join(format!("museeks_scan_test_{}", Uuid::new_v4()));
    let lib_dir = root.join("library");
    let outside_dir = root.join("outside");
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::create_dir_all(&outside_dir).unwrap();

    let upper_mp3 = lib_dir.join("SONG.MP3");
    write_mp3(&upper_mp3, Some("Original Title"));

    let outside_mp3 = outside_dir.join("external.mp3");
    write_mp3(&outside_mp3, Some("External Song"));

    #[cfg(unix)]
    {
        let symlink_path = lib_dir.join("song_link.mp3");
        std::os::unix::fs::symlink(&upper_mp3, &symlink_path).unwrap();
    }

    let m3u_path = lib_dir.join("MIX.M3U");
    std::fs::write(
        &m3u_path,
        format!(
            "SONG.MP3\n{}\nmissing.mp3\n",
            outside_mp3.to_string_lossy()
        ),
    )
    .unwrap();

    let dir_named_m3u = lib_dir.join("folder.m3u");
    std::fs::create_dir_all(&dir_named_m3u).unwrap();

    #[cfg(unix)]
    let unreadable_m3u = {
        use std::os::unix::fs::PermissionsExt;
        let p = lib_dir.join("unreadable.m3u");
        std::fs::write(&p, "SONG.MP3\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
        p
    };

    let mut db = get_test_db().await;
    let first_scan = db
        .scan_library(&[lib_dir.clone()], false, |_| {})
        .await
        .unwrap();

    assert_eq!(first_scan.track_count, 1);
    assert_eq!(first_scan.track_failures, 0);
    assert_eq!(first_scan.playlist_count, 1);
    #[cfg(unix)]
    assert_eq!(first_scan.playlist_failures, 1);

    let playlists = db.get_all_playlists().await.unwrap();
    assert_eq!(playlists.len(), 1);
    assert_eq!(playlists[0].name, "MIX");
    assert_eq!(playlists[0].tracks.len(), 1);

    #[cfg(unix)]
    {
        let second_symlink = lib_dir.join("song_link_2.mp3");
        std::os::unix::fs::symlink(&upper_mp3, &second_symlink).unwrap();
        let incremental = db
            .scan_library(&[lib_dir.clone()], false, |_| {})
            .await
            .unwrap();
        assert_eq!(incremental.track_count, 0);
    }

    write_mp3(&upper_mp3, Some("Updated Title"));
    let newly_added = lib_dir.join("new_track.mp3");
    write_mp3(&newly_added, Some("Brand New"));

    let refresh_scan = db
        .scan_library(&[lib_dir.clone()], true, |_| {})
        .await
        .unwrap();
    assert_eq!(refresh_scan.track_count, 2);

    let mut titles: Vec<String> = db
        .get_all_tracks()
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.title)
        .collect();
    titles.sort();
    assert_eq!(titles, vec!["Brand New", "Updated Title"]);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&unreadable_m3u, std::fs::Permissions::from_mode(0o644));
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn test_reset_get_track_empty_get_tracks_and_id_path_lists() {
    let mut db = get_test_db().await;
    db.insert_tracks(vec![sample_track_1(), sample_track_2()])
        .await
        .unwrap();
    db.create_playlist("Saved".to_string(), vec!["1".to_string()], None)
        .await
        .unwrap();

    assert_eq!(db.get_track("1").await.unwrap(), Some(sample_track_1()));
    assert_eq!(db.get_track("does-not-exist").await.unwrap(), None);
    assert!(db.get_tracks(&[]).await.unwrap().is_empty());

    let mut ids = db.get_all_track_ids().await.unwrap();
    ids.sort();
    assert_eq!(ids, vec!["1".to_string(), "2".to_string()]);

    let mut paths = db.get_all_track_paths().await.unwrap();
    paths.sort();
    assert_eq!(
        paths,
        vec![sample_track_1().path, sample_track_2().path]
    );

    db.reset().await.unwrap();
    assert!(db.get_all_tracks().await.unwrap().is_empty());
    assert!(db.get_all_playlists().await.unwrap().is_empty());
    assert_eq!(
        db.get_scan_status().await.unwrap().version,
        CURRENT_SCAN_VERSION
    );
}

#[tokio::test]
async fn test_artist_tracks_grouping_sorting_genres_and_compilations() {
    let mut db = get_test_db().await;

    let make = |id: &str,
                album: &str,
                year: Option<u16>,
                disk_no: Option<u32>,
                track_no: Option<u32>,
                duration: u32,
                genres: Vec<&str>,
                is_compilation: bool| Track {
        id: id.to_string(),
        path: format!("/music/{id}.mp3"),
        title: format!("Title {id}"),
        album: album.to_string(),
        album_artist: "Daft Punk".to_string(),
        album_artist_sort: "Daft Punk".to_string(),
        artists: vec!["Daft Punk".to_string()],
        genres: genres.into_iter().map(String::from).collect(),
        year,
        duration,
        track_no,
        track_of: None,
        disk_no,
        disk_of: None,
        is_compilation,
    };

    assert!(!db.has_compilations().await.unwrap());
    assert!(db.get_compilation_albums().await.unwrap().is_empty());

    db.insert_tracks(vec![
        make(
            "d2-t1",
            "Discovery",
            Some(2001),
            Some(2),
            Some(1),
            200,
            vec!["House", "Electronic"],
            false,
        ),
        make(
            "d1-t2",
            "Discovery",
            Some(2001),
            Some(1),
            Some(2),
            150,
            vec!["Electronic"],
            false,
        ),
        make(
            "d1-t1",
            "Discovery",
            Some(2001),
            Some(1),
            Some(1),
            100,
            vec!["French House"],
            false,
        ),
        make(
            "hw-1",
            "Homework",
            Some(1997),
            Some(1),
            Some(1),
            180,
            vec!["House"],
            false,
        ),
        make(
            "noyear-1",
            "Unreleased",
            None,
            Some(1),
            Some(1),
            90,
            vec![],
            false,
        ),
        make(
            "comp-2",
            "OST Mix",
            Some(2010),
            Some(1),
            Some(2),
            140,
            vec!["Soundtrack"],
            true,
        ),
        make(
            "comp-1",
            "OST Mix",
            Some(2010),
            Some(1),
            Some(1),
            110,
            vec!["Soundtrack", "Electronic"],
            true,
        ),
    ])
    .await
    .unwrap();

    let albums = db
        .get_artist_tracks("Daft Punk".to_string())
        .await
        .unwrap();
    let album_names: Vec<&str> = albums.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(album_names, vec!["Homework", "Discovery", "Unreleased"]);

    let discovery = &albums[1];
    let discovery_ids: Vec<&str> = discovery.tracks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(discovery_ids, vec!["d1-t1", "d1-t2", "d2-t1"]);
    assert_eq!(discovery.duration, 450);
    let mut genres = discovery.genres.clone();
    genres.sort();
    assert_eq!(genres, vec!["Electronic", "French House", "House"]);

    assert!(db.has_compilations().await.unwrap());
    let compilations = db.get_compilation_albums().await.unwrap();
    assert_eq!(compilations.len(), 1);
    assert_eq!(compilations[0].label, "OST Mix");
    assert_eq!(compilations[0].duration, 250);
    assert_eq!(
        compilations[0]
            .tracks
            .iter()
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>(),
        vec!["comp-1", "comp-2"]
    );
}

#[tokio::test]
async fn test_playlists_accent_sorting_grouping_labels_and_large_remove_batch() {
    let mut db = get_test_db().await;

    let tracks: Vec<Track> = (0..550)
        .map(|i| Track {
            id: format!("t-{i}"),
            path: format!("/music/t-{i}.mp3"),
            title: format!("T {i}"),
            album: "Album".to_string(),
            album_artist: "Artist".to_string(),
            album_artist_sort: "Artist".to_string(),
            artists: vec!["Artist".to_string()],
            genres: vec![],
            year: None,
            duration: 60,
            track_no: Some(i),
            track_of: None,
            disk_no: Some(1),
            disk_of: None,
            is_compilation: false,
        })
        .collect();
    db.insert_tracks(tracks).await.unwrap();

    assert!(db.get_playlist(&"missing".to_string()).await.unwrap().is_none());

    db.create_playlist("99 Hits".to_string(), vec![], None)
        .await
        .unwrap();
    db.create_playlist("Elton".to_string(), vec![], None)
        .await
        .unwrap();
    db.create_playlist("Édith".to_string(), vec![], None)
        .await
        .unwrap();
    let dup_playlist = db
        .create_playlist(
            "Alpha".to_string(),
            vec![
                "t-0".to_string(),
                "t-1".to_string(),
                "t-0".to_string(),
                "t-549".to_string(),
            ],
            None,
        )
        .await
        .unwrap();

    // Duplicate track IDs are deduplicated at creation (first occurrence wins)
    assert_eq!(
        dup_playlist.tracks,
        vec!["t-0".to_string(), "t-1".to_string(), "t-549".to_string()]
    );

    let ordered = db.get_all_playlists().await.unwrap();
    let names: Vec<&str> = ordered.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["Alpha", "Édith", "Elton", "99 Hits"]);
    assert_eq!(ordered[1].grouping_label, "E");
    assert_eq!(ordered[3].grouping_label, "#");

    let to_remove: Vec<String> = (0..520).map(|i| format!("t-{i}")).collect();
    db.remove_tracks(&to_remove).await.unwrap();

    assert_eq!(db.get_all_tracks().await.unwrap().len(), 30);
    let pruned = db.get_playlist(&dup_playlist.id).await.unwrap().unwrap();
    assert_eq!(pruned.tracks, vec!["t-549".to_string()]);
}

#[tokio::test]
async fn test_scan_library_progress_corrupt_hidden_refresh_and_m3u_roundtrip() {
    use super::database::write_m3u_playlist;
    use lofty::config::WriteOptions;
    use lofty::tag::{ItemKey, Tag, TagExt, TagType};
    use uuid::Uuid;

    fn write_mp3(path: &std::path::Path, title: &str) {
        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        let mut data = Vec::with_capacity(frame.len() * 2);
        data.extend_from_slice(&frame);
        data.extend_from_slice(&frame);
        std::fs::write(path, &data).unwrap();

        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::TrackTitle, title.to_string());
        tag.insert_text(ItemKey::TrackArtist, "Tester".to_string());
        tag.save_to_path(path, WriteOptions::default()).unwrap();
    }

    let root = std::env::temp_dir().join(format!("museeks_scan_roundtrip_{}", Uuid::new_v4()));
    let hidden_dir = root.join(".hidden");
    std::fs::create_dir_all(&hidden_dir).unwrap();

    let song1 = root.join("one.mp3");
    let song2 = root.join("two.mp3");
    let corrupt = root.join("corrupt.mp3");
    let hidden_song = hidden_dir.join("secret.mp3");

    write_mp3(&song1, "File Title One");
    write_mp3(&song2, "File Title Two");
    std::fs::write(&corrupt, b"invalid audio").unwrap();
    write_mp3(&hidden_song, "Hidden Song");

    let m3u_with_urls = root.join("stream_mix.m3u");
    std::fs::write(
        &m3u_with_urls,
        "#EXTM3U\nhttps://example.com/stream.mp3\none.mp3\n",
    )
    .unwrap();

    let mut db = get_test_db().await;
    db.set_scan_version(0).await.unwrap();

    let progress_events = std::sync::Mutex::new(Vec::new());
    let initial = db
        .scan_library(&[root.clone()], false, |p| {
            progress_events.lock().unwrap().push(p);
        })
        .await
        .unwrap();

    let progress_events = progress_events.into_inner().unwrap();
    assert_eq!(initial.track_count, 2);
    assert_eq!(initial.track_failures, 1);
    assert_eq!(initial.playlist_count, 1);
    assert!(!progress_events.is_empty());
    assert_eq!(progress_events.last().unwrap().current, 3);
    assert_eq!(progress_events.last().unwrap().total, 3);
    assert_eq!(db.get_scan_status().await.unwrap().version, 0);

    let mut all_tracks = db.get_all_tracks().await.unwrap();
    all_tracks.sort_by(|a, b| a.title.cmp(&b.title));
    assert_eq!(all_tracks.len(), 2);

    let exported_m3u = root.join("exported.m3u");
    write_m3u_playlist(&exported_m3u, &all_tracks).unwrap();

    let mut edited = all_tracks[0].clone();
    edited.title = "DB Only Edit".to_string();
    db.update_track(edited).await.unwrap();

    let second = db
        .scan_library(&[root.clone()], false, |_| {})
        .await
        .unwrap();
    assert_eq!(second.track_count, 0);
    assert_eq!(second.playlist_count, 1);

    let playlists = db.get_all_playlists().await.unwrap();
    assert_eq!(playlists.len(), 2);
    let exported = playlists.iter().find(|p| p.name == "exported").unwrap();
    assert_eq!(exported.tracks.len(), 2);

    let after_incremental = db.get_track(&all_tracks[0].id).await.unwrap().unwrap();
    assert_eq!(after_incremental.title, "DB Only Edit");

    let refreshed = db
        .scan_library(&[root.clone()], true, |_| {})
        .await
        .unwrap();
    assert_eq!(refreshed.track_count, 2);
    assert_eq!(refreshed.playlist_count, 0);
    assert_eq!(
        db.get_scan_status().await.unwrap().version,
        CURRENT_SCAN_VERSION
    );

    let after_refresh = db.get_track(&all_tracks[0].id).await.unwrap().unwrap();
    assert_eq!(after_refresh.title, "File Title One");

    let _ = std::fs::remove_dir_all(&root);
}
