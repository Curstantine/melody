mod appearance;
mod debug;
mod extensions;
mod library;
mod playback;
mod sidebar;
mod updates;

pub use cadence_component::settings::tokens::*;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use iced::widget::{Widget, row, scrollable};
use iced::{Element, Length};

use cadence_component::styles;
use cadence_definitions::{RepeatMode, SortDirection, ViewMode};
use cadence_font::Font;
use cadence_theme::ThemeConfig;

use config::SettingsTab;
use model::SortField;
use plugin::{ExtensionConfigEntry, ExtensionSnapshot};

use crate::message::Message;

pub struct SettingsContext<'a> {
    pub theme_names: &'a [String],
    pub active_theme_name: &'a str,
    pub layout_names: &'a [String],
    pub active_layout_name: &'a str,
    pub custom_titlebar: bool,
    pub minimize_to_tray: bool,
    pub albums_view_mode: ViewMode,
    pub artists_view_mode: ViewMode,
    pub page_size: usize,
    pub album_tile_width: u32,
    pub artist_tile_width: u32,
    pub lyrics_font: Option<&'a str>,
    pub lyrics_font_size: u16,
    pub primary_font: Option<&'a str>,
    pub ui_font_size: u16,
    pub total_tracks: usize,
    pub total_albums: usize,
    pub total_artists: usize,
    pub db_size_bytes: u64,
    pub cache_file_count: usize,
    pub cache_size_bytes: u64,
    pub is_scanning: bool,

    pub extensions: &'a [ExtensionSnapshot],
    pub extensions_config: &'a BTreeMap<String, ExtensionConfigEntry>,

    pub gapless: bool,
    pub resampling: audio::ResamplingConfig,
    pub output_device: Option<&'a str>,
    pub available_output_devices: &'a [String],
    pub watch_library: bool,
    pub volume: f32,
    pub is_shuffle: bool,
    pub repeat_mode: RepeatMode,
}

/// Interactive sample state for the Debug settings page.
#[derive(Debug, Clone)]
pub struct DebugSampleState {
    pub toggler: bool,
    pub slider_val: f32,
    pub input_val: String,
    pub selected_option: String,
    pub active_chip: usize,
    pub view_mode: ViewMode,
    pub sort_field: SortField,
    pub sort_dir: SortDirection,
}

impl Default for DebugSampleState {
    fn default() -> Self {
        Self {
            toggler: true,
            slider_val: 0.65,
            input_val: String::new(),
            selected_option: "Option A".to_string(),
            active_chip: 0,
            view_mode: ViewMode::List,
            sort_field: SortField::Title,
            sort_dir: SortDirection::Ascending,
        }
    }
}

/// Self-contained state and view component for the Settings preferences screen.
pub struct SettingsView {
    pub active_tab: SettingsTab,
    pub available_fonts: Vec<String>,
    pub library_folders: Vec<String>,
    pub extension_action_status: HashMap<String, Result<String, String>>,
    pub extension_action_busy: HashSet<(String, String)>,
    pub extension_banner: Option<(bool, String)>,
    pub fonts_loaded: bool,
    pub update_status: updater::UpdateStatus,
    pub show_debug_subpage: bool,
    pub debug_state: DebugSampleState,
}

impl SettingsView {
    pub fn new(active_tab: SettingsTab, mut available_fonts: Vec<String>) -> Self {
        let fonts_loaded = !available_fonts.is_empty();
        if !available_fonts.iter().any(|f| f == "Default") {
            available_fonts.insert(0, "Default".to_string());
        }
        Self {
            active_tab,
            available_fonts,
            library_folders: Vec::new(),
            extension_action_status: HashMap::new(),
            extension_action_busy: HashSet::new(),
            extension_banner: None,
            fonts_loaded,
            update_status: updater::UpdateStatus::Idle,
            show_debug_subpage: false,
            debug_state: DebugSampleState::default(),
        }
    }

