use iced::Element;

use cadence_theme::ThemeConfig;

use config::ViewTab;

use crate::app::App;
use crate::message::Message;

impl App {
    pub fn render_main_view<'a>(&'a self, theme_cfg: &'a ThemeConfig) -> Element<'a, Message> {
        let view_formats = &self.layout_manager.current_template.view_formats;
        let font = self.fonts.ui.font();
        match self.active_tab {
            ViewTab::Tracks => self.library.view(
                theme_cfg,
                font,
                self.current_track_id,
                self.is_playing,
                &view_formats.library,
            ),
            ViewTab::Albums => self.albums.view(theme_cfg, font, &view_formats.albums),
            ViewTab::Artists => self.artists.view(theme_cfg, font, &view_formats.artists),
            ViewTab::Playlists => self.playlists.view(
                theme_cfg,
                font,
                &self.queues,
                self.dragging_queue_track,
                self.dragging_detail,
                &view_formats.playlists,
                &view_formats.queue,
            ),
            ViewTab::Lyrics => {
                let next_track = self.get_next_track();

                self.now_playing.view(
                    theme_cfg,
                    &self.fonts,
                    self.current_track.as_ref(),
                    self.current_now_playing_cover
                        .as_ref()
                        .or(self.current_cover.as_ref()),
                    self.current_blurred_cover.as_ref(),
                    next_track,
                    self.repeat_mode,
                    self.is_shuffle,
                    self.position_ms,
                    self.current_tech_info.as_ref(),
                )
            }
            ViewTab::Settings => self.render_settings_view(theme_cfg),
        }
    }

    pub fn render_settings_view<'a>(&'a self, theme_cfg: &'a ThemeConfig) -> Element<'a, Message> {
        let cache_stats = self.cache_stats;
        let db_size_bytes = self.db_size_bytes;

        self.settings.view(
            theme_cfg,
            self.fonts.ui.font(),
            crate::views::settings::SettingsContext {
                theme_names: self.theme_manager.theme_names(),
                active_theme_name: &self.theme_manager.active_theme_name,
                layout_names: self.layout_manager.layout_names(),
                active_layout_name: &self.layout_manager.active_layout_name,
                custom_titlebar: self.custom_titlebar,
                minimize_to_tray: self.minimize_to_tray,
                albums_view_mode: self.albums.view_mode,
                artists_view_mode: self.artists.view_mode,
                page_size: self.library.page_size,
                album_tile_width: self.albums.tile_width,
                artist_tile_width: self.artists.tile_width,
                lyrics_font: self.fonts.lyrics.family.as_deref(),
                lyrics_font_size: self.fonts.lyrics.size,
                primary_font: self.fonts.ui.family.as_deref(),
                ui_font_size: self.fonts.ui.size,
                total_tracks: self.library_counts.tracks,
                total_albums: self.library_counts.albums,
                total_artists: self.library_counts.artists,
                db_size_bytes,
                cache_file_count: cache_stats.file_count,
                cache_size_bytes: cache_stats.total_bytes,
                is_scanning: self.is_scanning,

                extensions: &self.extensions_snapshots,
                extensions_config: &self.extensions_config,
                gapless: self.gapless,
                resampling: self.resampling_config.clone(),
                output_device: self.output_device.as_deref(),
                available_output_devices: &self.available_output_devices,
                watch_library: self.watch_library,
                volume: self.volume,
                is_shuffle: self.is_shuffle,
                repeat_mode: self.repeat_mode,
            },
        )
    }
}
