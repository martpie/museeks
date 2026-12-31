use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::thread;
use std::time::Duration;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{Tag, TagExt, TagType};
use tempfile::TempDir;

use crate::libs::cover::{
    CoverCache, CoverRequest, CoverResolution, content_hash, encode_thumbnail_jpeg,
    find_filesystem_covers, parse_cover_request,
};
use crate::libs::track::Track;

fn make_image_bytes(width: u32, height: u32, color: [u8; 3], format: ImageFormat) -> Vec<u8> {
    let img = RgbImage::from_pixel(width, height, Rgb(color));
    let mut bytes = Vec::new();
    DynamicImage::ImageRgb8(img)
        .write_to(&mut Cursor::new(&mut bytes), format)
        .unwrap();
    bytes
}

/// Write a minimal valid MP3 file (two MPEG1 Layer3 frames) with optional embedded pictures.
fn write_mp3_with_pictures(path: &Path, pictures: Vec<Picture>) {
    let mut frame = vec![0u8; 417];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x90;
    frame[3] = 0x00;
    let mut data = Vec::with_capacity(frame.len() * 2);
    data.extend_from_slice(&frame);
    data.extend_from_slice(&frame);
    fs::write(path, &data).unwrap();

    if !pictures.is_empty() {
        let mut tag = Tag::new(TagType::Id3v2);
        for pic in pictures {
            tag.push_picture(pic);
        }
        tag.save_to_path(path, WriteOptions::default()).unwrap();
    }
}

#[test]
fn parse_cover_request_handles_track_ids_and_queries() {
    let id = "550e8400-e29b-41d4-a716-446655440000";
    assert_eq!(
        parse_cover_request(&format!("/{id}"), Some("resolution=small&v=2")).unwrap(),
        CoverRequest {
            track_id: id.to_string(),
            resolution: CoverResolution::Small,
        }
    );
    assert_eq!(
        parse_cover_request(&format!("/{id}"), None)
            .unwrap()
            .resolution,
        CoverResolution::Default
    );
    assert_eq!(
        parse_cover_request(&format!("/{id}"), Some("resolution=default"))
            .unwrap()
            .resolution,
        CoverResolution::Default
    );

    assert!(parse_cover_request("/", None).is_err());
    assert!(parse_cover_request("", None).is_err());
    assert!(parse_cover_request("/a/b", None).is_err());
    assert!(parse_cover_request("/a\\b", None).is_err());
    assert!(parse_cover_request(&format!("/{id}"), Some("resolution=xl")).is_err());
}

#[test]
fn find_filesystem_covers_only_checks_immediate_dir_case_insensitively() {
    let dir = TempDir::new().unwrap();
    let track = dir.path().join("track.mp3");
    fs::write(&track, b"").unwrap();

    let png = make_image_bytes(16, 16, [1, 2, 3], ImageFormat::Png);

    // Nested cover in a subdirectory, dotfiles, directories, and unrelated names must be ignored.
    let subdir = dir.path().join("nested");
    fs::create_dir(&subdir).unwrap();
    fs::write(subdir.join("cover.jpg"), &png).unwrap();
    fs::write(dir.path().join(".cover.jpg"), &png).unwrap();
    fs::create_dir(dir.path().join("folder.png")).unwrap();
    fs::write(dir.path().join("back.jpg"), &png).unwrap();

    assert!(find_filesystem_covers(&track).is_empty());

    // Case-insensitive WebP and PNG candidates in immediate directory are returned in priority order.
    let album_png = dir.path().join("AlbumArt.PNG");
    let cover_webp = dir.path().join("COVER.WEBP");
    fs::write(&album_png, &png).unwrap();
    fs::write(
        &cover_webp,
        make_image_bytes(16, 16, [40, 50, 60], ImageFormat::WebP),
    )
    .unwrap();

    assert_eq!(find_filesystem_covers(&track), vec![cover_webp, album_png]);
}

#[test]
fn encode_thumbnail_jpeg_resizes_without_upscaling_and_handles_formats() {
    // Large rectangular PNG downscales preserving aspect ratio.
    let large_png = make_image_bytes(1000, 500, [200, 100, 50], ImageFormat::Png);
    let sm = image::load_from_memory(&encode_thumbnail_jpeg(&large_png, CoverResolution::Small).unwrap())
        .unwrap();
    assert_eq!((sm.width(), sm.height()), (128, 64));

    let md =
        image::load_from_memory(&encode_thumbnail_jpeg(&large_png, CoverResolution::Default).unwrap())
            .unwrap();
    assert_eq!((md.width(), md.height()), (512, 256));

    // Small WebP image is not upscaled.
    let tiny_webp = make_image_bytes(48, 32, [10, 200, 30], ImageFormat::WebP);
    let tiny =
        image::load_from_memory(&encode_thumbnail_jpeg(&tiny_webp, CoverResolution::Default).unwrap())
            .unwrap();
    assert_eq!((tiny.width(), tiny.height()), (48, 32));

    // Corrupt bytes return None cleanly.
    assert!(encode_thumbnail_jpeg(b"not an image", CoverResolution::Small).is_none());
}

