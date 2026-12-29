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

#[test]
fn get_track_from_file_extracts_full_metadata_compilation_flags_and_fallbacks() {
    use lofty::tag::{Accessor, ItemValue, TagItem};

    let full_path = std::env::temp_dir().join(format!("museeks_full_meta_{}.mp3", Uuid::new_v4()));
    write_untagged_mp3(&full_path);

    let mut tag = Tag::new(TagType::Id3v2);
    tag.set_title("Full Track".to_string());
    tag.set_album("Great Album".to_string());
    tag.push(TagItem::new(
        ItemKey::TrackArtist,
        ItemValue::Text("Artist A".to_string()),
    ));
    tag.push(TagItem::new(
        ItemKey::TrackArtist,
        ItemValue::Text("Artist B".to_string()),
    ));
    tag.insert_text(ItemKey::AlbumArtist, "Various Artists".to_string());
    tag.push(TagItem::new(
        ItemKey::Genre,
        ItemValue::Text("Blues".to_string()),
    ));
    tag.push(TagItem::new(
        ItemKey::Genre,
        ItemValue::Text("Rock".to_string()),
    ));
    tag.insert_text(ItemKey::RecordingDate, "1994".to_string());
    tag.set_track(3);
    tag.set_track_total(12);
    tag.set_disk(2);
    tag.set_disk_total(2);
    tag.insert_text(ItemKey::FlagCompilation, "1".to_string());
    tag.save_to_path(&full_path, WriteOptions::default())
        .unwrap();

    let track = get_track_from_file(&full_path).unwrap();
    let _ = std::fs::remove_file(&full_path);

    assert_eq!(track.title, "Full Track");
    assert_eq!(track.album, "Great Album");
    assert_eq!(track.artists, vec!["Artist A", "Artist B"]);
    assert_eq!(track.album_artist, "Various Artists");
    assert_eq!(track.genres, vec!["Blues", "Rock"]);
    assert_eq!(track.year, Some(1994));
    assert_eq!(track.track_no, Some(3));
    assert_eq!(track.track_of, Some(12));
    assert_eq!(track.disk_no, Some(2));
    assert_eq!(track.disk_of, Some(2));
    assert!(track.is_compilation);

    for (flag, expected) in [("1", true), ("0", false)] {
        let p = write_tagged_mp3(&[(ItemKey::FlagCompilation, flag)]);
        let t = get_track_from_file(&p).unwrap();
        let _ = std::fs::remove_file(&p);
        assert_eq!(t.is_compilation, expected);
    }

    let album_artist_only = write_tagged_mp3(&[
        (ItemKey::TrackTitle, "   "),
        (ItemKey::AlbumTitle, "   "),
        (ItemKey::AlbumArtist, "Solo Album Artist"),
    ]);
    let expected_name = album_artist_only
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let fallback_track = get_track_from_file(&album_artist_only).unwrap();
    let _ = std::fs::remove_file(&album_artist_only);

    assert_eq!(fallback_track.title, expected_name);
    assert_eq!(fallback_track.album, "Unknown");
    assert_eq!(fallback_track.artists, vec!["Solo Album Artist"]);
    assert_eq!(fallback_track.album_artist, "Solo Album Artist");

    let corrupt_path = std::env::temp_dir().join(format!("museeks_corrupt_{}.mp3", Uuid::new_v4()));
    std::fs::write(&corrupt_path, b"not an mp3").unwrap();
    assert!(get_track_from_file(&corrupt_path).is_err());
    let _ = std::fs::remove_file(&corrupt_path);
}

#[test]
fn get_track_id_for_path_is_canonical_and_rejects_missing_files() {
    use crate::libs::track::get_track_id_for_path;

    let dir = std::env::temp_dir().join(format!("museeks_id_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("track.mp3");
    write_untagged_mp3(&file);

    let id1 = get_track_id_for_path(&file).unwrap();
    let id2 = get_track_id_for_path(&file).unwrap();
    assert_eq!(id1, id2);

    #[cfg(unix)]
    {
        let link = dir.join("link.mp3");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert_eq!(get_track_id_for_path(&link).unwrap(), id1);
    }

    assert!(get_track_id_for_path(&dir.join("missing.mp3")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn get_tracks_from_paths_filters_extensions_and_reports_corrupt_files() {
    use crate::libs::track::get_tracks_from_paths;

    let dir = std::env::temp_dir().join(format!("museeks_paths_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let good = dir.join("good.MP3");
    write_untagged_mp3(&good);
    let corrupt = dir.join("bad.mp3");
    std::fs::write(&corrupt, b"broken").unwrap();
    let ignored = dir.join("notes.txt");
    std::fs::write(&ignored, "ignored").unwrap();

    let results = get_tracks_from_paths(vec![good, corrupt, ignored]);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(results.len(), 2);
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(results.iter().filter(|r| r.is_err()).count(), 1);
}

#[test]
fn scan_dir_and_scan_dirs_skip_hidden_entries_follow_symlinks_and_ignore_dirs_with_extensions() {
    use crate::libs::database::SUPPORTED_TRACKS_EXTENSIONS;
    use crate::libs::utils::{scan_dir, scan_dirs};

    let root = std::env::temp_dir().join(format!("museeks_walk_test_{}", Uuid::new_v4()));
    let dir_a = root.join("a");
    let dir_b = root.join("b");
    let nested = dir_a.join("sub");
    let hidden_dir = dir_a.join(".hidden_dir");
    let fake_mp3_dir = dir_a.join("album.mp3");
    let external = root.join("external");

    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(&hidden_dir).unwrap();
    std::fs::create_dir_all(&fake_mp3_dir).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();
    std::fs::create_dir_all(&external).unwrap();

    let visible_a = nested.join("one.mp3");
    let hidden_file = dir_a.join(".secret.mp3");
    let inside_hidden_dir = hidden_dir.join("two.mp3");
    let visible_b = dir_b.join("THREE.FLAC");
    let external_track = external.join("ext.mp3");

    std::fs::write(&visible_a, b"x").unwrap();
    std::fs::write(&hidden_file, b"x").unwrap();
    std::fs::write(&inside_hidden_dir, b"x").unwrap();
    std::fs::write(&visible_b, b"x").unwrap();
    std::fs::write(&external_track, b"x").unwrap();

    #[cfg(unix)]
    let symlink_track = {
        let link = dir_a.join("linked.mp3");
        std::os::unix::fs::symlink(&external_track, &link).unwrap();
        link
    };

    let found_a = scan_dir(&dir_a, &SUPPORTED_TRACKS_EXTENSIONS);
    assert!(found_a.contains(&visible_a));
    assert!(!found_a.contains(&hidden_file));
    assert!(!found_a.contains(&inside_hidden_dir));
    assert!(!found_a.contains(&fake_mp3_dir));
    #[cfg(unix)]
    assert!(found_a.contains(&symlink_track));

    let found_both = scan_dirs(&[dir_a, dir_b], &SUPPORTED_TRACKS_EXTENSIONS);
    assert!(found_both.contains(&visible_a));
    assert!(found_both.contains(&visible_b));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn get_theme_from_name_maps_known_and_unknown_values() {
    use crate::libs::utils::get_theme_from_name;
    use crate::plugins::config::SYSTEM_THEME;
    use tauri::Theme;

    assert_eq!(get_theme_from_name("light"), Some(Theme::Light));
    assert_eq!(get_theme_from_name("dark"), Some(Theme::Dark));
    assert_eq!(get_theme_from_name(SYSTEM_THEME), None);
    assert_eq!(get_theme_from_name("solarized"), None);
}
