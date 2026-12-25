use std::{fs, path::Path};

use serde::{Deserialize, Serialize};
use tracing::{error, info};

use cadence_definitions::{RepeatMode, SortDirection, ViewMode};

use model::{AlbumSortField, ArtistSortField, PlaylistSortField};

use crate::navigation::{RightDrawerMode, SettingsTab, ViewTab};

pub const WINDOW_MIN_WIDTH: f32 = 800.0;
pub const WINDOW_MIN_HEIGHT: f32 = 520.0;

const fn default_volume() -> f32 {
    1.0
}

const fn default_width() -> f32 {
    WINDOW_MIN_WIDTH
}

const fn default_height() -> f32 {
    WINDOW_MIN_HEIGHT
}

const fn default_true() -> bool {
    true
}

/// Persistent runtime state of the application and player.
///
/// Unlike [`crate::config::AppConfig`], which holds user preferences and system settings,
/// [`AppState`] tracks transient session state such as active view tabs, volume, shuffle/repeat
/// flags, and catalog sort and view modes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppState {
    #[serde(default)]
    pub active_tab: ViewTab,
    #[serde(default)]
    pub settings_tab: SettingsTab,

    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub is_shuffle: bool,
    #[serde(default)]
    pub repeat_mode: RepeatMode,

    #[serde(default)]
    pub albums_view_mode: ViewMode,
    #[serde(default)]
    pub artists_view_mode: ViewMode,
    #[serde(default)]
    pub playlists_view_mode: ViewMode,
    #[serde(default)]
    pub album_sort_field: AlbumSortField,
    #[serde(default)]
    pub album_sort_dir: SortDirection,
    #[serde(default)]
    pub artist_sort_field: ArtistSortField,
    #[serde(default)]
    pub artist_sort_dir: SortDirection,
    #[serde(default)]
    pub playlist_sort_field: PlaylistSortField,
    #[serde(default)]
    pub playlist_sort_dir: SortDirection,

    #[serde(default = "default_width")]
    pub window_width: f32,
    #[serde(default = "default_height")]
    pub window_height: f32,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playing_seq: Option<usize>,

    #[serde(default = "default_true")]
    pub show_library_sidebar: bool,
    #[serde(default)]
    pub right_drawer: RightDrawerMode,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            active_tab: ViewTab::Tracks,
            settings_tab: SettingsTab::Appearance,
            volume: default_volume(),
            is_shuffle: false,
            repeat_mode: RepeatMode::Off,
            albums_view_mode: ViewMode::Tile,
            artists_view_mode: ViewMode::Tile,
            playlists_view_mode: ViewMode::List,
            album_sort_field: AlbumSortField::Title,
            album_sort_dir: SortDirection::Ascending,
            artist_sort_field: ArtistSortField::Artist,
            artist_sort_dir: SortDirection::Ascending,
            playlist_sort_field: PlaylistSortField::Name,
            playlist_sort_dir: SortDirection::Ascending,
            window_width: default_width(),
            window_height: default_height(),
            queue_id: None,
            playing_seq: None,
            show_library_sidebar: true,
            right_drawer: RightDrawerMode::Lyrics,
        }
    }
}

impl AppState {
    pub fn load() -> Self {
        Self::load_from_path(path::state_file())
    }

    pub(crate) fn load_from_path(path: &Path) -> Self {
        if !path.exists() {
            info!("No state file found at {:?}, using default state", path);
            return Self::default();
        }

        match fs::read_to_string(path) {
            Ok(content) => match toml::from_str::<Self>(&content) {
                Ok(state) => {
                    info!("Successfully loaded state from {:?}", path);
                    state
                }
                Err(err) => {
                    error!(
                        "Failed to parse state file {:?}: {}. Falling back to defaults",
                        path, err
                    );
                    Self::default()
                }
            },
            Err(err) => {
                error!(
                    "Failed to read state file {:?}: {}. Falling back to defaults",
                    path, err
                );
                Self::default()
            }
        }
    }

    pub fn save_to_path(&self, path: &Path) {
        match toml::to_string_pretty(self) {
            Ok(content) => {
                if let Err(err) = path::atomic_write(path, &content) {
                    error!("Failed to write state to {:?}: {}", path, err);
                } else {
                    info!("Saved state to {:?}", path);
                }
            }
            Err(err) => {
                error!("Failed to serialize state to TOML: {}", err);
            }
        }
    }
}
