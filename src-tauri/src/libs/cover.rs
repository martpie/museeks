use std::fmt::Write as _;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageReader, Limits, RgbImage};
use indexmap::IndexMap;
use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::Tag;
use log::{debug, warn};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use ts_rs::TS;
use uuid::Uuid;

/// Supported external cover file extensions (matched case-insensitively), in preference order.
const SUPPORTED_COVER_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "bmp", "gif"];

/// Supported external cover file stems (matched case-insensitively), in preference order.
const SUPPORTED_COVER_NAMES: [&str; 5] = ["cover", "front", "folder", "album", "albumart"];

/// Embedded picture types checked first, in preference order.
const PREFERRED_PICTURE_TYPES: [PictureType; 5] = [
    PictureType::CoverFront,
    PictureType::Illustration,
    PictureType::Other,
    PictureType::Icon,
    PictureType::OtherIcon,
];

/// Maximum raw external cover file size we will attempt to read (50 MiB).
const MAX_COVER_FILE_BYTES: u64 = 50 * 1024 * 1024;

/// Maximum decoded image dimensions / memory allocation to guard against image bombs.
const MAX_DECODE_DIMENSION: u32 = 16_384;
const MAX_DECODE_ALLOC_BYTES: u64 = 256 * 1024 * 1024;

/// Output JPEG encoding quality for cached thumbnails.
const JPEG_QUALITY: u8 = 85;

/// Default disk cache budget (200 MiB).
pub const DEFAULT_MAX_DISK_BYTES: u64 = 200 * 1024 * 1024;

/// Default bounded in-memory track-path -> content-hash index size.
pub const DEFAULT_MAX_INDEX_ENTRIES: usize = 2_048;

/// Run a disk cache eviction check after every N new thumbnail writes.
const EVICTION_CHECK_INTERVAL: usize = 64;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub enum CoverSize {
    #[serde(rename = "sm")]
    Small,
    #[default]
    #[serde(rename = "md")]
    Medium,
}