#[tokio::test]
async fn cover_cache_deduplicates_identical_art_across_tracks() {
    let music_dir = TempDir::new().unwrap();
    let cache_dir = TempDir::new().unwrap();
    let cache = CoverCache::new(cache_dir.path().to_path_buf());

    let art = make_image_bytes(300, 300, [120, 40, 210], ImageFormat::Png);
    let expected_hash = content_hash(&art);

    let track1 = music_dir.path().join("01.mp3");
    let track2 = music_dir.path().join("02.mp3");
    write_mp3_with_pictures(
        &track1,
        vec![
            Picture::unchecked(art.clone())
                .pic_type(PictureType::CoverFront)
                .mime_type(MimeType::Png)
                .build(),
        ],
    );
    write_mp3_with_pictures(
        &track2,
        vec![
            Picture::unchecked(art)
                .pic_type(PictureType::CoverFront)
                .mime_type(MimeType::Png)
                .build(),
        ],
    );

    let path1 = cache
        .get_cover_path("track-1", track1.clone(), CoverResolution::Small)
        .await
        .unwrap();
    let path2 = cache
        .get_cover_path("track-2", track2.clone(), CoverResolution::Small)
        .await
        .unwrap();

    // Both tracks resolve to the exact same content-addressed thumbnail file.
    assert_eq!(path1, path2);
    assert!(
        path1
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with(&expected_hash)
    );
    assert_eq!(cache.cached_track_path("track-1"), Some(track1.clone()));

    let sm_files: Vec<_> = fs::read_dir(cache_dir.path().join("small"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(sm_files.len(), 1);

    let md_bytes = cache
        .get_cover_bytes("track-1", track1, CoverResolution::Default)
        .await
        .unwrap();
    let md_img = image::load_from_memory(&md_bytes).unwrap();
    assert_eq!((md_img.width(), md_img.height()), (300, 300));
}

#[tokio::test]
async fn cover_cache_falls_back_from_corrupt_embedded_art_to_filesystem_and_tracks_updates() {
    let music_dir = TempDir::new().unwrap();
    let cache_dir = TempDir::new().unwrap();
    let cache = CoverCache::new(cache_dir.path().to_path_buf());

    let track = music_dir.path().join("song.mp3");
    write_mp3_with_pictures(
        &track,
        vec![
            Picture::unchecked(b"corrupt jpeg data".to_vec())
                .pic_type(PictureType::CoverFront)
                .mime_type(MimeType::Jpeg)
                .build(),
        ],
    );

    assert!(
        cache
            .get_cover_bytes("track-corrupt", track.clone(), CoverResolution::Small)
            .await
            .is_none()
    );

    // Sleep briefly so directory mtime advances on filesystems with coarse timestamp resolution.
    thread::sleep(Duration::from_millis(20));

    let webp = make_image_bytes(200, 200, [0, 128, 255], ImageFormat::WebP);
    fs::write(music_dir.path().join("cover.webp"), &webp).unwrap();

    let bytes = cache
        .get_cover_bytes("track-corrupt", track, CoverResolution::Small)
        .await
        .unwrap();
    let img = image::load_from_memory(&bytes).unwrap();
    assert_eq!((img.width(), img.height()), (128, 128));

    // Overwriting an existing corrupt cover file in place (without modifying directory mtime)
    // must still invalidate the negative cache entry.
    let replace_dir = TempDir::new().unwrap();
    let replace_track = replace_dir.path().join("song.mp3");
    write_mp3_with_pictures(&replace_track, Vec::new());
    let cover_jpg = replace_dir.path().join("cover.jpg");
    fs::write(&cover_jpg, b"corrupt").unwrap();

    assert!(
        cache
            .get_cover_bytes("track-replace", replace_track.clone(), CoverResolution::Small)
            .await
            .is_none()
    );

    thread::sleep(Duration::from_millis(20));
    fs::write(
        &cover_jpg,
        make_image_bytes(160, 160, [50, 180, 90], ImageFormat::Png),
    )
    .unwrap();

    let repaired = cache
        .get_cover_bytes("track-replace", replace_track, CoverResolution::Small)
        .await
        .unwrap();
    let repaired_img = image::load_from_memory(&repaired).unwrap();
    assert_eq!((repaired_img.width(), repaired_img.height()), (128, 128));

    assert!(
        cache
            .get_cover_bytes(
                "track-missing",
                music_dir.path().join("missing.mp3"),
                CoverResolution::Small,
            )
            .await
            .is_none()
    );
}

#[tokio::test]
async fn cover_cache_evicts_oldest_files_and_supports_clear() {
    let music_dir = TempDir::new().unwrap();
    let cache_dir = TempDir::new().unwrap();

    // Abandoned `.tmp` files from a previous run are cleaned up on cache initialization.
    let small_dir = cache_dir.path().join("small");
    fs::create_dir_all(&small_dir).unwrap();
    let abandoned_tmp = small_dir.join(".abandoned.tmp");
    fs::write(&abandoned_tmp, b"partial").unwrap();

    let cache = CoverCache::with_limits(cache_dir.path().to_path_buf(), 1, 16);
    assert!(!abandoned_tmp.exists());

    let track1 = music_dir.path().join("01.mp3");
    let track2 = music_dir.path().join("02.mp3");
    write_mp3_with_pictures(
        &track1,
        vec![
            Picture::unchecked(make_image_bytes(64, 64, [1, 2, 3], ImageFormat::Png))
                .pic_type(PictureType::CoverFront)
                .mime_type(MimeType::Png)
                .build(),
        ],
    );
    write_mp3_with_pictures(
        &track2,
        vec![
            Picture::unchecked(make_image_bytes(64, 64, [200, 100, 50], ImageFormat::Png))
                .pic_type(PictureType::CoverFront)
                .mime_type(MimeType::Png)
                .build(),
        ],
    );

    let older_path = cache
        .get_cover_path("track-older", track1.clone(), CoverResolution::Small)
        .await
        .unwrap();
    assert!(older_path.is_file());

    // Advance mtime so the second thumbnail is strictly newer than the first.
    thread::sleep(Duration::from_millis(20));

    let newer_path = cache
        .get_cover_path("track-newer", track2, CoverResolution::Small)
        .await
        .unwrap();
    assert!(newer_path.is_file());
    assert_ne!(older_path, newer_path);

    let newer_len = fs::metadata(&newer_path).unwrap().len();
    let older_len = fs::metadata(&older_path).unwrap().len();
    // Budget fits the newer thumbnail alone (80% target >= newer_len) but not both combined.
    let single_file_budget = ((newer_len.max(older_len) * 5) / 4) + 10;
    assert!(single_file_budget < older_len + newer_len);

    // Re-open with the tight budget to verify oldest-first eviction preserves the newer file
    // while keeping fresh in-flight `.tmp` files intact.
    let tight_cache = CoverCache::with_limits(cache_dir.path().to_path_buf(), single_file_budget, 16);
    let active_tmp = small_dir.join(".active.tmp");
    fs::write(&active_tmp, b"in-progress").unwrap();

    tight_cache.evict_if_needed();
    assert!(active_tmp.exists());
    assert!(!older_path.exists());
    assert!(newer_path.exists());

    let _ = fs::remove_file(&active_tmp);

    let repopulated = tight_cache
        .get_cover_path("track-older", track1, CoverResolution::Small)
        .await
        .unwrap();
    assert!(repopulated.is_file());

    tight_cache.clear_index();
    assert!(repopulated.is_file());

    tight_cache.clear_all();
    assert!(!repopulated.exists());
    assert!(!newer_path.exists());
}

#[test]
fn cover_cache_registers_ephemeral_tracks() {
    let cache_dir = TempDir::new().unwrap();
    let cache = CoverCache::new(cache_dir.path().to_path_buf());

    let track = Track {
        id: "ephemeral-track-1".to_string(),
        path: "/tmp/opened-via-finder.mp3".to_string(),
        title: "Opened".to_string(),
        album: "Single".to_string(),
        album_artist: "Artist".to_string(),
        album_artist_sort: "Artist".to_string(),
        artists: vec!["Artist".to_string()],
        genres: vec![],
        year: None,
        duration: 120,
        track_no: None,
        track_of: None,
        disk_no: None,
        disk_of: None,
        is_compilation: false,
    };

    assert_eq!(cache.cached_track_path(&track.id), None);
    cache.register_ephemeral_tracks(&[track.clone()]);
    assert_eq!(
        cache.cached_track_path(&track.id),
        Some(std::path::PathBuf::from("/tmp/opened-via-finder.mp3"))
    );
}
