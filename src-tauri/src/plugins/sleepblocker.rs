use std::sync::Mutex;

use log::{info, warn};
use nosleep::{NoSleep, NoSleepType};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, Runtime, State};

use crate::libs::error::{AnyResult, MuseeksError};
use crate::plugins::config::ConfigManager;

struct SleepBlockerInner {
    nosleep: Option<NoSleep>,
    enabled: bool,
    is_playing: bool,
    active: bool,
}

impl SleepBlockerInner {
    fn reconcile(&mut self) -> AnyResult<()> {
        let should_block = self.enabled && self.is_playing;
        if should_block == self.active {
            return Ok(());
        }

        let Some(nosleep) = self.nosleep.as_mut() else {
            return Ok(());
        };

        if should_block {
            nosleep.start(NoSleepType::PreventUserIdleSystemSleep)?;
            self.active = true;
            info!("Sleepblocker activated for active playback");
        } else {
            nosleep.stop()?;
            self.active = false;
            info!("Sleepblocker released");
        }

        Ok(())
    }
}

pub struct SleepBlockerState(Mutex<SleepBlockerInner>);

pub fn sync_playback<R: Runtime>(app_handle: &AppHandle<R>, is_playing: bool) {
    let Some(state) = app_handle.try_state::<SleepBlockerState>() else {
        return;
    };

    if let Ok(mut inner) = state.0.lock() {
        inner.is_playing = is_playing;
        if let Err(err) = inner.reconcile() {
            warn!("Failed to sync sleepblocker state: {}", err);
        }
    }
}

#[tauri::command]
pub fn enable(
    config_manager: State<ConfigManager>,
    sleepblocker: State<SleepBlockerState>,
) -> AnyResult<()> {
    config_manager.set_sleepblocker(true)?;

    let mut inner = sleepblocker
        .0
        .lock()
        .map_err(|e| MuseeksError::Config(format!("Sleepblocker lock poisoned: {}", e)))?;
    inner.enabled = true;
    inner.reconcile()?;

    info!("Sleepblocker enabled");
    Ok(())
}

#[tauri::command]
pub fn disable(
    config_manager: State<ConfigManager>,
    sleepblocker: State<SleepBlockerState>,
) -> AnyResult<()> {
    config_manager.set_sleepblocker(false)?;

    let mut inner = sleepblocker
        .0
        .lock()
        .map_err(|e| MuseeksError::Config(format!("Sleepblocker lock poisoned: {}", e)))?;
    inner.enabled = false;
    inner.reconcile()?;

    info!("Sleepblocker disabled");
    Ok(())
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::<R>::new("sleepblocker")
        .invoke_handler(tauri::generate_handler![enable, disable])
        .setup(|app_handle, _api| {
            let enabled = app_handle.state::<ConfigManager>().get()?.sleepblocker;
            let nosleep = match NoSleep::new() {
                Ok(instance) => Some(instance),
                Err(err) => {
                    warn!("Failed to initialize NoSleep: {}", err);
                    None
                }
            };

            app_handle.manage(SleepBlockerState(Mutex::new(SleepBlockerInner {
                nosleep,
                enabled,
                is_playing: false,
                active: false,
            })));

            Ok(())
        })
        .build()
}