impl CoverSize {
    pub fn dir_name(self) -> &'static str {
        match self {
            CoverSize::Small => "sm",
            CoverSize::Medium => "md",
        }
    }

    pub fn max_dimension(self) -> u32 {
        match self {
            CoverSize::Small => 128,
            CoverSize::Medium => 512,
        }
    }

    pub fn from_query_param(value: &str) -> Option<Self> {
        match value {
            "sm" => Some(CoverSize::Small),
            "md" => Some(CoverSize::Medium),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct CoverRequest {
    pub track_path: PathBuf,
    pub size: CoverSize,
}

/// Parse a `cover://` custom protocol request URI into a track path and thumbnail bucket.
pub fn parse_cover_request(
    uri_path: &str,
    uri_query: Option<&str>,
) -> Result<CoverRequest, &'static str> {
    let encoded_path = uri_path.strip_prefix('/').unwrap_or(uri_path);
    if encoded_path.is_empty() {
        return Err("Missing cover track path");
    }

    let decoded = percent_encoding::percent_decode_str(encoded_path)
        .decode_utf8()
        .map_err(|_| "Invalid UTF-8 in cover track path")?;

    if decoded.is_empty() || decoded.contains('\0') {
        return Err("Invalid cover track path");
    }

    let track_path = PathBuf::from(decoded.as_ref());
    if !track_path.is_absolute() {
        return Err("Cover track path must be absolute");
    }

    let mut size = CoverSize::default();
    if let Some(query) = uri_query {
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            if let Some((key, value)) = pair.split_once('=')
                && key == "size"
            {
                size = CoverSize::from_query_param(value).ok_or("Invalid cover size parameter")?;
            }
        }
    }

    Ok(CoverRequest { track_path, size })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileStamp {
    modified: Option<SystemTime>,
    len: u64,
}

impl FileStamp {
    fn from_metadata(meta: &fs::Metadata) -> Self {
        Self {
            modified: meta.modified().ok(),
            len: meta.len(),
        }
    }

    fn from_path_blocking(path: &Path) -> Option<Self> {
        fs::metadata(path).ok().map(|m| Self::from_metadata(&m))
    }

    async fn from_path_async(path: &Path) -> Option<Self> {
        tokio::fs::metadata(path)
            .await
            .ok()
            .map(|m| Self::from_metadata(&m))
    }
}

#[derive(Debug, Clone)]
enum CoverSourceStamp {
    /// Embedded cover inside the audio track itself.
    Embedded { track: FileStamp },
    /// External cover file in the track's immediate directory.
    Filesystem {
        track: FileStamp,
        cover_path: PathBuf,
        cover: FileStamp,
    },
    /// No valid cover found; re-check if the track or its parent directory changes.
    None {
        track: FileStamp,
        dir_modified: Option<SystemTime>,
    },
}

#[derive(Debug, Clone)]
struct TrackCoverEntry {
    /// 32-char lowercase hex SHA-256 prefix of the raw cover bytes, or `None` if no cover exists.
    hash: Option<String>,
    stamp: CoverSourceStamp,
}

impl TrackCoverEntry {
    async fn is_fresh_async(&self, track_path: &Path) -> bool {
        let Some(current_track) = FileStamp::from_path_async(track_path).await else {
            return false;
        };

        match &self.stamp {
            CoverSourceStamp::Embedded { track } => &current_track == track,
            CoverSourceStamp::Filesystem {
                track,
                cover_path,
                cover,
            } => {
                if &current_track != track {
                    return false;
                }
                FileStamp::from_path_async(cover_path)
                    .await
                    .is_some_and(|current_cover| &current_cover == cover)
            }
            CoverSourceStamp::None {
                track,
                dir_modified,
            } => {
                if &current_track != track {
                    return false;
                }
                let current_dir_modified = match track_path.parent() {
                    Some(dir) => tokio::fs::metadata(dir)
                        .await
                        .ok()
                        .and_then(|m| m.modified().ok()),
                    None => None,
                };
                &current_dir_modified == dir_modified
            }
        }
    }
}

struct CoverCacheInner {
    cache_dir: PathBuf,
    max_disk_bytes: u64,
    max_index_entries: usize,
    index: Mutex<IndexMap<PathBuf, TrackCoverEntry>>,
    write_counter: AtomicUsize,
    decode_semaphore: Arc<Semaphore>,
}

/// Content-addressed disk thumbnail cache backed by a bounded, mtime-validated in-memory path index.
#[derive(Clone)]
pub struct CoverCache {
    inner: Arc<CoverCacheInner>,
}

impl CoverCache {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self::with_limits(cache_dir, DEFAULT_MAX_DISK_BYTES, DEFAULT_MAX_INDEX_ENTRIES)
    }

    pub fn with_limits(cache_dir: PathBuf, max_disk_bytes: u64, max_index_entries: usize) -> Self {
        let concurrency = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 8))
            .unwrap_or(4);

        let cache = Self {
            inner: Arc::new(CoverCacheInner {
                cache_dir,
                max_disk_bytes,
                max_index_entries: max_index_entries.max(1),
                index: Mutex::new(IndexMap::new()),
                write_counter: AtomicUsize::new(0),
                decode_semaphore: Arc::new(Semaphore::new(concurrency)),
            }),
        };

        cache.ensure_dirs();
        cache
    }

    fn ensure_dirs(&self) {
        for size in [CoverSize::Small, CoverSize::Medium] {
            let dir = self.size_dir(size);
            if let Err(err) = fs::create_dir_all(&dir) {
                warn!("Failed to create cover cache directory {:?}: {}", dir, err);
            }
        }
    }

    fn size_dir(&self, size: CoverSize) -> PathBuf {
        self.inner.cache_dir.join(size.dir_name())
    }

    fn thumbnail_path(&self, hash: &str, size: CoverSize) -> PathBuf {
        self.size_dir(size).join(format!("{hash}.jpg"))
    }

    fn lookup_index(&self, track_path: &Path) -> Option<TrackCoverEntry> {
        let index = self
            .inner
            .index
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        index.get(track_path).cloned()
    }

    fn insert_index(&self, track_path: PathBuf, entry: TrackCoverEntry) {
        let mut index = self
            .inner
            .index
            .lock()
            .unwrap_or_else(|err| err.into_inner());

        // Move existing key to the back (most recently used) or evict the oldest entries when full.
        if index.contains_key(&track_path) {
            index.shift_remove(&track_path);
        } else if index.len() >= self.inner.max_index_entries {
            index.shift_remove_index(0);
        }
        index.insert(track_path, entry);
    }

    /// Clear the in-memory path index while preserving content-addressed disk thumbnails.
    /// Useful on library refresh so modified tags/folder art are re-checked without re-decoding unchanged art.
    pub fn clear_index(&self) {
        let mut index = self
            .inner
            .index
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        index.clear();
    }

    /// Clear both the in-memory index and all cached thumbnails on disk (e.g. on library reset).
    pub fn clear_all(&self) {
        self.clear_index();
        for size in [CoverSize::Small, CoverSize::Medium] {
            let dir = self.size_dir(size);
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }

    /// Resolve a track's cover thumbnail bytes asynchronously (for the `cover://` protocol).
    pub async fn get_cover_bytes(&self, track_path: PathBuf, size: CoverSize) -> Option<Vec<u8>> {
        // Fast path: check mtime-validated in-memory index without blocking the executor.
        if let Some(entry) = self.lookup_index(&track_path)
            && entry.is_fresh_async(&track_path).await
        {
            match entry.hash {
                None => return None,
                Some(ref hash) => {
                    let path = self.thumbnail_path(hash, size);
                    if let Ok(bytes) = tokio::fs::read(&path).await {
                        return Some(bytes);
                    }
                }
            }
        }

        // Slow path: bound concurrent extraction/decoding and run off the async executor.
        let _permit = self.inner.decode_semaphore.acquire().await.ok()?;
        let cache = self.clone();
        let result = tokio::task::spawn_blocking(move || cache.resolve_blocking(&track_path, size))
            .await
            .ok()??;

        match result.bytes {
            Some(bytes) => Some(bytes),
            None => tokio::fs::read(&result.path).await.ok(),
        }
    }

    /// Resolve a track's cover thumbnail to a local cached file path on disk
    /// (for OS notifications, MediaSession, and native media controls).
    pub async fn get_cover_path(&self, track_path: PathBuf, size: CoverSize) -> Option<PathBuf> {
        if let Some(entry) = self.lookup_index(&track_path)
            && entry.is_fresh_async(&track_path).await
        {
            match entry.hash {
                None => return None,
                Some(ref hash) => {
                    let path = self.thumbnail_path(hash, size);
                    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
                        return Some(path);
                    }
                }
            }
        }

        let _permit = self.inner.decode_semaphore.acquire().await.ok()?;
        let cache = self.clone();
        let result = tokio::task::spawn_blocking(move || cache.resolve_blocking(&track_path, size))
            .await
            .ok()??;

        Some(result.path)
    }

    /// Remove stale `.tmp` files and evict oldest thumbnails if disk usage exceeds `max_disk_bytes`.
    pub fn evict_if_needed(&self) {
        let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        let mut total_bytes: u64 = 0;

        for size in [CoverSize::Small, CoverSize::Medium] {
            let dir = self.size_dir(size);
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };

            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("tmp") {
                    let _ = fs::remove_file(&path);
                    continue;
                }

                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                if !meta.is_file() {
                    continue;
                }

                let len = meta.len();
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                total_bytes = total_bytes.saturating_add(len);
                files.push((path, len, modified));
            }
        }

        if total_bytes <= self.inner.max_disk_bytes {
            return;
        }

        // Evict oldest thumbnails until we are back under 80% of the disk budget.
        let target_bytes = (self.inner.max_disk_bytes / 5) * 4;
        files.sort_by_key(|(_, _, modified)| *modified);

        let mut evicted = 0usize;
        for (path, len, _) in files {
            if total_bytes <= target_bytes {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                total_bytes = total_bytes.saturating_sub(len);
                evicted += 1;
            }
        }

        if evicted > 0 {
            debug!(
                "Evicted {} cached cover thumbnail(s); cache size is now {} bytes",
                evicted, total_bytes
            );
        }
    }

    fn resolve_blocking(&self, track_path: &Path, size: CoverSize) -> Option<ResolvedCover> {
        let track_stamp = FileStamp::from_path_blocking(track_path)?;

        // 1. Try embedded artwork from the audio file's tags.
        for raw_bytes in extract_embedded_covers(track_path) {
            if let Some(resolved) = self.ensure_thumbnail_cached(&raw_bytes, size) {
                self.insert_index(
                    track_path.to_path_buf(),
                    TrackCoverEntry {
                        hash: Some(resolved.hash.clone()),
                        stamp: CoverSourceStamp::Embedded { track: track_stamp },
                    },
                );
                return Some(resolved);
            }
        }

        // 2. Fallback to external cover files in the track's immediate directory.
        for cover_path in find_filesystem_covers(track_path) {
            let Some(cover_stamp) = FileStamp::from_path_blocking(&cover_path) else {
                continue;
            };
            if cover_stamp.len == 0 || cover_stamp.len > MAX_COVER_FILE_BYTES {
                continue;
            }
            let Ok(raw_bytes) = fs::read(&cover_path) else {
                continue;
            };

            if let Some(resolved) = self.ensure_thumbnail_cached(&raw_bytes, size) {
                self.insert_index(
                    track_path.to_path_buf(),
                    TrackCoverEntry {
                        hash: Some(resolved.hash.clone()),
                        stamp: CoverSourceStamp::Filesystem {
                            track: track_stamp,
                            cover_path,
                            cover: cover_stamp,
                        },
                    },
                );
                return Some(resolved);
            }
        }

        // 3. No valid cover found; record a negative entry so repeated views skip disk/tag work
        //    until the track or its parent directory is modified.
        let dir_modified = track_path
            .parent()
            .and_then(|dir| fs::metadata(dir).ok())
            .and_then(|m| m.modified().ok());

        self.insert_index(
            track_path.to_path_buf(),
            TrackCoverEntry {
                hash: None,
                stamp: CoverSourceStamp::None {
                    track: track_stamp,
                    dir_modified,
                },
            },
        );

        None
    }

    fn ensure_thumbnail_cached(&self, raw_bytes: &[u8], size: CoverSize) -> Option<ResolvedCover> {
        let hash = content_hash(raw_bytes);
        let dest = self.thumbnail_path(&hash, size);

        // Content-addressed disk hit: identical art across tracks of an album skips decode/resize.
        if dest.is_file() {
            return Some(ResolvedCover {
                hash,
                path: dest,
                bytes: None,
            });
        }

        let jpeg_bytes = encode_thumbnail_jpeg(raw_bytes, size)?;

        if let Err(err) = self.write_thumbnail_atomic(&dest, &jpeg_bytes) {
            warn!("Failed to write cached cover thumbnail {:?}: {}", dest, err);
            return None;
        }

        let writes = self.inner.write_counter.fetch_add(1, Ordering::Relaxed) + 1;
        if writes.is_multiple_of(EVICTION_CHECK_INTERVAL) {
            self.evict_if_needed();
        }

        Some(ResolvedCover {
            hash,
            path: dest,
            bytes: Some(jpeg_bytes),
        })
    }

    fn write_thumbnail_atomic(&self, dest: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let parent = dest
            .parent()
            .ok_or_else(|| std::io::Error::other("Missing cache directory"))?;
        fs::create_dir_all(parent)?;

        let file_name = dest
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("cover");
        let tmp = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4()));

        if let Err(err) = fs::write(&tmp, bytes) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }

        match fs::rename(&tmp, dest) {
            Ok(()) => Ok(()),
            Err(err) => {
                // On Windows, `rename` fails if another thread created the identical
                // content-addressed destination file concurrently.
                let _ = fs::remove_file(&tmp);
                if dest.is_file() { Ok(()) } else { Err(err) }
            }
        }
    }
}

