use std::fs;
use std::path::PathBuf;
use std::str::FromStr;

use base64::prelude::{BASE64_STANDARD, Engine as _};
use lofty::file::TaggedFileExt;
use lofty::picture::{MimeType, PictureType};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, Runtime};
use uuid::Uuid;

use crate::libs::error::AnyResult;
use crate::libs::utils::scan_dir;

const SUPPORTED_COVER_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "bmp", "gif"];
const SUPPORTED_COVER_NAMES: [&str; 5] = ["album", "albumart", "folder", "cover", "front"];

fn extract_embedded_cover(path: &str) -> Option<(Vec<u8>, &'static str)> {
    let tagged_file = lofty::read_from_path(path).ok()?;
    let primary_tag = tagged_file.primary_tag()?;

    let cover = primary_tag
        .get_picture_type(PictureType::CoverFront)
        .or_else(|| primary_tag.get_picture_type(PictureType::Illustration))
        .or_else(|| primary_tag.get_picture_type(PictureType::Other))
        .or_else(|| primary_tag.get_picture_type(PictureType::Icon))
        .or_else(|| primary_tag.get_picture_type(PictureType::OtherIcon))?;

    let ext = match cover.mime_type() {
        Some(MimeType::Png) => "png",
        Some(MimeType::Jpeg) => "jpg",
        Some(MimeType::Tiff) => "tiff",
        Some(MimeType::Bmp) => "bmp",
        Some(MimeType::Gif) => "gif",
        _ => return None,
    };

    Some((cover.data().to_vec(), ext))
}

#[memoize::memoize]
fn get_cover_from_id3(path: String) -> Option<String> {
    let (bytes, ext) = extract_embedded_cover(&path)?;
    let cover_base64 = BASE64_STANDARD.encode(bytes);
    Some(format!("data:{};base64,{}", ext, cover_base64))
}

#[memoize::memoize]
fn get_cover_from_filesystem(path: String) -> Option<String> {
    let dir_path = PathBuf::from_str(&path).ok()?.parent()?.to_path_buf();

    scan_dir(&dir_path, &SUPPORTED_COVER_EXTENSIONS)
        .iter()
        .find(|file| {
            let file_stem = file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("???")
                .to_lowercase();

            SUPPORTED_COVER_NAMES.contains(&file_stem.as_str())
        })
        .and_then(|path| path.to_str().map(Into::into))
}

pub fn get_cover_file_path(path: &str) -> Option<PathBuf> {
    if let Some((bytes, ext)) = extract_embedded_cover(path) {
        let cache_dir = std::env::temp_dir().join("museeks-covers");
        if fs::create_dir_all(&cache_dir).is_ok() {
            let id = Uuid::new_v3(&Uuid::NAMESPACE_OID, path.as_bytes());
            let file_path = cache_dir.join(format!("{}.{}", id, ext));
            if file_path.exists() || fs::write(&file_path, bytes).is_ok() {
                return Some(file_path);
            }
        }
    }

    get_cover_from_filesystem(path.to_string()).map(PathBuf::from)
}

#[tauri::command]
pub async fn get_cover<R: Runtime>(
    app_handle: AppHandle<R>,
    path: String,
) -> AnyResult<Option<String>> {
    match get_cover_from_id3(path.clone()) {
        Some(data_uri) => Ok(Some(data_uri)),
        None => {
            let fs_cover = get_cover_from_filesystem(path);
            if let Some(ref cover_path) = fs_cover {
                let _ = app_handle.asset_protocol_scope().allow_file(cover_path);
            }
            Ok(fs_cover)
        }
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::<R>::new("cover")
        .invoke_handler(tauri::generate_handler![get_cover])
        .build()
}