    pub fn set_available_fonts(&mut self, mut fonts: Vec<String>) {
        if !fonts.iter().any(|f| f == "Default") {
            fonts.insert(0, "Default".to_string());
        }
        self.available_fonts = fonts;
        self.fonts_loaded = true;
    }

    pub fn view<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        font: impl Into<Font>,
        ctx: SettingsContext<'a>,
    ) -> Element<'a, Message> {
        let font = font.into();
        let sidebar = self.view_sidebar(theme_cfg, font);

        let content = match self.active_tab {
            SettingsTab::Appearance if self.show_debug_subpage => self.view_debug(theme_cfg, font),
            SettingsTab::Appearance => self.view_appearance(theme_cfg, font, &ctx),
            SettingsTab::Playback => self.view_playback(theme_cfg, font, &ctx),
            SettingsTab::Library => self.view_library(theme_cfg, font, &ctx),
            SettingsTab::Extensions => self.view_extensions(theme_cfg, font, &ctx),
        };

        let main_panel = scrollable(content)
            .id(iced::widget::Id::new("settings_scroll"))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(styles::scrollable_style(theme_cfg));

        row![sidebar, main_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .boxed()
    }
}

fn format_file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadence_definitions::{RepeatMode, ViewMode};
    use cadence_theme::{DEFAULT_THEME_NAME, ThemeConfig};
    use plugin::{
        ExtensionManifest, ExtensionOrigin, ExtensionPermission, ExtensionStatus, SelectChoice,
        SettingKind, SettingOption, SettingValue,
    };

    fn sample_extension_snapshot() -> ExtensionSnapshot {
        let schema = vec![
            SettingOption {
                key: "enabled_extra".to_string(),
                label: "Submit Now Playing".to_string(),
                description: Some("Broadcast currently playing track".to_string()),
                kind: SettingKind::Toggle { default: true },
            },
            SettingOption {
                key: "endpoint".to_string(),
                label: "Endpoint URL".to_string(),
                description: None,
                kind: SettingKind::Text {
                    default: "https://example.org".to_string(),
                    placeholder: Some("https://...".to_string()),
                },
            },
            SettingOption {
                key: "threshold".to_string(),
                label: "Scrobble threshold".to_string(),
                description: None,
                kind: SettingKind::Number {
                    default: 50.0,
                    min: 25.0,
                    max: 100.0,
                    step: 1.0,
                    unit: Some("%".to_string()),
                },
            },
            SettingOption {
                key: "mode".to_string(),
                label: "Mode".to_string(),
                description: None,
                kind: SettingKind::Select {
                    default: "auto".to_string(),
                    options: vec![
                        SelectChoice {
                            value: "auto".to_string(),
                            label: "Auto".to_string(),
                        },
                        SelectChoice {
                            value: "manual".to_string(),
                            label: "Manual".to_string(),
                        },
                    ],
                },
            },
            SettingOption {
                key: "test".to_string(),
                label: "Connection".to_string(),
                description: None,
                kind: SettingKind::Action {
                    button_label: "Test connection".to_string(),
                },
            },
        ];

        ExtensionSnapshot {
            manifest: ExtensionManifest {
                id: "com.example.sample".to_string(),
                name: "Sample Extension".to_string(),
                version: "0.1.0".to_string(),
                description: "Sample extension with all controls".to_string(),
                authors: vec!["Melody".to_string()],
                repository: None,
                entry: "extension.wasm".to_string(),
                api_version: plugin::ABI_VERSION,
                permissions: vec![
                    ExtensionPermission::PlaybackEvents,
                    ExtensionPermission::Network,
                ],
                allowed_hosts: vec!["example.org".to_string()],
                allowed_ipc: Vec::new(),
                settings: schema.clone(),
            },
            origin: ExtensionOrigin::User,
            dir: PathBuf::from("/tmp/sample"),
            enabled: true,
            status: ExtensionStatus::Running,
            settings_schema: schema,
        }
    }

    #[test]
    fn test_settings_tab_variants_and_defaults() {
        let default_tab = SettingsTab::default();
        assert_eq!(default_tab, SettingsTab::Appearance);

        let tabs = [
            SettingsTab::Appearance,
            SettingsTab::Playback,
            SettingsTab::Library,
            SettingsTab::Extensions,
        ];
        assert_ne!(tabs[0], tabs[1]);
        assert_ne!(tabs[1], tabs[2]);
        assert_ne!(tabs[2], tabs[3]);
    }

    #[test]
    fn test_settings_views_render_without_panicking() {
        let theme_cfg = ThemeConfig::default();
        let folders = vec!["/music/ambient".to_string(), "/music/jazz".to_string()];
        let available_fonts = vec!["Default".to_string(), "Noto Sans CJK JP".to_string()];
        let sample_ext = sample_extension_snapshot();
        let extensions = vec![
            sample_ext.clone(),
            ExtensionSnapshot {
                manifest: ExtensionManifest {
                    id: "com.example.broken".to_string(),
                    name: "Broken Extension".to_string(),
                    version: "0.2.0".to_string(),
                    description: String::new(),
                    authors: Vec::new(),
                    repository: None,
                    entry: "extension.wasm".to_string(),
                    api_version: plugin::ABI_VERSION,
                    permissions: Vec::new(),
                    allowed_hosts: Vec::new(),
                    allowed_ipc: Vec::new(),
                    settings: Vec::new(),
                },
                origin: ExtensionOrigin::Bundled,
                dir: PathBuf::from("/tmp/broken"),
                enabled: true,
                status: ExtensionStatus::Error("Missing host permission".to_string()),
                settings_schema: Vec::new(),
            },
        ];
        let mut extensions_config = BTreeMap::new();
        extensions_config.insert(
            "com.example.sample".to_string(),
            ExtensionConfigEntry {
                enabled: true,
                settings: BTreeMap::from([("threshold".to_string(), SettingValue::Integer(60))]),
            },
        );

        let tabs = vec![
            (SettingsTab::Appearance, false),
            (SettingsTab::Appearance, true),
            (SettingsTab::Playback, false),
            (SettingsTab::Library, false),
            (SettingsTab::Extensions, false),
        ];

        for (tab, show_debug_subpage) in tabs {
            let mut settings_view = SettingsView::new(tab, available_fonts.clone());
            settings_view.library_folders = folders.clone();
            settings_view.show_debug_subpage = show_debug_subpage;
            settings_view.extension_banner = Some((true, "Installed Sample Extension".to_string()));
            settings_view.extension_action_status.insert(
                "com.example.sample".to_string(),
                Ok("Connected".to_string()),
            );

            let theme_names_vec = vec![DEFAULT_THEME_NAME.to_string(), "Nord".to_string()];
            let layout_names_vec = vec!["Default".to_string(), "Sidebar".to_string()];
            let ctx = SettingsContext {
                theme_names: &theme_names_vec,
                active_theme_name: DEFAULT_THEME_NAME,
                layout_names: &layout_names_vec,
                active_layout_name: "Default",
                custom_titlebar: false,
                minimize_to_tray: false,
                albums_view_mode: ViewMode::Tile,
                artists_view_mode: ViewMode::Tile,
                page_size: 50,
                album_tile_width: 170,
                artist_tile_width: 160,
                lyrics_font: Some("Noto Serif"),
                lyrics_font_size: 16,
                primary_font: Some("Noto Sans CJK JP"),
                ui_font_size: 12,
                total_tracks: 120,
                total_albums: 15,
                total_artists: 8,
                db_size_bytes: 2048576,
                cache_file_count: 42,
                cache_size_bytes: 524288,
                is_scanning: false,

                extensions: &extensions,
                extensions_config: &extensions_config,

                gapless: true,
                resampling: audio::ResamplingConfig::default(),
                output_device: None,
                available_output_devices: &[],
                watch_library: true,
                volume: 1.0,
                is_shuffle: false,
                repeat_mode: RepeatMode::Off,
            };

            let _element = settings_view.view(&theme_cfg, iced::Font::DEFAULT, ctx);
        }
    }

    #[test]
    fn test_settings_lazy_fonts() {
        let mut view = SettingsView::new(SettingsTab::Appearance, Vec::new());
        assert!(!view.fonts_loaded);
        assert_eq!(view.available_fonts, vec!["Default".to_string()]);

        view.set_available_fonts(vec!["Inter".to_string(), "Roboto".to_string()]);
        assert!(view.fonts_loaded);
        assert_eq!(
            view.available_fonts,
            vec![
                "Default".to_string(),
                "Inter".to_string(),
                "Roboto".to_string()
            ]
        );
    }

    #[test]
    fn test_playback_settings_with_custom_resampling() {
        let theme_cfg = ThemeConfig::default();
        let settings_view = SettingsView::new(SettingsTab::Playback, vec!["Default".to_string()]);
        let theme_names_vec = vec![DEFAULT_THEME_NAME.to_string()];
        let layout_names_vec = vec!["Default".to_string()];
        let extensions_config = BTreeMap::new();

        let custom_resampling = audio::ResamplingConfig {
            filter: audio::ResamplingFilter::BlackmanNuttall,
            quality: audio::ResamplingQuality::Ultra,
            linear_interp: false,
        };

        let ctx = SettingsContext {
            theme_names: &theme_names_vec,
            active_theme_name: DEFAULT_THEME_NAME,
            layout_names: &layout_names_vec,
            active_layout_name: "Default",
            custom_titlebar: false,
            minimize_to_tray: false,
            albums_view_mode: ViewMode::Tile,
            artists_view_mode: ViewMode::Tile,
            page_size: 50,
            album_tile_width: 170,
            artist_tile_width: 160,
            lyrics_font: None,
            lyrics_font_size: 15,
            primary_font: None,
            ui_font_size: 12,
            total_tracks: 10,
            total_albums: 2,
            total_artists: 1,
            db_size_bytes: 1024,
            cache_file_count: 0,
            cache_size_bytes: 0,
            is_scanning: false,
            extensions: &[],
            extensions_config: &extensions_config,
            gapless: true,
            resampling: custom_resampling,
            output_device: Some("Test DAC"),
            available_output_devices: &[],
            watch_library: false,
            volume: 1.0,
            is_shuffle: false,
            repeat_mode: RepeatMode::All,
        };

        let _element = settings_view.view(&theme_cfg, iced::Font::DEFAULT, ctx);
    }

    #[test]
    fn test_settings_sidebar_update_status_rendering() {
        let theme_cfg = ThemeConfig::default();
        let mut settings_view = SettingsView::new(SettingsTab::Appearance, Vec::new());

        let update_info = updater::UpdateInfo {
            version: "v9.9.9".to_string(),
            release_url: env!("CARGO_PKG_REPOSITORY").to_string(),
        };
        settings_view.update_status = updater::UpdateStatus::Available(update_info.clone());
        drop(settings_view.view_sidebar(&theme_cfg, iced::Font::DEFAULT));

        settings_view.update_status = updater::UpdateStatus::Downloading {
            info: update_info.clone(),
            percent: 45,
        };
        drop(settings_view.view_sidebar(&theme_cfg, iced::Font::DEFAULT));

        settings_view.update_status = updater::UpdateStatus::ReadyToRestart { info: update_info };
        drop(settings_view.view_sidebar(&theme_cfg, iced::Font::DEFAULT));

        settings_view.update_status = updater::UpdateStatus::Checking;
        drop(settings_view.view_sidebar(&theme_cfg, iced::Font::DEFAULT));

        settings_view.update_status = updater::UpdateStatus::UpToDate;
        drop(settings_view.view_sidebar(&theme_cfg, iced::Font::DEFAULT));

        settings_view.update_status = updater::UpdateStatus::Failed("Network error".to_string());
        drop(settings_view.view_sidebar(&theme_cfg, iced::Font::DEFAULT));
    }
}
