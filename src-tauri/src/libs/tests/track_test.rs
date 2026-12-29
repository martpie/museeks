use lofty::config::WriteOptions;
use lofty::tag::{ItemKey, Tag, TagExt, TagType};
use std::path::PathBuf;
use uuid::Uuid;

use crate::libs::track::{
    fold_ascii, get_track_from_file, normalize_album_artist_sort, resolve_album_artist_and_sort,
};

#[test]
fn normalize_album_artist_sort_scenarios() {
    // Strip leading "The " (case-insensitive)
    assert_eq!(normalize_album_artist_sort("The Beatles"), "Beatles");
    assert_eq!(normalize_album_artist_sort("the Kooks"), "Kooks");
    assert_eq!(normalize_album_artist_sort("The   Beatles"), "Beatles");
    assert_eq!(normalize_album_artist_sort("The The"), "The");

    // Do not strip bare "The" or empty strings
    assert_eq!(normalize_album_artist_sort("The"), "The");
    assert_eq!(normalize_album_artist_sort("The "), "The");
    assert_eq!(normalize_album_artist_sort(""), "");
    assert_eq!(normalize_album_artist_sort("   "), "");

    // Strip leading punctuation/symbols while preserving leading digits
    assert_eq!(normalize_album_artist_sort("-M-"), "M-");
    assert_eq!(normalize_album_artist_sort("...Abba"), "Abba");
    assert_eq!(normalize_album_artist_sort("50 Cent"), "50 Cent");
    assert_eq!(normalize_album_artist_sort("2Pac"), "2Pac");
    assert_eq!(normalize_album_artist_sort("3 Doors Down"), "3 Doors Down");
    assert_eq!(normalize_album_artist_sort("#1 Artist"), "1 Artist");

    // Apply both transformations in order
    assert_eq!(normalize_album_artist_sort("The -M-"), "M-");
    assert_eq!(normalize_album_artist_sort("The 1975"), "1975");

    // Preserve Unicode / multi-byte names without panicking
    assert_eq!(normalize_album_artist_sort("Édith Piaf"), "Édith Piaf");
    assert_eq!(normalize_album_artist_sort("Björk"), "Björk");
    assert_eq!(normalize_album_artist_sort("東京事変"), "東京事変");
    assert_eq!(normalize_album_artist_sort("The Édith"), "Édith");
    assert_eq!(normalize_album_artist_sort("«Édith»"), "Édith»");

    // Preserve trimmed original if no alphanumeric character remains
    assert_eq!(normalize_album_artist_sort("---"), "---");
    assert_eq!(normalize_album_artist_sort("   ---   "), "---");

    // Leave regular names unchanged
    assert_eq!(normalize_album_artist_sort("Metallica"), "Metallica");
}

#[test]
fn fold_ascii_scenarios() {
    assert_eq!(fold_ascii("Édith Piaf"), "edith piaf");
    assert_eq!(fold_ascii("Björk"), "bjork");
    assert_eq!(fold_ascii("Åkerfeldt"), "akerfeldt");
    assert_eq!(fold_ascii("Łódź"), "lodz");
    assert_eq!(fold_ascii("東京事変"), "東京事変");
}

#[test]
fn resolve_album_artist_and_sort_scenarios() {
    // Explicit ALBUMARTISTSORT is trimmed and used directly
    assert_eq!(
        resolve_album_artist_and_sort(
            Some("  The Beatles  "),
            Some("  Beatles, The  "),
            Some("Ignored, Artist"),
            &["The Beatles".to_string()],
        ),
        ("The Beatles".to_string(), "Beatles, The".to_string())
    );

    // Whitespace-only ALBUMARTISTSORT falls back to normalized album_artist
    assert_eq!(
        resolve_album_artist_and_sort(
            Some("The Beatles"),
            Some("   "),
            Some("Ignored, Artist"),
            &["The Beatles".to_string()],
        ),
        ("The Beatles".to_string(), "Beatles".to_string())
    );

    // Explicit ALBUMARTIST without ALBUMARTISTSORT does NOT inherit TrackArtistSortOrder
    assert_eq!(
        resolve_album_artist_and_sort(
            Some("Daft Punk"),
            None,
            Some("Bird, Andrew"),
            &["Andrew Bird".to_string()],
        ),
        ("Daft Punk".to_string(), "Daft Punk".to_string())
    );

    // Missing ALBUMARTIST falls back to TrackArtist AND TrackArtistSortOrder (ARTISTSORT)
    assert_eq!(
        resolve_album_artist_and_sort(
            None,
            None,
            Some("  Bird, Andrew  "),
            &["Andrew Bird".to_string()],
        ),
        ("Andrew Bird".to_string(), "Bird, Andrew".to_string())
    );

    // Whitespace-only ALBUMARTIST falls back to first non-empty track artist (and ARTISTSORT if present)
    assert_eq!(
        resolve_album_artist_and_sort(
            Some("   "),
            None,
            None,
            &["   ".to_string(), "The Kooks".to_string()],
        ),
        ("The Kooks".to_string(), "Kooks".to_string())
    );

    // Missing/empty ALBUMARTIST and artists fall back to "Unknown Artist" and do NOT inherit ARTISTSORT
    assert_eq!(
        resolve_album_artist_and_sort(Some(""), None, Some("Orphan Sort"), &["  ".to_string()]),
        ("Unknown Artist".to_string(), "Unknown Artist".to_string())
    );
}