struct ResolvedCover {
    hash: String,
    path: PathBuf,
    /// Populated when freshly encoded to avoid an immediate disk re-read.
    bytes: Option<Vec<u8>>,
}

/// Compute a 32-character lowercase hex SHA-256 prefix for content addressing.
pub fn content_hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(32);
    for byte in &digest[..16] {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// Extract embedded picture payloads from an audio file in preference order.
pub fn extract_embedded_covers(track_path: &Path) -> Vec<Vec<u8>> {
    let tagged_file = match Probe::open(track_path)
        .and_then(|p| p.options(ParseOptions::new().read_properties(false)).read())
    {
        Ok(file) => file,
        Err(_) => return Vec::new(),
    };

    let mut candidates: Vec<Vec<u8>> = Vec::new();
    let mut collect_from_tag = |tag: &Tag| {
        let mut seen_indices = Vec::new();

        for pic_type in PREFERRED_PICTURE_TYPES {
            for (idx, pic) in tag.pictures().iter().enumerate() {
                if pic.pic_type() == pic_type
                    && !pic.data().is_empty()
                    && !seen_indices.contains(&idx)
                {
                    seen_indices.push(idx);
                    candidates.push(pic.data().to_vec());
                }
            }
        }

        for (idx, pic) in tag.pictures().iter().enumerate() {
            if !pic.data().is_empty() && !seen_indices.contains(&idx) {
                seen_indices.push(idx);
                candidates.push(pic.data().to_vec());
            }
        }
    };

    if let Some(primary) = tagged_file.primary_tag() {
        collect_from_tag(primary);
    }

    for tag in tagged_file.tags() {
        if tagged_file
            .primary_tag()
            .is_some_and(|primary| std::ptr::eq(primary, tag))
        {
            continue;
        }
        collect_from_tag(tag);
    }

    candidates
}

/// Find valid external cover image files in the track's immediate directory only
/// (case-insensitive names and extensions, deterministic preference order).
pub fn find_filesystem_covers(track_path: &Path) -> Vec<PathBuf> {
    let Some(dir_path) = track_path.parent() else {
        return Vec::new();
    };

    let Ok(entries) = fs::read_dir(dir_path) else {
        return Vec::new();
    };

    let mut matches: Vec<(usize, usize, String, PathBuf)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();

        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };

        // Ignore hidden dotfiles.
        if file_name.starts_with('.') {
            continue;
        }

        // Only consider regular files (or symlinks resolving to files), never subdirectories.
        if !path.is_file() {
            continue;
        }

        let Some(ext) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
        else {
            continue;
        };

        let Some(ext_rank) = SUPPORTED_COVER_EXTENSIONS.iter().position(|&e| e == ext) else {
            continue;
        };

        let Some(stem) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
        else {
            continue;
        };

        let Some(name_rank) = SUPPORTED_COVER_NAMES.iter().position(|&n| n == stem) else {
            continue;
        };

        matches.push((name_rank, ext_rank, file_name.to_ascii_lowercase(), path));
    }

    matches.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    matches.into_iter().map(|(_, _, _, path)| path).collect()
}

