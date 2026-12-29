use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};
use log::warn;
use rayon::iter::IntoParallelRefIterator;
use rayon::iter::ParallelIterator;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::path::PathBuf;
use ts_rs::TS;
use uuid::Uuid;

use crate::libs::database::SUPPORTED_TRACKS_EXTENSIONS;
use crate::libs::error::{AnyResult, MuseeksError};
use crate::libs::utils::is_file_valid;

/**
 * Track
 * represent a single track, id and path should be unique
 */
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromRow, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub struct Track {
    pub id: String,
    pub path: String, // must be unique, ideally, a PathBuf
    // Fields used for display
    pub title: String,
    pub album: String,
    pub album_artist: String,
    pub album_artist_sort: String,
    #[sqlx(json)]
    pub artists: Vec<String>, // JSON
    // Other Metadata
    #[sqlx(json)]
    pub genres: Vec<String>, // JSON
    pub year: Option<u16>,
    pub duration: u32,
    pub track_no: Option<u32>,
    pub track_of: Option<u32>,
    pub disk_no: Option<u32>,
    pub disk_of: Option<u32>,
    pub is_compilation: bool,
}

/**
 * Represents a group of tracks, grouped by "something", lib artist name, or
 * album name
 */
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub struct TrackGroup {
    pub label: String,
    pub genres: Vec<String>,
    pub duration: u32,
    pub year: Option<u16>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub struct Artist {
    pub label: String,
    pub sort_as: String,
    #[sqlx(skip)]
    pub grouping_label: String,
}

pub(crate) fn grouping_label_for(folded: &str) -> String {
    match folded.chars().next() {
        Some(c) if c.is_ascii_alphabetic() => c.to_ascii_uppercase().to_string(),
        _ => "#".to_string(),
    }
}

pub(crate) fn normalize_album_artist_sort(album_artist: &str) -> String {
    let trimmed = album_artist.trim();

    let without_the = if let Some(prefix) = trimmed.get(..4) {
        if prefix.eq_ignore_ascii_case("the ") {
            &trimmed[4..]
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let stripped = without_the.trim_start_matches(|c: char| !c.is_alphanumeric());

    if stripped.is_empty() {
        trimmed.to_string()
    } else {
        stripped.to_string()
    }
}

/// Fold common Latin diacritics to lowercase ASCII for accent-insensitive sorting.
/// Non-Latin characters are preserved lowercased.
pub(crate) fn fold_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());

    for c in input.chars() {
        let folded = match c {
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ą' | 'Ā' | 'Ă' | 'à' | 'á' | 'â' | 'ã' | 'ä'
            | 'å' | 'ą' | 'ā' | 'ă' | 'ả' | 'ạ' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'ầ' | 'ấ' | 'ẩ'
            | 'ẫ' | 'ậ' => Some('a'),
            'Ç' | 'Ć' | 'Č' | 'ç' | 'ć' | 'č' => Some('c'),
            'Ð' | 'Đ' | 'ð' | 'đ' => Some('d'),
            'È' | 'É' | 'Ê' | 'Ë' | 'Ę' | 'Ē' | 'è' | 'é' | 'ê' | 'ë' | 'ę' | 'ē' | 'ẻ' | 'ẽ'
            | 'ẹ' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => Some('e'),
            'Ğ' | 'Ģ' | 'ğ' | 'ģ' => Some('g'),
            'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' | 'İ' | 'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' | 'ỉ' | 'ĩ'
            | 'ị' => Some('i'),
            'Ķ' | 'ķ' => Some('k'),
            'Ł' | 'Ļ' | 'ł' | 'ļ' => Some('l'),
            'Ñ' | 'Ņ' | 'Ń' | 'ñ' | 'ņ' | 'ń' => Some('n'),
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ơ' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ơ'
            | 'ỏ' | 'ọ' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => {
                Some('o')
            }
            'Š' | 'Ś' | 'Ş' | 'š' | 'ś' | 'ş' => Some('s'),
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' | 'Ư' | 'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ư' | 'ủ' | 'ũ'
            | 'ụ' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => Some('u'),
            'Ÿ' | 'Ý' | 'ÿ' | 'ý' | 'ỳ' | 'ỹ' | 'ỵ' | 'ỷ' => Some('y'),
            'Ž' | 'Ź' | 'Ż' | 'ž' | 'ź' | 'ż' => Some('z'),
            _ => None,
        };

        if let Some(ch) = folded {
            out.push(ch);
        } else {
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        }
    }

    out
}

pub(crate) fn resolve_album_artist_and_sort(
    album_artist_tag: Option<&str>,
    album_artist_sort_tag: Option<&str>,
    track_artist_sort_tag: Option<&str>,
    artists: &[String],
) -> (String, String) {
    let explicit_album_artist = album_artist_tag
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());

    let fallback_track_artist = artists
        .iter()
        .find(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());

    let fell_back_to_track_artist =
        explicit_album_artist.is_none() && fallback_track_artist.is_some();

    // Try AlbumArtist, fallback to first artist, then to "Unknown Artist"
    let album_artist = explicit_album_artist
        .or(fallback_track_artist)
        .unwrap_or_else(|| "Unknown Artist".to_string());

    // Use ALBUMARTISTSORT when present; if ALBUMARTIST was absent and we fell back
    // to TrackArtist, also fall back to ARTISTSORT before normalizing.
    let album_artist_sort = album_artist_sort_tag
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .or_else(|| {
            if fell_back_to_track_artist {
                track_artist_sort_tag
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.trim().to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| normalize_album_artist_sort(&album_artist));

    (album_artist, album_artist_sort)
}

/**
 * Generate a Track struct from a Path, or nothing if it is not a valid audio
 * file
 */
pub fn get_track_from_file(path: &PathBuf) -> AnyResult<Track> {
    match Probe::open(path)
        .and_then(|p| p.options(ParseOptions::new().read_cover_art(false)).read())
    {
        Ok(tagged_file) => {
            let id = get_track_id_for_path(path)?;
            let duration =
                u32::try_from(tagged_file.properties().duration().as_secs()).unwrap_or(0);
            let fallback_title = || {
                path.file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("Unknown")
                    .to_string()
            };

            let Some(tag) = tagged_file.primary_tag() else {
                return Ok(Track {
                    id,
                    path: path.to_string_lossy().into_owned(),
                    title: fallback_title(),
                    album: "Unknown".to_string(),
                    album_artist: "Unknown Artist".to_string(),
                    album_artist_sort: "Unknown Artist".to_string(),
                    artists: vec!["Unknown Artist".into()],
                    genres: vec![],
                    year: None,
                    duration,
                    track_no: None,
                    track_of: None,
                    disk_no: None,
                    disk_of: None,
                    is_compilation: false,
                });
            };

            let mut artists: Vec<String> = tag
                .get_strings(ItemKey::TrackArtist)
                .map(ToString::to_string)
                .filter(|s| !s.trim().is_empty())
                .collect();

            if artists.is_empty() {
                artists = tag
                    .get_strings(ItemKey::AlbumArtist)
                    .map(ToString::to_string)
                    .filter(|s| !s.trim().is_empty())
                    .collect();
            }

            if artists.is_empty() {
                artists = vec!["Unknown Artist".into()];
            }

            let (album_artist, album_artist_sort) = resolve_album_artist_and_sort(
                tag.get_string(ItemKey::AlbumArtist),
                tag.get_string(ItemKey::AlbumArtistSortOrder),
                tag.get_string(ItemKey::TrackArtistSortOrder),
                &artists,
            );

            let is_compilation = tag
                .get_string(ItemKey::FlagCompilation)
                .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

            let title = tag
                .get_string(ItemKey::TrackTitle)
                .filter(|s| !s.trim().is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(fallback_title);

            let album = tag
                .get_string(ItemKey::AlbumTitle)
                .filter(|s| !s.trim().is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| "Unknown".to_string());

            Ok(Track {
                id,
                path: path.to_string_lossy().into_owned(),
                title,
                album,
                album_artist,
                album_artist_sort,
                artists,
                genres: tag
                    .get_strings(ItemKey::Genre)
                    .map(ToString::to_string)
                    .filter(|s| !s.is_empty())
                    .collect(),
                year: tag.date().map(|d| d.year),
                duration,
                track_no: tag.track(),
                track_of: tag.track_total(),
                disk_no: tag.disk(),
                disk_of: tag.disk_total(),
                is_compilation,
            })
        }
        Err(err) => {
            warn!("Failed to get ID3 tags: \"{}\". File {:?}", err, path);
            Err(MuseeksError::Lofty(err))
        }
    }
}

/**
 * Generate an ID for a track based on its location.
 *
 * We leverage UUID v3 on tracks paths to easily retrieve tracks by path.
 * This is not great and ideally we should use a DB view instead. One day.
 */
pub fn get_track_id_for_path(path: &PathBuf) -> AnyResult<String> {
    match std::fs::canonicalize(path) {
        Ok(canonicalized_path) => Ok(Uuid::new_v3(
            &Uuid::NAMESPACE_OID,
            canonicalized_path.to_string_lossy().as_bytes(),
        )
        .to_string()),
        Err(err) => {
            warn!(r#"ID could not be generated for path {:?}: {}"#, path, err);
            Err(MuseeksError::IDGeneration(path.clone()))
        }
    }
}

/**
 * Given a list of files, return a potential list of tracks
 */
pub fn get_tracks_from_paths(mut files: Vec<PathBuf>) -> Vec<AnyResult<Track>> {
    files.retain(|path| is_file_valid(path, &SUPPORTED_TRACKS_EXTENSIONS));

    // Build a list of tracks, without importing them to the library
    files
        .par_iter()
        .map(get_track_from_file)
        .collect::<Vec<_>>()
}
