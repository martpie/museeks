use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ImageReader, Limits};
use indexmap::IndexMap;
use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::picture::PictureType;
use lofty::probe::Probe;
use log::{debug, warn};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use ts_rs::TS;
use uuid::Uuid;

use crate::libs::track::Track;

const SUPPORTED_COVER_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "bmp", "gif"];
const SUPPORTED_COVER_NAMES: [&str; 5] = ["cover", "front", "folder", "album", "albumart"];
const PREFERRED_PICTURE_TYPES: [PictureType; 5] = [
    PictureType::CoverFront,
    PictureType::Illustration,
    PictureType::Other,
    PictureType::Icon,
    PictureType::OtherIcon,
];

const MAX_COVER_FILE_BYTES: u64 = 50 * 1024 * 1024;
const MAX_DECODE_DIMENSION: u32 = 16_384;
const MAX_DECODE_ALLOC_BYTES: u64 = 256 * 1024 * 1024;
const JPEG_QUALITY: u8 = 85;

const DEFAULT_MAX_DISK_BYTES: u64 = 200 * 1024 * 1024;
const DEFAULT_MAX_INDEX_ENTRIES: usize = 2_048;
const EVICTION_CHECK_INTERVAL: usize = 64;
const STALE_TMP_AGE: Duration = Duration::from_secs(60);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
#[serde(rename_all = "lowercase")]
pub enum CoverResolution {
    Small,
    #[default]
    Default,
}

impl CoverResolution {
    fn dir_name(self) -> &'static str {
        match self {
            CoverResolution::Small => "small",
            CoverResolution::Default => "default",
        }
    }

    fn max_dimension(self) -> u32 {
        match self {
            CoverResolution::Small => 128,
            CoverResolution::Default => 512,
        }
    }

    fn from_query_param(value: &str) -> Option<Self> {
        match value {
            "small" => Some(CoverResolution::Small),
            "default" => Some(CoverResolution::Default),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct CoverRequest {
    pub track_id: String,
    pub resolution: CoverResolution,
}

/// Parse a `cover://localhost/<track_id>[?resolution=small|default]` request URI.
pub fn parse_cover_request(
    uri_path: &str,
    uri_query: Option<&str>,
) -> Result<CoverRequest, &'static str> {
    let track_id = uri_path.strip_prefix('/').unwrap_or(uri_path);
    if track_id.is_empty() || track_id.contains(['/', '\\', '\0']) {
        return Err("Invalid cover track ID");
    }

    let mut resolution = CoverResolution::default();
    if let Some(query) = uri_query {
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            if let Some(("resolution", value)) = pair.split_once('=') {
                resolution = CoverResolution::from_query_param(value)
                    .ok_or("Invalid cover resolution parameter")?;
            }
        }
    }

    Ok(CoverRequest {
        track_id: track_id.to_string(),
        resolution,
    })
}

type FileSignature = (Option<SystemTime>, u64);

fn get_file_signature_blocking(path: &Path) -> Option<FileSignature> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok(), meta.len()))
}

async fn get_file_signature_async(path: &Path) -> Option<FileSignature> {
    let meta = tokio::fs::metadata(path).await.ok()?;
    Some((meta.modified().ok(), meta.len()))
}

#[derive(Clone)]
struct TrackCoverEntry {
    track_path: PathBuf,
    /// 32-char lowercase hex SHA-256 prefix of raw cover bytes, or `None` when no cover exists.
    hash: Option<String>,
    track_signature: FileSignature,
    /// Companion paths checked on demand via `stat`: the external cover file for filesystem
    /// hits, or the parent directory + any rejected cover candidates for negative entries.
    checked_files: Vec<(PathBuf, FileSignature)>,
}

impl TrackCoverEntry {
    async fn is_fresh(&self) -> bool {
        if get_file_signature_async(&self.track_path).await != Some(self.track_signature) {
            return false;
        }
        for (path, expected) in &self.checked_files {
            if get_file_signature_async(path).await != Some(*expected) {
                return false;
            }
        }
        true
    }
}

struct ResolvedCover {
    hash: String,
    path: PathBuf,
    /// Populated on fresh encode to skip an immediate disk re-read.
    bytes: Option<Vec<u8>>,
}

