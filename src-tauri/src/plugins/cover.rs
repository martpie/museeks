use std::path::PathBuf;

use log::{debug, warn};
use tauri::http::header::{ACCESS_CONTROL_ALLOW_ORIGIN, CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Method, Response, StatusCode};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, Runtime, State};

use crate::libs::cover::{CoverCache, CoverResolution, parse_cover_request};
use crate::libs::error::AnyResult;
use crate::plugins::db::DBState;

fn empty_response(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(CACHE_CONTROL, "no-store")
        .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Vec::new())
        .expect("valid HTTP response")
}

async fn resolve_track_path<R: Runtime>(
    app: &AppHandle<R>,
    cache: &CoverCache,
    track_id: &str,
) -> Option<PathBuf> {
    if let Some(path) = cache.get_cached_track_path(track_id) {
        return Some(path);
    }

    let db_state = app.try_state::<DBState>()?;
    let mut db = db_state.get_lock().await;
    db.get_track(track_id)
        .await
        .ok()
        .flatten()
        .map(|track| PathBuf::from(track.path))
}

/// Resolve a track's cover art by track ID into the content-addressed disk cache
/// and return the local cached image path (for notifications, MediaSession, and OS media controls).
#[tauri::command]
pub async fn get_cover_path<R: Runtime>(
    app: AppHandle<R>,
    cache: State<'_, CoverCache>,
    id: String,
    resolution: Option<CoverResolution>,
) -> AnyResult<Option<String>> {
    let Some(track_path) = resolve_track_path(&app, &cache, &id).await else {
        return Ok(None);
    };

    let resolved = cache
        .get_cover_path(&id, track_path, resolution.unwrap_or_default())
        .await;

    Ok(resolved.map(|p| p.to_string_lossy().into_owned()))
}

/**
 * Module in charge of extracting, caching, and serving album cover art via the
 * `cover://` custom URI scheme protocol and local file path lookup command.
 */
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::<R>::new("cover")
        .invoke_handler(tauri::generate_handler![get_cover_path])
        .setup(|app_handle, _api| {
            let cache_dir = app_handle
                .path()
                .app_cache_dir()
                .unwrap_or_else(|_| {
                    dirs::cache_dir()
                        .unwrap_or_else(std::env::temp_dir)
                        .join("museeks")
                })
                .join("covers");

            let cache = CoverCache::new(cache_dir.clone());

            // Allow `asset://` to serve cached thumbnails (for MediaSession artwork),
            // since Linux/Flatpak cache directories live under leading-dot paths like `~/.cache`.
            if let Err(err) = app_handle
                .asset_protocol_scope()
                .allow_directory(&cache_dir, true)
            {
                warn!(
                    "Failed to allow cover cache directory {:?} in asset protocol scope: {}",
                    cache_dir, err
                );
            }

            let startup_cache = cache.clone();
            std::thread::spawn(move || {
                startup_cache.evict_if_needed();
            });

            app_handle.manage(cache);
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("cover", |ctx, request, responder| {
            let method = request.method().clone();
            if method != Method::GET && method != Method::HEAD {
                responder.respond(empty_response(StatusCode::METHOD_NOT_ALLOWED));
                return;
            }

            let cover_req = match parse_cover_request(request.uri().path(), request.uri().query()) {
                Ok(req) => req,
                Err(reason) => {
                    debug!("Rejected cover protocol request: {}", reason);
                    responder.respond(empty_response(StatusCode::BAD_REQUEST));
                    return;
                }
            };

            let app_handle = ctx.app_handle().clone();
            let cache = app_handle.state::<CoverCache>().inner().clone();

            tauri::async_runtime::spawn(async move {
                let Some(track_path) =
                    resolve_track_path(&app_handle, &cache, &cover_req.track_id).await
                else {
                    responder.respond(empty_response(StatusCode::NOT_FOUND));
                    return;
                };

                match cache
                    .get_cover_bytes(&cover_req.track_id, track_path, cover_req.resolution)
                    .await
                {
                    Some(bytes) => {
                        let body = if method == Method::HEAD {
                            Vec::new()
                        } else {
                            bytes
                        };
                        let response = Response::builder()
                            .status(StatusCode::OK)
                            .header(CONTENT_TYPE, "image/jpeg")
                            .header(CACHE_CONTROL, "no-store")
                            .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                            .body(body)
                            .expect("valid HTTP response");
                        responder.respond(response);
                    }
                    None => responder.respond(empty_response(StatusCode::NOT_FOUND)),
                }
            });
        })
        .build()
}
