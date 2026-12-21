use iced::widget::{Space, Widget, row};
use iced::{Alignment, Element};

use cadence_component::{StatusBar as CadenceStatusBar, activity_indicator, icons, text};
use cadence_font::Font;
use cadence_theme::ThemeConfig;

use config::ViewTab;

use crate::message::Message;

#[derive(Debug, Clone, Copy)]
pub struct StatusBarContext<'a> {
    pub active_tab: ViewTab,
    // Tracks (Music) context
    pub tracks_count_label: &'a str,
    pub filter_indicator_label: &'a str,
    // Albums context
    pub album_count_label: &'a str,
    pub album_tracks_label: &'a str,
    pub album_duration_label: &'a str,
    pub album_filter_label: &'a str,
    /// Artists context
    pub artist_count_label: &'a str,
    pub artist_albums_label: &'a str,
    pub artist_tracks_label: &'a str,
    pub artist_filter_label: &'a str,
    // Now Playing context
    pub now_playing_label: Option<&'a str>,
    pub now_playing_album: Option<&'a str>,
    pub now_playing_duration: Option<&'a str>,
    pub is_playing: bool,
    // Playlists / Queues context
    pub queue_name_label: Option<&'a str>,
    pub queue_tracks_label: Option<&'a str>,
    pub playlist_count_label: &'a str,
    pub queue_count_label: &'a str,
    // Settings context
    pub settings_indexed_label: &'a str,
    // Global telemetry
    pub is_scanning: bool,
    pub scan_progress: Option<(usize, usize)>,
    pub is_generating_thumbnails: bool,
}

/// Persistent bottom status bar component.
pub struct StatusBar;

