use log::{error, info};
use sqlx::sqlite::{SqliteAutoVacuum, SqliteConnectOptions, SqliteJournalMode};
use sqlx::{Connection, SqliteConnection};
use std::path::PathBuf;
use tauri::Emitter;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tokio::sync::{Mutex, MutexGuard};

use crate::libs::database::{
    DB, SUPPORTED_PLAYLISTS_EXTENSIONS, ScanResult, write_m3u_playlist,
};
use crate::libs::error::{AnyResult, MuseeksError, handle_fatal_error};
use crate::libs::events::IPCEvent;
use crate::libs::migrations::{ScanStatus, run_migrations};
use crate::libs::playlist::Playlist;
use crate::libs::track::{Artist, Track, TrackGroup};

use super::config::get_storage_dir;

// Connection is mutable, so we must wrap the state in a mutex to make sure there
// are no concurrency issues
pub struct DBState(Mutex<DB>);

impl DBState {
    pub async fn get_lock(&self) -> MutexGuard<'_, DB> {
        self.0.lock().await
    }
}

/**
 * Database setup
 */
async fn setup() -> AnyResult<DB> {
    let database_path = get_storage_dir().join("museeks.db");

    info!("Opening connection to database: {:?}", database_path);

    let options = SqliteConnectOptions::new()
        .filename(&database_path)
        .create_if_missing(true)
        .optimize_on_close(true, None)
        .auto_vacuum(SqliteAutoVacuum::Incremental)
        .journal_mode(SqliteJournalMode::Wal);

    let mut connection = SqliteConnection::connect_with(&options).await?;

    // Clear Journal
    sqlx::query("PRAGMA  wal_checkpoint(TRUNCATE)")
        .execute(&mut connection)
        .await?;

    info!("Run possible migrations");

    run_migrations(&mut connection).await?;

    Ok(DB { connection })
}

#[tauri::command]
async fn scan_library<R: Runtime>(
    window: tauri::Window<R>,
    db_state: State<'_, DBState>,
    import_paths: Vec<PathBuf>,
    refresh: bool,
) -> AnyResult<ScanResult> {
    let mut db = db_state.get_lock().await;
    let webview_window = window.get_webview_window("main").unwrap();

    db.scan_library(&import_paths, refresh, |progress| {
        let _ = webview_window.emit(IPCEvent::LibraryScanProgress.as_ref(), progress);
    })
    .await
}

#[tauri::command]
async fn get_all_tracks(db_state: State<'_, DBState>) -> AnyResult<Vec<Track>> {
    db_state.get_lock().await.get_all_tracks().await
}

#[tauri::command]
async fn get_tracks(db_state: State<'_, DBState>, ids: Vec<String>) -> AnyResult<Vec<Track>> {
    db_state.get_lock().await.get_tracks(&ids).await
}

#[tauri::command]
async fn get_track(db_state: State<'_, DBState>, id: String) -> AnyResult<Option<Track>> {
    db_state.get_lock().await.get_track(&id).await
}

#[tauri::command]
async fn update_track(db_state: State<'_, DBState>, track: Track) -> AnyResult<Track> {
    db_state.get_lock().await.update_track(track).await
}

#[tauri::command]
async fn remove_tracks(db_state: State<'_, DBState>, ids: Vec<String>) -> AnyResult<()> {
    db_state.get_lock().await.remove_tracks(&ids).await
}

#[tauri::command]
async fn get_artists(db_state: State<'_, DBState>) -> AnyResult<Vec<Artist>> {
    db_state.get_lock().await.get_artists().await
}

#[tauri::command]
async fn get_artist_tracks(
    db_state: State<'_, DBState>,
    artist: String,
) -> AnyResult<Vec<TrackGroup>> {
    db_state.get_lock().await.get_artist_tracks(artist).await
}

#[tauri::command]
async fn get_compilation_albums(db_state: State<'_, DBState>) -> AnyResult<Vec<TrackGroup>> {
    db_state.get_lock().await.get_compilation_albums().await
}

