use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use cadence_path::{AppIdentity, AppPaths};

pub use cadence_path::{
    atomic_write, elapsed_since_app_start, init_app_start_time, open_directory,
    reveal_in_file_manager,
};

const APP_ID: &str = "melody";

struct MelodyPaths {
    base: AppPaths,
    database_file: PathBuf,
    thumbnail_cache_dir: PathBuf,
    user_themes_dir: PathBuf,
    user_layouts_dir: PathBuf,
    user_extensions_dir: PathBuf,
    playlists_dir: PathBuf,
}

impl MelodyPaths {
    fn initialize() -> Self {
        let identity = AppIdentity::new("moe", "curstantine", APP_ID);
        let base = AppPaths::new(&identity);

        let database_file = base.data_dir.join("library.db");
        let thumbnail_cache_dir = base.ensure_subdir(&base.cache_dir, "thumbnails");
        let user_themes_dir = base.ensure_subdir(&base.config_dir, "themes");
        let user_layouts_dir = base.ensure_subdir(&base.config_dir, "layouts");
        let user_extensions_dir = base.ensure_subdir(&base.data_dir, "extensions");
        let playlists_dir = base.ensure_subdir(&base.data_dir, "playlists");

        Self {
            base,
            database_file,
            thumbnail_cache_dir,
            user_themes_dir,
            user_layouts_dir,
            user_extensions_dir,
            playlists_dir,
        }
    }
}

static MELODY_PATHS: OnceLock<MelodyPaths> = OnceLock::new();

fn melody_paths() -> &'static MelodyPaths {
    MELODY_PATHS.get_or_init(MelodyPaths::initialize)
}

/// Application name identifier used for storage directories and platform registration.
/// In debug mode (`cfg(debug_assertions)`), uses `"melody.debug"` to keep dev sessions
/// isolated from the production library, config, and state.
pub fn app_name() -> &'static str {
    &melody_paths().base.app_name
}

/// Path to the main application configuration file (`config.toml`).
pub fn config_file() -> &'static Path {
    &melody_paths().base.config_file
}

/// Directory containing user configuration (`config.toml`, `themes/`, `layouts/`).
pub fn config_dir() -> &'static Path {
    &melody_paths().base.config_dir
}

/// Path to the application runtime state file (`state.toml`).
pub fn state_file() -> &'static Path {
    &melody_paths().base.state_file
}

/// Path to the SQLite / libSQL library database file (`library.db`).
pub fn database_file() -> &'static Path {
    &melody_paths().database_file
}

/// Directory where cached album artwork thumbnails are stored.
pub fn thumbnail_cache_dir() -> &'static Path {
    &melody_paths().thumbnail_cache_dir
}

/// User directory where custom runtime TOML themes are placed.
pub fn user_themes_dir() -> &'static Path {
    &melody_paths().user_themes_dir
}

/// User directory where custom runtime KDL layouts are placed.
pub fn user_layouts_dir() -> &'static Path {
    &melody_paths().user_layouts_dir
}

/// User directory where runtime WebAssembly extensions are installed.
pub fn user_extensions_dir() -> &'static Path {
    &melody_paths().user_extensions_dir
}

/// Directory where Melody-managed `.m3u8` playlist files are stored.
pub fn playlists_dir() -> &'static Path {
    &melody_paths().playlists_dir
}

/// Returns the bundled themes directory if found.
pub fn bundled_themes_dir() -> Option<PathBuf> {
    cadence_path::bundled_resource_dir(APP_ID, "themes")
}

/// Returns the bundled layouts directory if found.
pub fn bundled_layouts_dir() -> Option<PathBuf> {
    cadence_path::bundled_resource_dir(APP_ID, "layouts")
}

/// Returns the bundled extensions directory if found.
pub fn bundled_extensions_dir() -> Option<PathBuf> {
    cadence_path::bundled_resource_dir(APP_ID, "extensions")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_name_and_debug_isolation() {
        if cfg!(debug_assertions) {
            assert_eq!(app_name(), "melody.debug");
        } else {
            assert_eq!(app_name(), "melody");
        }

        let path_str = config_file().to_string_lossy();
        assert!(
            path_str.contains(app_name()),
            "config file {path_str} should contain {}",
            app_name()
        );
    }

    #[test]
    fn test_bundled_paths_discovery() {
        assert!(bundled_themes_dir().is_some());
        assert!(bundled_layouts_dir().is_some());
        assert!(bundled_extensions_dir().is_some());
    }
}
