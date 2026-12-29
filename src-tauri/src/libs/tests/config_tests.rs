use std::path::PathBuf;
use uuid::Uuid;

use crate::libs::init::load_or_init_config;
use crate::plugins::config::{DefaultView, Repeat, SYSTEM_THEME, SortBy, SortOrder};
use crate::plugins::file_associations::get_tracks_from_args;

fn temp_config_path() -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("museeks_config_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("config.toml");
    (dir, file)
}

#[test]
fn load_or_init_config_creates_defaults_backfills_partial_and_recovers_corrupt_toml() {
    let (dir, path) = temp_config_path();

    let fresh = load_or_init_config(path.clone()).unwrap();
    let cfg = fresh.get().unwrap();
    assert_eq!(cfg.language, "en");
    assert_eq!(cfg.theme, SYSTEM_THEME);
    assert_eq!(cfg.audio_volume, 1.0);
    assert_eq!(cfg.audio_playback_rate, Some(1.0));
    assert!(!cfg.audio_muted);
    assert!(!cfg.audio_shuffle);
    assert!(matches!(cfg.audio_repeat, Repeat::None));
    assert!(matches!(cfg.default_view, DefaultView::Library));
    assert!(matches!(cfg.library_sort_by, SortBy::Artist));
    assert!(matches!(cfg.library_sort_order, SortOrder::Asc));
    assert!(cfg.auto_update_checker);
    assert!(path.exists());

    std::fs::write(
        &path,
        "language = \"fr\"\naudio_volume = 0.42\nlibrary_autorefresh = true\n",
    )
    .unwrap();
    let partial = load_or_init_config(path.clone()).unwrap();
    let partial_cfg = partial.get().unwrap();
    assert_eq!(partial_cfg.language, "fr");
    assert!((partial_cfg.audio_volume - 0.42).abs() < 1e-6);
    assert!(partial_cfg.library_autorefresh);
    assert_eq!(partial_cfg.theme, SYSTEM_THEME);
    assert!(partial_cfg.auto_update_checker);

    std::fs::write(&path, "this is = [not valid toml").unwrap();
    let recovered = load_or_init_config(path.clone()).unwrap();
    let recovered_cfg = recovered.get().unwrap();
    assert_eq!(recovered_cfg.language, "en");
    assert_eq!(recovered_cfg.theme, SYSTEM_THEME);

    let reloaded = load_or_init_config(path.clone()).unwrap();
    assert_eq!(reloaded.get().unwrap().language, "en");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_manager_persists_updates_sleepblocker_default_view_and_menu_bar() {
    let (dir, path) = temp_config_path();

    let manager = load_or_init_config(path.clone()).unwrap();
    let mut updated = manager.get().unwrap();
    updated.theme = "dark".to_string();
    updated.audio_volume = 0.75;
    updated.audio_repeat = Repeat::All;
    updated.dismissed_scan_version = 1;
    manager.update(updated).unwrap();

    manager.set_sleepblocker(true).unwrap();
    manager.set_default_view(DefaultView::Playlists).unwrap();
    #[cfg(not(target_os = "macos"))]
    manager.set_menu_bar_visible(true).unwrap();

    let reloaded = load_or_init_config(path.clone()).unwrap();
    let cfg = reloaded.get().unwrap();
    assert_eq!(cfg.theme, "dark");
    assert!((cfg.audio_volume - 0.75).abs() < 1e-6);
    assert!(matches!(cfg.audio_repeat, Repeat::All));
    assert_eq!(cfg.dismissed_scan_version, 1);
    assert!(cfg.sleepblocker);
    assert!(matches!(cfg.default_view, DefaultView::Playlists));
    #[cfg(not(target_os = "macos"))]
    assert!(cfg.menu_bar_visible);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_associations_handles_empty_flags_missing_and_mixed_inputs() {
    assert!(get_tracks_from_args(vec![]).is_none());
    assert!(get_tracks_from_args(vec!["museeks".to_string()]).is_none());
    assert!(
        get_tracks_from_args(vec![
            "museeks".to_string(),
            "--flag".to_string(),
            "/does/not/exist.mp3".to_string(),
        ])
        .is_none()
    );

    let dir = std::env::temp_dir().join(format!("museeks_fa_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let txt = dir.join("readme.txt");
    std::fs::write(&txt, "hello").unwrap();

    let mp3 = dir.join("sample.mp3");
    let mut frame = vec![0u8; 417];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x90;
    frame[3] = 0x00;
    let mut data = Vec::with_capacity(frame.len() * 2);
    data.extend_from_slice(&frame);
    data.extend_from_slice(&frame);
    std::fs::write(&mp3, &data).unwrap();

    let corrupt_mp3 = dir.join("corrupt.mp3");
    std::fs::write(&corrupt_mp3, b"not audio bytes").unwrap();

    let tracks = get_tracks_from_args(vec![
        "museeks".to_string(),
        "--verbose".to_string(),
        txt.to_string_lossy().into_owned(),
        corrupt_mp3.to_string_lossy().into_owned(),
        mp3.to_string_lossy().into_owned(),
    ])
    .unwrap();

    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].title, "sample.mp3");
}