impl StatusBar {
    pub fn view<'a>(
        theme_cfg: &'a ThemeConfig,
        font: impl Into<Font>,
        ctx: StatusBarContext<'a>,
    ) -> Element<'a, Message> {
        let font = font.into();
        let sz = font.px(11.0);
        let muted = theme_cfg.text_muted;

        let left_items: Element<'a, Message> = match ctx.active_tab {
            ViewTab::Tracks => {
                let filter_indicator: Element<'a, Message> =
                    if !ctx.filter_indicator_label.is_empty() {
                        text(font, ctx.filter_indicator_label)
                            .size(sz)
                            .color(muted)
                            .boxed()
                    } else {
                        Space::new().width(0).boxed()
                    };

                row![
                    icons::icon(icons::MUSIC_NOTE_SVG, 11.0, muted),
                    text(font, ctx.tracks_count_label).size(sz).color(muted),
                    filter_indicator,
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .boxed()
            }

            ViewTab::Albums => {
                let filter_indicator: Element<'a, Message> = if !ctx.album_filter_label.is_empty() {
                    text(font, ctx.album_filter_label)
                        .size(sz)
                        .color(muted)
                        .boxed()
                } else {
                    Space::new().width(0).boxed()
                };

                row![
                    icons::icon(icons::ALBUM_SVG, 11.0, muted),
                    text(font, ctx.album_count_label).size(sz).color(muted),
                    text(font, "·").size(sz).color(muted),
                    text(font, ctx.album_tracks_label).size(sz).color(muted),
                    text(font, "·").size(sz).color(muted),
                    text(font, ctx.album_duration_label).size(sz).color(muted),
                    filter_indicator,
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .boxed()
            }

            ViewTab::Artists => {
                let filter_indicator: Element<'a, Message> = if !ctx.artist_filter_label.is_empty()
                {
                    text(font, ctx.artist_filter_label)
                        .size(sz)
                        .color(muted)
                        .boxed()
                } else {
                    Space::new().width(0).boxed()
                };

                row![
                    icons::icon(icons::USER_AVATAR_SVG, 11.0, muted),
                    text(font, ctx.artist_count_label).size(sz).color(muted),
                    text(font, "·").size(sz).color(muted),
                    text(font, ctx.artist_albums_label).size(sz).color(muted),
                    text(font, "·").size(sz).color(muted),
                    text(font, ctx.artist_tracks_label).size(sz).color(muted),
                    filter_indicator,
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .boxed()
            }

            ViewTab::Lyrics => {
                if let Some(now_playing) = ctx.now_playing_label {
                    row![
                        icons::icon(
                            if ctx.is_playing {
                                icons::SPEAKER_PLAYING_SVG
                            } else {
                                icons::DISC_SVG
                            },
                            11.0,
                            muted,
                        ),
                        text(font, now_playing).size(sz).color(muted),
                        text(font, "·").size(sz).color(muted),
                        text(font, ctx.now_playing_album.unwrap_or(""))
                            .size(sz)
                            .color(muted),
                        text(font, "·").size(sz).color(muted),
                        text(font, ctx.now_playing_duration.unwrap_or(""))
                            .size(sz)
                            .color(muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .boxed()
                } else {
                    row![
                        icons::icon(icons::DISC_SVG, 11.0, muted),
                        text(font, "Playback idle").size(sz).color(muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .boxed()
                }
            }

            ViewTab::Playlists => {
                if let (Some(queue_name), Some(queue_len)) =
                    (ctx.queue_name_label, ctx.queue_tracks_label)
                {
                    row![
                        icons::icon(icons::QUEUE_SVG, 11.0, muted),
                        text(font, queue_name).size(sz).color(muted),
                        text(font, "·").size(sz).color(muted),
                        text(font, queue_len).size(sz).color(muted),
                        text(font, "·").size(sz).color(muted),
                        text(font, ctx.playlist_count_label).size(sz).color(muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .boxed()
                } else {
                    row![
                        icons::icon(icons::PLAYLIST_SVG, 11.0, muted),
                        text(font, ctx.playlist_count_label).size(sz).color(muted),
                        text(font, "·").size(sz).color(muted),
                        text(font, ctx.queue_count_label).size(sz).color(muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .boxed()
                }
            }

            ViewTab::Settings => row![
                icons::icon(icons::SETTINGS_SVG, 11.0, muted),
                text(font, "Preferences").size(sz).color(muted),
                text(font, "·").size(sz).color(muted),
                text(font, ctx.settings_indexed_label).size(sz).color(muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .boxed(),
        };

        // 2. Global Right Section
        let right_indicator = if ctx.is_scanning {
            let label = match ctx.scan_progress {
                Some((cur, tot)) if tot > 0 => format!("Scanning library... ({cur}/{tot})"),
                _ => "Scanning library...".to_string(),
            };
            Some(activity_indicator(theme_cfg, font, label))
        } else if ctx.is_generating_thumbnails {
            Some(activity_indicator(
                theme_cfg,
                font,
                "Caching album artwork...",
            ))
        } else {
            None
        };

        CadenceStatusBar::view(theme_cfg, left_items, right_indicator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadence_theme::ThemeConfig;

    #[test]
    fn test_status_bar_indicators_render() {
        let theme_cfg = ThemeConfig::default();
        let ctx = StatusBarContext {
            active_tab: ViewTab::Tracks,
            tracks_count_label: "100 tracks in library",
            filter_indicator_label: "",
            album_count_label: "10 albums",
            album_tracks_label: "100 tracks",
            album_duration_label: "45:00",
            album_filter_label: "",
            artist_count_label: "5 artists",
            artist_albums_label: "10 albums",
            artist_tracks_label: "100 tracks",
            artist_filter_label: "",
            now_playing_label: None,
            now_playing_album: None,
            now_playing_duration: None,
            is_playing: false,
            queue_name_label: None,
            queue_tracks_label: None,
            playlist_count_label: "2 playlists",
            queue_count_label: "1 queues open",
            settings_indexed_label: "100 tracks indexed",
            is_scanning: true,
            scan_progress: Some((45, 120)),
            is_generating_thumbnails: false,
        };
        let _el = StatusBar::view(&theme_cfg, iced::Font::DEFAULT, ctx);

        let ctx_thumbs = StatusBarContext {
            is_scanning: false,
            scan_progress: None,
            is_generating_thumbnails: true,
            ..ctx
        };
        let _el2 = StatusBar::view(&theme_cfg, iced::Font::DEFAULT, ctx_thumbs);
    }
}