/// Write a minimal valid MPEG1 Layer3 frame to a temp file and attach an ID3v2 tag.
fn write_tagged_mp3(items: &[(ItemKey, &str)]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("museeks_tag_test_{}.mp3", Uuid::new_v4()));
    // Two minimal 417-byte MPEG1 Layer 3 128kbps 44.1kHz frames so lofty verifies frame sync
    let mut frame = vec![0u8; 417];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x90;
    frame[3] = 0x00;
    let mut data = Vec::with_capacity(frame.len() * 2);
    data.extend_from_slice(&frame);
    data.extend_from_slice(&frame);
    std::fs::write(&path, &data).unwrap();

    let mut tag = Tag::new(TagType::Id3v2);
    for (key, value) in items {
        tag.insert_text(*key, (*value).to_string());
    }
    tag.save_to_path(&path, WriteOptions::default()).unwrap();
    path
}

#[test]
fn get_track_from_file_reads_album_artist_sort_and_artist_sort_tags() {
    // 1. Explicit ALBUMARTISTSORT (ID3v2 TSO2)
    let path_album_sort = write_tagged_mp3(&[
        (ItemKey::TrackTitle, "Yesterday"),
        (ItemKey::AlbumTitle, "Help!"),
        (ItemKey::AlbumArtist, "The Beatles"),
        (ItemKey::AlbumArtistSortOrder, "Beatles, The"),
        (ItemKey::TrackArtist, "The Beatles"),
    ]);
    let track_album_sort = get_track_from_file(&path_album_sort).unwrap();
    let _ = std::fs::remove_file(&path_album_sort);

    assert_eq!(track_album_sort.album_artist, "The Beatles");
    assert_eq!(track_album_sort.album_artist_sort, "Beatles, The");

    // 2. Fallback to ARTISTSORT (ID3v2 TSOP) when ALBUMARTIST is absent
    let path_artist_sort = write_tagged_mp3(&[
        (ItemKey::TrackTitle, "Roma Fade"),
        (ItemKey::AlbumTitle, "Are You Serious"),
        (ItemKey::TrackArtist, "Andrew Bird"),
        (ItemKey::TrackArtistSortOrder, "Bird, Andrew"),
    ]);
    let track_artist_sort = get_track_from_file(&path_artist_sort).unwrap();
    let _ = std::fs::remove_file(&path_artist_sort);

    assert_eq!(track_artist_sort.album_artist, "Andrew Bird");
    assert_eq!(track_artist_sort.album_artist_sort, "Bird, Andrew");
}

fn write_untagged_mp3(path: &PathBuf) {
    let mut frame = vec![0u8; 417];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x90;
    frame[3] = 0x00;
    let mut data = Vec::with_capacity(frame.len() * 2);
    data.extend_from_slice(&frame);
    data.extend_from_slice(&frame);
    std::fs::write(path, &data).unwrap();
}

#[test]
fn get_track_from_file_handles_untagged_audio_with_fallbacks() {
    let file_name = format!("museeks_untagged_{}.mp3", Uuid::new_v4());
    let path = std::env::temp_dir().join(&file_name);
    write_untagged_mp3(&path);

    let track = get_track_from_file(&path).unwrap();
    let _ = std::fs::remove_file(&path);

    assert_eq!(track.title, file_name);
    assert_eq!(track.album, "Unknown");
    assert_eq!(track.album_artist, "Unknown Artist");
    assert_eq!(track.album_artist_sort, "Unknown Artist");
    assert_eq!(track.artists, vec!["Unknown Artist".to_string()]);
    assert!(track.genres.is_empty());
    assert_eq!(track.year, None);
    assert!(!track.is_compilation);
}

#[test]
fn is_file_valid_matches_extensions_case_insensitively() {
    use crate::libs::database::{SUPPORTED_PLAYLISTS_EXTENSIONS, SUPPORTED_TRACKS_EXTENSIONS};
    use crate::libs::utils::is_file_valid;
    use std::path::Path;

    assert!(is_file_valid(Path::new("/music/song.MP3"), &SUPPORTED_TRACKS_EXTENSIONS));
    assert!(is_file_valid(Path::new("/music/song.Flac"), &SUPPORTED_TRACKS_EXTENSIONS));
    assert!(is_file_valid(Path::new("/music/mix.M3U"), &SUPPORTED_PLAYLISTS_EXTENSIONS));
    assert!(!is_file_valid(Path::new("/music/notes.TXT"), &SUPPORTED_TRACKS_EXTENSIONS));
    assert!(!is_file_valid(Path::new("/music/no_extension"), &SUPPORTED_TRACKS_EXTENSIONS));
}

#[test]
fn file_associations_parses_file_uris_with_spaces() {
    use crate::plugins::file_associations::get_tracks_from_args;

    let temp_dir = std::env::temp_dir().join(format!("museeks_uri_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let song_path = temp_dir.join("My Cool Song.mp3");
    write_untagged_mp3(&song_path);

    let file_uri = tauri::Url::from_file_path(&song_path).unwrap().to_string();
    assert!(file_uri.starts_with("file://"));
    assert!(file_uri.contains("%20"));

    let tracks = get_tracks_from_args(vec![
        "museeks".to_string(),
        "--some-flag".to_string(),
        file_uri,
    ])
    .unwrap();

    let _ = std::fs::remove_dir_all(&temp_dir);

    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].title, "My Cool Song.mp3");
}