/// Decode raw image bytes (format detected via magic bytes), downscale to fit within `size`
/// preserving aspect ratio without upscaling, and encode as JPEG.
pub fn encode_thumbnail_jpeg(raw_bytes: &[u8], size: CoverSize) -> Option<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(raw_bytes))
        .with_guessed_format()
        .ok()?;

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODE_DIMENSION);
    limits.max_image_height = Some(MAX_DECODE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    reader.limits(limits);

    let img = reader.decode().ok()?;
    let max_dim = size.max_dimension();

    let resized = if img.width() > max_dim || img.height() > max_dim {
        img.resize(max_dim, max_dim, FilterType::CatmullRom)
    } else {
        img
    };

    let rgb = dynamic_to_rgb8(resized);
    let mut output = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut output, JPEG_QUALITY);
    encoder.encode_image(&rgb).ok()?;
    Some(output)
}

/// Convert a `DynamicImage` to RGB8, compositing transparent pixels over black so
/// RGBA PNG/WebP covers never leak uninitialized RGB values in transparent regions.
fn dynamic_to_rgb8(img: DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }

    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut rgb = RgbImage::new(width, height);

    for (src, dst) in rgba.pixels().zip(rgb.pixels_mut()) {
        let alpha = u16::from(src[3]);
        dst[0] = ((u16::from(src[0]) * alpha) / 255) as u8;
        dst[1] = ((u16::from(src[1]) * alpha) / 255) as u8;
        dst[2] = ((u16::from(src[2]) * alpha) / 255) as u8;
    }

    rgb
}
