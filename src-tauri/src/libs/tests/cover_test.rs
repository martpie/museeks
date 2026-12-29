use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{Tag, TagExt, TagType};
use tempfile::TempDir;

use crate::libs::cover::{
    CoverCache, CoverRequest, CoverSize, content_hash, encode_thumbnail_jpeg,
    find_filesystem_covers, parse_cover_request,
};

fn make_png_bytes(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let img = RgbImage::from_pixel(width, height, Rgb(color));
    let mut bytes = Vec::new();
    DynamicImage::ImageRgb8(img)
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

fn make_rgba_png_bytes(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let img = RgbaImage::from_pixel(width, height, Rgba(color));
    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

fn make_webp_bytes(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let img = RgbImage::from_pixel(width, height, Rgb(color));
    let mut bytes = Vec::new();
    DynamicImage::ImageRgb8(img)
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::WebP)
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
fn parse_cover_request_handles_encoded_paths_and_queries() {
    #[cfg(unix)]
    {
        let encoded = "/%2FUsers%2F%C3%89dith%2FMusic%2FTrack%20%231%20%3F%25.mp3";
        let req = parse_cover_request(encoded, Some("size=sm&v=2")).unwrap();
        assert_eq!(
            req,
            CoverRequest {
                track_path: PathBuf::from("/Users/Édith/Music/Track #1 ?%.mp3"),
                size: CoverSize::Small,
            }
        );

        let default_size = parse_cover_request("/%2Fmusic%2Fsong.flac", None).unwrap();
        assert_eq!(default_size.size, CoverSize::Medium);

        let explicit_md = parse_cover_request("/%2Fmusic%2Fsong.flac", Some("size=md")).unwrap();
        assert_eq!(explicit_md.size, CoverSize::Medium);
    }

    assert!(parse_cover_request("/", None).is_err());
    assert!(parse_cover_request("", None).is_err());
    assert!(parse_cover_request("/relative/song.mp3", None).is_err());
    assert!(parse_cover_request("/%2Fmusic%2Fbad%00.mp3", None).is_err());
    assert!(parse_cover_request("/%2Fmusic%2Fsong.mp3", Some("size=xl")).is_err());
}

#[test]
fn find_filesystem_covers_only_checks_immediate_dir_case_insensitively() {
    let dir = TempDir::new().unwrap();
    let track = dir.path().join("track.mp3");
    fs::write(&track, b"").unwrap();

    // Nested cover in a subdirectory MUST be ignored (no recursive traversal).
    let subdir = dir.path().join("nested");
    fs::create_dir(&subdir).unwrap();
    fs::write(subdir.join("cover.jpg"), make_png_bytes(16, 16, [1, 2, 3])).unwrap();

    // Dotfile and directory named like a cover MUST be ignored.
    fs::write(
        dir.path().join(".cover.jpg"),
        make_png_bytes(16, 16, [1, 2, 3]),
    )
    .unwrap();
    fs::create_dir(dir.path().join("folder.png")).unwrap();

    // Non-matching image name MUST be ignored.
    fs::write(
        dir.path().join("back.jpg"),
        make_png_bytes(16, 16, [1, 2, 3]),
    )
    .unwrap();

    assert!(find_filesystem_covers(&track).is_empty());

    // Case-insensitive WebP and PNG candidates in immediate directory are discovered in priority order.
    let album_png = dir.path().join("AlbumArt.PNG");
    let cover_webp = dir.path().join("COVER.WEBP");
    fs::write(&album_png, make_png_bytes(16, 16, [10, 20, 30])).unwrap();
    fs::write(&cover_webp, make_webp_bytes(16, 16, [40, 50, 60])).unwrap();

    let found = find_filesystem_covers(&track);
    assert_eq!(found, vec![cover_webp, album_png]);
}

#[test]
fn encode_thumbnail_jpeg_resizes_without_upscaling_and_handles_formats() {
    // 1. Large rectangular PNG downscales preserving aspect ratio.
    let large_png = make_png_bytes(1000, 500, [200, 100, 50]);
    let sm_bytes = encode_thumbnail_jpeg(&large_png, CoverSize::Small).unwrap();
    let sm_img = image::load_from_memory(&sm_bytes).unwrap();
    assert_eq!((sm_img.width(), sm_img.height()), (128, 64));

    let md_bytes = encode_thumbnail_jpeg(&large_png, CoverSize::Medium).unwrap();
    let md_img = image::load_from_memory(&md_bytes).unwrap();
    assert_eq!((md_img.width(), md_img.height()), (512, 256));

    // 2. Small image is NOT upscaled.
    let tiny_webp = make_webp_bytes(48, 32, [10, 200, 30]);
    let tiny_thumb = encode_thumbnail_jpeg(&tiny_webp, CoverSize::Medium).unwrap();
    let tiny_img = image::load_from_memory(&tiny_thumb).unwrap();
    assert_eq!((tiny_img.width(), tiny_img.height()), (48, 32));

    // 3. Transparent RGBA PNG encodes cleanly (transparent pixels composited to black).
    let rgba_png = make_rgba_png_bytes(32, 32, [255, 255, 255, 0]);
    let rgba_thumb = encode_thumbnail_jpeg(&rgba_png, CoverSize::Small).unwrap();
    let rgba_img = image::load_from_memory(&rgba_thumb).unwrap().to_rgb8();
    assert_eq!(rgba_img.get_pixel(0, 0).0, [0, 0, 0]);

    // 4. Corrupt bytes return None instead of panicking.
    assert!(encode_thumbnail_jpeg(b"not an image", CoverSize::Small).is_none());
}

#[tokio::test]
async fn cover_cache_deduplicates_identical_art_across_tracks() {
    let music_dir = TempDir::new().unwrap();
    let cache_dir = TempDir::new().unwrap();
    let cache = CoverCache::new(cache_dir.path().to_path_buf());

    let art = make_png_bytes(300, 300, [120, 40, 210]);
    let expected_hash = content_hash(&art);

    let track1 = music_dir.path().join("01.mp3");
    let track2 = music_dir.path().join("02.mp3");
    write_mp3_with_pictures(
        &track1,
        vec![Picture::unchecked(art.clone())
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Png)
            .build()],
    );
    write_mp3_with_pictures(
        &track2,
        vec![Picture::unchecked(art)
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Png)
            .build()],
    );

    let path1 = cache
        .get_cover_path(track1.clone(), CoverSize::Small)
        .await
        .unwrap();
    let path2 = cache
        .get_cover_path(track2.clone(), CoverSize::Small)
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

    // Only one thumbnail exists on disk in the `sm` bucket.
    let sm_files: Vec<_> = fs::read_dir(cache_dir.path().join("sm"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(sm_files.len(), 1);

    // Fetching `md` creates the medium bucket independently with larger dimensions.
    let md_bytes = cache
        .get_cover_bytes(track1, CoverSize::Medium)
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
    // Start with a track that has corrupt embedded art and NO folder cover.
    write_mp3_with_pictures(
        &track,
        vec![Picture::unchecked(b"corrupt jpeg data".to_vec())
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Jpeg)
            .build()],
    );

    assert!(
        cache
            .get_cover_bytes(track.clone(), CoverSize::Small)
            .await
            .is_none()
    );

    // Sleep briefly so directory mtime advances on filesystems with coarse timestamp resolution.
    thread::sleep(Duration::from_millis(20));

    // Add a valid `cover.webp` to the track's directory; negative cache must invalidate automatically.
    let webp = make_webp_bytes(200, 200, [0, 128, 255]);
    fs::write(music_dir.path().join("cover.webp"), &webp).unwrap();

    let bytes = cache
        .get_cover_bytes(track.clone(), CoverSize::Small)
        .await
        .unwrap();
    let img = image::load_from_memory(&bytes).unwrap();
    assert_eq!((img.width(), img.height()), (128, 128));

    // Missing track returns None cleanly.
    assert!(
        cache
            .get_cover_bytes(music_dir.path().join("missing.mp3"), CoverSize::Small)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn cover_cache_evicts_oldest_files_and_supports_clear() {
    let music_dir = TempDir::new().unwrap();
    let cache_dir = TempDir::new().unwrap();
    // Tiny 1-byte disk budget to exercise eviction deterministically.
    let cache = CoverCache::with_limits(cache_dir.path().to_path_buf(), 1, 16);

    let track = music_dir.path().join("song.mp3");
    write_mp3_with_pictures(
        &track,
        vec![Picture::unchecked(make_png_bytes(64, 64, [1, 2, 3]))
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Png)
            .build()],
    );

    let cached_path = cache
        .get_cover_path(track.clone(), CoverSize::Small)
        .await
        .unwrap();
    assert!(cached_path.is_file());

    // Leave a stale `.tmp` file behind; eviction must remove both `.tmp` and over-budget files.
    let stale_tmp = cache_dir.path().join("sm").join(".stale.tmp");
    fs::write(&stale_tmp, b"partial").unwrap();

    cache.evict_if_needed();
    assert!(!stale_tmp.exists());
    assert!(!cached_path.exists());

    // Re-populate, then verify clear_index preserves disk while clear_all removes disk files.
    let repopulated = cache
        .get_cover_path(track, CoverSize::Small)
        .await
        .unwrap();
    assert!(repopulated.is_file());

    cache.clear_index();
    assert!(repopulated.is_file());

    cache.clear_all();
    assert!(!repopulated.exists());
}