struct CoverCacheInner {
    cache_dir: PathBuf,
    max_disk_bytes: u64,
    max_index_entries: usize,
    index: Mutex<IndexMap<String, TrackCoverEntry>>,
    /// Paths for tracks opened via OS file associations (not stored in SQLite).
    opened_track_paths: RwLock<HashMap<String, PathBuf>>,
    write_counter: AtomicUsize,
    decode_semaphore: Arc<Semaphore>,
}

/// Content-addressed disk thumbnail cache backed by a bounded, mtime-validated track-ID index.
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
                opened_track_paths: RwLock::new(HashMap::new()),
                write_counter: AtomicUsize::new(0),
                decode_semaphore: Arc::new(Semaphore::new(concurrency)),
            }),
        };

        for resolution in [CoverResolution::Small, CoverResolution::Default] {
            let dir = cache.resolution_dir(resolution);
            if let Err(err) = fs::create_dir_all(&dir) {
                warn!("Failed to create cover cache directory {:?}: {}", dir, err);
            }
        }
        cache.cleanup_abandoned_temp_files();
        cache
    }

    /// Remove any `.tmp` files left behind by a previous run before writers start.
    fn cleanup_abandoned_temp_files(&self) {
        for resolution in [CoverResolution::Small, CoverResolution::Default] {
            let Ok(entries) = fs::read_dir(self.resolution_dir(resolution)) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("tmp") {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }

    fn resolution_dir(&self, resolution: CoverResolution) -> PathBuf {
        self.inner.cache_dir.join(resolution.dir_name())
    }

    fn thumbnail_path(&self, hash: &str, resolution: CoverResolution) -> PathBuf {
        self.resolution_dir(resolution).join(format!("{hash}.jpg"))
    }

    /// Register tracks opened outside the library DB (e.g. OS file associations).
    pub fn register_opened_tracks(&self, tracks: &[Track]) {
        let mut map = self
            .inner
            .opened_track_paths
            .write()
            .unwrap_or_else(|err| err.into_inner());
        for track in tracks {
            map.insert(track.id.clone(), PathBuf::from(&track.path));
        }
    }

    /// Look up a track's filesystem path from memory without hitting SQLite.
    pub fn get_cached_track_path(&self, track_id: &str) -> Option<PathBuf> {
        if let Some(entry) = self.lookup_index(track_id) {
            return Some(entry.track_path);
        }
        let map = self
            .inner
            .opened_track_paths
            .read()
            .unwrap_or_else(|err| err.into_inner());
        map.get(track_id).cloned()
    }

    fn lookup_index(&self, track_id: &str) -> Option<TrackCoverEntry> {
        self.inner
            .index
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .get(track_id)
            .cloned()
    }

    fn insert_index(&self, track_id: String, entry: TrackCoverEntry) {
        let mut index = self
            .inner
            .index
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if index.contains_key(&track_id) {
            index.shift_remove(&track_id);
        } else if index.len() >= self.inner.max_index_entries {
            index.shift_remove_index(0);
        }
        index.insert(track_id, entry);
    }

    /// Clear the in-memory track index while keeping content-addressed disk thumbnails.
    pub fn clear_index(&self) {
        self.inner
            .index
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clear();
    }

    /// Clear both the in-memory index and all cached thumbnails on disk.
    pub fn reset(&self) {
        self.clear_index();
        for resolution in [CoverResolution::Small, CoverResolution::Default] {
            if let Ok(entries) = fs::read_dir(self.resolution_dir(resolution)) {
                for entry in entries.flatten() {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }

    async fn resolve(
        &self,
        track_id: &str,
        track_path: PathBuf,
        resolution: CoverResolution,
    ) -> Option<ResolvedCover> {
        if let Some(entry) = self.lookup_index(track_id)
            && entry.track_path == track_path
            && entry.is_fresh().await
        {
            let hash = entry.hash?;
            let path = self.thumbnail_path(&hash, resolution);
            if tokio::fs::try_exists(&path).await.unwrap_or(false) {
                return Some(ResolvedCover {
                    hash,
                    path,
                    bytes: None,
                });
            }
        }

        let _permit = self.inner.decode_semaphore.acquire().await.ok()?;
        let cache = self.clone();
        let id = track_id.to_string();
        tokio::task::spawn_blocking(move || cache.resolve_blocking(&id, &track_path, resolution))
            .await
            .ok()?
    }

    /// Resolve a track's cover thumbnail bytes asynchronously (for the `cover://` protocol).
    pub async fn get_cover_bytes(
        &self,
        track_id: &str,
        track_path: PathBuf,
        resolution: CoverResolution,
    ) -> Option<Vec<u8>> {
        let resolved = self.resolve(track_id, track_path, resolution).await?;
        match resolved.bytes {
            Some(bytes) => Some(bytes),
            None => tokio::fs::read(&resolved.path).await.ok(),
        }
    }

    /// Resolve a track's cover thumbnail to a local cached file path on disk.
    pub async fn get_cover_path(
        &self,
        track_id: &str,
        track_path: PathBuf,
        resolution: CoverResolution,
    ) -> Option<PathBuf> {
        self.resolve(track_id, track_path, resolution)
            .await
            .map(|r| r.path)
    }

    /// Remove stale `.tmp` files and evict oldest thumbnails if disk usage exceeds `max_disk_bytes`.
    pub fn evict_if_needed(&self) {
        let now = SystemTime::now();
        let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        let mut total_bytes: u64 = 0;

        for resolution in [CoverResolution::Small, CoverResolution::Default] {
            let Ok(entries) = fs::read_dir(self.resolution_dir(resolution)) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                if !meta.is_file() {
                    continue;
                }
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                if path.extension().and_then(|e| e.to_str()) == Some("tmp") {
                    // Only remove abandoned temp files; skip recent ones so concurrent writes
                    // between `fs::write` and `fs::rename` are never deleted.
                    if now.duration_since(modified).unwrap_or_default() >= STALE_TMP_AGE {
                        let _ = fs::remove_file(&path);
                    }
                    continue;
                }
                let len = meta.len();
                total_bytes = total_bytes.saturating_add(len);
                files.push((path, len, modified));
            }
        }

        if total_bytes <= self.inner.max_disk_bytes {
            return;
        }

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

    fn resolve_blocking(
        &self,
        track_id: &str,
        track_path: &Path,
        resolution: CoverResolution,
    ) -> Option<ResolvedCover> {
        let track_signature = get_file_signature_blocking(track_path)?;

        // 1. Embedded artwork from the audio file's tags.
        for raw_bytes in get_embedded_covers(track_path) {
            if let Some(resolved) = self.ensure_thumbnail_cached(&raw_bytes, resolution) {
                self.insert_index(
                    track_id.to_string(),
                    TrackCoverEntry {
                        track_path: track_path.to_path_buf(),
                        hash: Some(resolved.hash.clone()),
                        track_signature,
                        checked_files: Vec::new(),
                    },
                );
                return Some(resolved);
            }
        }

        // 2. External cover files in the track's immediate directory.
        let mut rejected_candidates: Vec<(PathBuf, FileSignature)> = Vec::new();
        for cover_path in get_covers_from_dir(track_path) {
            let Some(cover_signature) = get_file_signature_blocking(&cover_path) else {
                continue;
            };
            if cover_signature.1 == 0 || cover_signature.1 > MAX_COVER_FILE_BYTES {
                rejected_candidates.push((cover_path, cover_signature));
                continue;
            }
            let Ok(raw_bytes) = fs::read(&cover_path) else {
                rejected_candidates.push((cover_path, cover_signature));
                continue;
            };
            if let Some(resolved) = self.ensure_thumbnail_cached(&raw_bytes, resolution) {
                self.insert_index(
                    track_id.to_string(),
                    TrackCoverEntry {
                        track_path: track_path.to_path_buf(),
                        hash: Some(resolved.hash.clone()),
                        track_signature,
                        checked_files: vec![(cover_path, cover_signature)],
                    },
                );
                return Some(resolved);
            }
            rejected_candidates.push((cover_path, cover_signature));
        }

        // 3. Negative cache entry; invalidated if the track, its parent directory, or any
        //    previously rejected external cover file is modified in place.
        let mut checked_files = rejected_candidates;
        if let Some(parent_dir) = track_path.parent()
            && let Some(parent_signature) = get_file_signature_blocking(parent_dir)
        {
            checked_files.push((parent_dir.to_path_buf(), parent_signature));
        }
        self.insert_index(
            track_id.to_string(),
            TrackCoverEntry {
                track_path: track_path.to_path_buf(),
                hash: None,
                track_signature,
                checked_files,
            },
        );
        None
    }

    fn ensure_thumbnail_cached(
        &self,
        raw_bytes: &[u8],
        resolution: CoverResolution,
    ) -> Option<ResolvedCover> {
        let hash = content_hash(raw_bytes);
        let dest = self.thumbnail_path(&hash, resolution);

        if dest.is_file() {
            return Some(ResolvedCover {
                hash,
                path: dest,
                bytes: None,
            });
        }

        let jpeg_bytes = create_thumbnail(raw_bytes, resolution)?;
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

        let stem = dest.file_stem().and_then(|s| s.to_str()).unwrap_or("cover");
        let tmp = parent.join(format!(".{stem}.{}.tmp", Uuid::new_v4()));

        if let Err(err) = fs::write(&tmp, bytes) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }

        match fs::rename(&tmp, dest) {
            Ok(()) => Ok(()),
            Err(err) => {
                // On Windows, `rename` fails if another thread created the identical
                // content-addressed destination concurrently.
                let _ = fs::remove_file(&tmp);
                if dest.is_file() { Ok(()) } else { Err(err) }
            }
        }
    }
}

/// Compute a 32-character lowercase hex SHA-256 prefix for content addressing.
pub(crate) fn content_hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(32);
    for byte in &digest[..16] {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// Extract embedded picture payloads from an audio file in preference order.
fn get_embedded_covers(track_path: &Path) -> Vec<Vec<u8>> {
    let Ok(tagged_file) = Probe::open(track_path)
        .and_then(|p| p.options(ParseOptions::new().read_properties(false)).read())
    else {
        return Vec::new();
    };

    let Some(tag) = tagged_file
        .primary_tag()
        .filter(|t| !t.pictures().is_empty())
        .or_else(|| tagged_file.tags().iter().find(|t| !t.pictures().is_empty()))
    else {
        return Vec::new();
    };

    let mut ranked: Vec<(usize, &[u8])> = tag
        .pictures()
        .iter()
        .filter(|p| !p.data().is_empty())
        .map(|p| {
            let rank = PREFERRED_PICTURE_TYPES
                .iter()
                .position(|&t| t == p.pic_type())
                .unwrap_or(PREFERRED_PICTURE_TYPES.len());
            (rank, p.data())
        })
        .collect();

    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, data)| data.to_vec()).collect()
}

/// Find valid external cover image files in the track's immediate directory only
/// (case-insensitive names and extensions, deterministic preference order).
pub(crate) fn get_covers_from_dir(track_path: &Path) -> Vec<PathBuf> {
    let Some(entries) = track_path.parent().and_then(|d| fs::read_dir(d).ok()) else {
        return Vec::new();
    };

    let mut matches: Vec<(usize, usize, String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let file_name = path.file_name()?.to_str()?;
            if file_name.starts_with('.') {
                return None;
            }
            let ext = path.extension()?.to_str()?.to_ascii_lowercase();
            let ext_rank = SUPPORTED_COVER_EXTENSIONS.iter().position(|&e| e == ext)?;
            let stem = path.file_stem()?.to_str()?.to_ascii_lowercase();
            let name_rank = SUPPORTED_COVER_NAMES.iter().position(|&n| n == stem)?;
            // Only `stat` matching candidates instead of every audio file in the folder.
            if !path.is_file() {
                return None;
            }
            Some((name_rank, ext_rank, file_name.to_ascii_lowercase(), path))
        })
        .collect();

    matches.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    matches.into_iter().map(|(_, _, _, path)| path).collect()
}

/// Decode raw image bytes (format detected via magic bytes), downscale to fit within `resolution`
/// preserving aspect ratio without upscaling, and encode as JPEG.
pub(crate) fn create_thumbnail(raw_bytes: &[u8], resolution: CoverResolution) -> Option<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(raw_bytes))
        .with_guessed_format()
        .ok()?;

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODE_DIMENSION);
    limits.max_image_height = Some(MAX_DECODE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    reader.limits(limits);

    let img = reader.decode().ok()?;
    let max_dim = resolution.max_dimension();
    let resized = if img.width() > max_dim || img.height() > max_dim {
        img.resize(max_dim, max_dim, FilterType::CatmullRom)
    } else {
        img
    };

    let rgb = resized.to_rgb8();
    let mut output = Vec::new();
    JpegEncoder::new_with_quality(&mut output, JPEG_QUALITY)
        .encode_image(&rgb)
        .ok()?;
    Some(output)
}