#[tauri::command]
async fn has_compilations(db_state: State<'_, DBState>) -> AnyResult<bool> {
    db_state.get_lock().await.has_compilations().await
}

#[tauri::command]
async fn get_all_playlists(db_state: State<'_, DBState>) -> AnyResult<Vec<Playlist>> {
    db_state.get_lock().await.get_all_playlists().await
}

#[tauri::command]
async fn get_playlist(db_state: State<'_, DBState>, id: String) -> AnyResult<Playlist> {
    match db_state.get_lock().await.get_playlist(&id).await {
        Ok(Some(playlist)) => Ok(playlist),
        Ok(None) => Err(MuseeksError::PlaylistNotFound),
        Err(err) => Err(err),
    }
}

#[tauri::command]
async fn create_playlist(
    db_state: State<'_, DBState>,
    name: String,
    ids: Vec<String>,
    import_path: Option<PathBuf>,
) -> AnyResult<Playlist> {
    db_state
        .get_lock()
        .await
        .create_playlist(name, ids, import_path)
        .await
}

#[tauri::command]
async fn rename_playlist(
    db_state: State<'_, DBState>,
    id: String,
    name: String,
) -> AnyResult<Playlist> {
    db_state.get_lock().await.rename_playlist(&id, name).await
}

#[tauri::command]
async fn set_playlist_tracks(
    db_state: State<'_, DBState>,
    id: String,
    tracks: Vec<String>,
) -> AnyResult<Playlist> {
    db_state
        .get_lock()
        .await
        .set_playlist_tracks(&id, tracks)
        .await
}

#[tauri::command]
async fn export_playlist<R: Runtime>(
    window: tauri::Window<R>,
    db_state: State<'_, DBState>,
    id: String,
) -> AnyResult<()> {
    let mut db = db_state.get_lock().await;

    let Some(playlist) = db.get_playlist(&id).await? else {
        return Ok(());
    };

    let tracks = db.get_tracks(&playlist.tracks).await?;

    window
        .dialog()
        .file()
        .add_filter("playlist", &SUPPORTED_PLAYLISTS_EXTENSIONS)
        .save_file(move |maybe_playlist_path| {
            let playlist_path = match maybe_playlist_path {
                Some(FilePath::Path(path)) => path,
                _ => return,
            };

            if let Err(err) = write_m3u_playlist(&playlist_path, &tracks) {
                error!("Failed to export playlist to {:?}: {}", playlist_path, err);
            }
        });

    Ok(())
}

#[tauri::command]
async fn delete_playlist(db_state: State<'_, DBState>, id: String) -> AnyResult<()> {
    db_state.get_lock().await.delete_playlist(&id).await
}

#[tauri::command]
async fn reset(db_state: State<'_, DBState>) -> AnyResult<()> {
    info!("Resetting DB...");

    db_state.get_lock().await.reset().await
}

#[tauri::command]
async fn get_scan_status(db_state: State<'_, DBState>) -> AnyResult<ScanStatus> {
    db_state.get_lock().await.get_scan_status().await
}

/**
 * Database plugin, exposing commands and state
 */
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::<R>::new("database")
        .invoke_handler(tauri::generate_handler![
            get_all_tracks,
            get_tracks,
            get_track,
            remove_tracks,
            update_track,
            get_artists,
            get_artist_tracks,
            get_compilation_albums,
            has_compilations,
            get_all_playlists,
            get_playlist,
            get_playlist,
            create_playlist,
            rename_playlist,
            set_playlist_tracks,
            export_playlist,
            delete_playlist,
            reset,
            scan_library,
            get_scan_status,
        ])
        .setup(|app_handle, _api| {
            match tauri::async_runtime::block_on(setup()) {
                Ok(db) => {
                    app_handle.manage(DBState(Mutex::new(db)));
                }
                Err(err) => {
                    handle_fatal_error(app_handle, err);
                }
            }

            Ok(())
        })
        .build()
}
