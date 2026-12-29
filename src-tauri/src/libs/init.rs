use std::path::PathBuf;
use std::{env, fs};

use home_config::HomeConfig;

use crate::plugins::config::Config;
use crate::{
    libs::error::{AnyResult, MuseeksError},
    plugins::config::{ConfigManager, get_storage_dir},
};

pub fn load_or_init_config(config_path: PathBuf) -> AnyResult<ConfigManager> {
    let manager = HomeConfig::with_file(config_path);
    let existing_config = manager.toml::<Config>();

    let config = match existing_config {
        Ok(config) => {
            manager
                .save_toml(&config)
                .map_err(|err| MuseeksError::Config(format!("{err:?}")))?;

            ConfigManager::new(manager, config)
        }
        Err(_) => {
            let default_config = Config::default();
            manager
                .save_toml(&default_config)
                .map_err(|err| MuseeksError::Config(format!("{err:?}")))?;

            ConfigManager::new(manager, default_config)
        }
    };

    Ok(config)
}

pub fn init() -> AnyResult<ConfigManager> {
    let config_dir = dirs::config_dir().expect("Could not find config directory");

    let old_path = config_dir.join("./Museeks");
    let new_path = config_dir.join("./museeks");

    if old_path.exists() && !new_path.exists() {
        fs::rename(&old_path, &new_path)?;
        println!("Renamed config folder from Museeks to museeks");
    }

    let conf_path = get_storage_dir();
    let config = load_or_init_config(conf_path.join("config.toml"))?;

    if config.get()?.wayland_compat {
        unsafe {
            env::set_var("GDK_BACKEND", "x11");
            env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        }
    }

    Ok(config)
}
