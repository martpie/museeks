use std::path::PathBuf;

use log::debug;
use tauri::http::header::{ACCESS_CONTROL_ALLOW_ORIGIN, CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Method, Response, StatusCode};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime, State};

use crate::libs::cover::{CoverCache, CoverSize, parse_cover_request};
use crate::libs::error::AnyResult;

fn empty_response(status: StatusCode, cache_control: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(CACHE_CONTROL, cache_control)
        .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Vec::new())
        .expect("valid HTTP response")
}

/// Resolve a track's cover art into the content-addressed disk cache and return
/// the local cached image path (for notifications, MediaSession, and OS media controls).
#[tauri::command]
pub async fn get_cover_path(
    cache: State<'_, CoverCache>,
    path: String,
    size: Option<CoverSize>,
) -> AnyResult<Option<String>> {
    let track_path = PathBuf::from(path);
    if !track_path.is_absolute() {
        return Ok(None);
    }

    let resolved = cache
        .get_cover_path(track_path, size.unwrap_or_default())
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

            let cache = CoverCache::new(cache_dir);

            // Clean up stale temp files and enforce disk cache budget in the background.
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
                responder.respond(empty_response(StatusCode::METHOD_NOT_ALLOWED, "no-store"));
                return;
            }

            let cover_req = match parse_cover_request(request.uri().path(), request.uri().query()) {
                Ok(req) => req,
                Err(reason) => {
                    debug!("Rejected cover protocol request: {}", reason);
                    responder.respond(empty_response(StatusCode::BAD_REQUEST, "no-store"));
                    return;
                }
            };

            let cache = ctx.app_handle().state::<CoverCache>().inner().clone();

            tauri::async_runtime::spawn(async move {
                match cache
                    .get_cover_bytes(cover_req.track_path, cover_req.size)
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
                            .header(CACHE_CONTROL, "public, max-age=86400")
                            .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                            .body(body)
                            .expect("valid HTTP response");
                        responder.respond(response);
                    }
                    None => {
                        responder.respond(empty_response(StatusCode::NOT_FOUND, "no-store"));
                    }
                }
            });
        })
        .build()
}
