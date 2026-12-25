use iced::widget::{Space, Widget, column, container, image, responsive, row, scrollable, stack};
use iced::{Alignment, ContentFit, Element, Length};

use cadence_component::{self as component, button, icons, styles, text};
use cadence_definitions::RepeatMode;
use cadence_theme::ThemeConfig;

use config::FontConfig;
use metadata::AudioTechnicalInfo;
use model::{ParsedLyrics, Track, TrackRow};

use crate::message::Message;

use super::{ScrollOffset, collapsible_size};

pub const INFO_PANEL_WIDTH: f32 = 340.0;
const COVER_ART_GAP: f32 = 16.0;
const INFO_BOX_RESERVED_HEIGHT: f32 = 360.0;
const MIN_COVER_SIZE: f32 = 120.0;
const INFO_BOX_SCROLL_THRESHOLD: f32 = 420.0;
const LIGHT_BACKDROP_THRESHOLD: f32 = 0.42;

/// Blurred album cover handle paired with its pre-analyzed luminance summary.
#[derive(Clone)]
pub struct BlurredBackdrop {
    pub handle: image::Handle,
    pub tone: Option<thumbnail::BackdropTone>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LyricsPalette {
    active: iced::Color,
    text: iced::Color,
    muted: iced::Color,
    hover_bg: Option<iced::Color>,
    scrim: iced::Color,
}

fn resolve_lyrics_palette(
    theme_cfg: &ThemeConfig,
    backdrop: Option<&BlurredBackdrop>,
) -> LyricsPalette {
    let Some(backdrop) = backdrop else {
        return LyricsPalette {
            active: theme_cfg.primary,
            text: theme_cfg.text,
            muted: theme_cfg.text_muted,
            hover_bg: None,
            scrim: iced::Color::TRANSPARENT,
        };
    };

    let tone = backdrop.tone.unwrap_or(thumbnail::BackdropTone {
        mean_rgb: [0.15; 3],
        mean_luminance: 0.02,
        dark_luminance: 0.01,
        bright_luminance: 0.05,
    });

    if tone.mean_luminance >= LIGHT_BACKDROP_THRESHOLD {
        let scrim_alpha = if tone.dark_luminance < 0.55 {
            (0.55 - tone.dark_luminance) / (1.0 - tone.dark_luminance).max(0.001)
        } else {
            0.0
        }
        .clamp(0.42, 0.72);
        let scrim = iced::Color::from_rgba(1.0, 1.0, 1.0, scrim_alpha);
        let eff_mean = scrim_alpha + (1.0 - scrim_alpha) * tone.mean_luminance;
        let eff_worst = scrim_alpha + (1.0 - scrim_alpha) * tone.dark_luminance;

        let passes = |c: iced::Color, min_mean: f32, min_worst: f32| {
            cadence_color::effective_fg_luminance(c, eff_worst) < eff_worst
                && cadence_color::effective_contrast(c, eff_mean) >= min_mean
                && cadence_color::effective_contrast(c, eff_worst) >= min_worst
        };

        LyricsPalette {
            active: if passes(theme_cfg.primary, 5.0, 4.5) {
                theme_cfg.primary
            } else {
                iced::Color::from_rgb(0.07, 0.07, 0.07)
            },
            text: if passes(theme_cfg.text, 7.0, 4.5) {
                theme_cfg.text
            } else {
                iced::Color::from_rgb(0.10, 0.10, 0.10)
            },
            muted: if passes(theme_cfg.text_muted, 4.5, 4.0) {
                theme_cfg.text_muted
            } else {
                iced::Color::from_rgba(0.0, 0.0, 0.0, 0.84)
            },
            hover_bg: Some(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.08)),
            scrim,
        }
    } else {
        let scrim_alpha = if tone.bright_luminance > 0.12 {
            1.0 - (0.12 / tone.bright_luminance)
        } else {
            0.0
        }
        .clamp(0.55, 0.84);
        let scrim = iced::Color::from_rgba(0.0, 0.0, 0.0, scrim_alpha);
        let eff_mean = (1.0 - scrim_alpha) * tone.mean_luminance;
        let eff_worst = (1.0 - scrim_alpha) * tone.bright_luminance;

        let passes = |c: iced::Color, min_mean: f32, min_worst: f32| {
            cadence_color::effective_fg_luminance(c, eff_worst) > eff_worst
                && cadence_color::effective_contrast(c, eff_mean) >= min_mean
                && cadence_color::effective_contrast(c, eff_worst) >= min_worst
        };

        LyricsPalette {
            active: if passes(theme_cfg.primary, 5.0, 4.5) {
                theme_cfg.primary
            } else {
                iced::Color::WHITE
            },
            text: if passes(theme_cfg.text, 7.0, 4.5) {
                theme_cfg.text
            } else {
                iced::Color::from_rgb(0.95, 0.95, 0.95)
            },
            muted: if passes(theme_cfg.text_muted, 4.5, 4.0) {
                theme_cfg.text_muted
            } else {
                iced::Color::from_rgba(1.0, 1.0, 1.0, 0.72)
            },
            hover_bg: Some(iced::Color::from_rgba(1.0, 1.0, 1.0, 0.10)),
            scrim,
        }
    }
}

/// Pre-rendered display strings so Now Playing rendering performs no string allocations per frame.
#[derive(Debug, Default, Clone)]
pub struct CachedNowPlaying {
    pub track_id: Option<i64>,
    pub artist_album: String,
    pub details_row: String,
    pub album_artist_tag: Option<String>,
    pub composer_tag: Option<String>,
    pub next_track_id: Option<i64>,
    pub next_subtitle: String,
    pub tech_properties: Vec<(&'static str, String)>,
}

/// Self-contained state and view component for the Now Playing / Lyrics screen.
#[derive(Debug, Clone, Default)]
pub struct NowPlayingView {
    pub current_lyrics: Option<String>,
    pub parsed_lyrics: Option<ParsedLyrics>,
    pub last_active_line: Option<usize>,
    pub cached: CachedNowPlaying,
    pub scroll_offset: ScrollOffset,
}

impl NowPlayingView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Estimated vertical stride (in logical pixels) per synced lyric line for auto-scrolling.
    pub fn line_stride(lyrics_size: u16) -> f32 {
        (lyrics_size as f32 * 2.0).max(24.0)
    }

    pub fn set_lyrics(&mut self, lyrics: Option<String>) {
        self.parsed_lyrics = lyrics.as_deref().map(ParsedLyrics::parse);
        self.current_lyrics = lyrics;
        self.last_active_line = None;
        self.scroll_offset.set(0.0);
    }

    /// Updates the active synced lyric line for `position_ms` and returns `Some(idx)`
    /// only when the active line changed.
    pub fn update_active_lyric_line(&mut self, position_ms: u64) -> Option<usize> {
        let active = self
            .parsed_lyrics
            .as_ref()
            .and_then(|p| p.active_line_index(position_ms));
        if active != self.last_active_line {
            self.last_active_line = active;
            active
        } else {
            None
        }
    }

    pub fn update_track(&mut self, track: Option<&Track>) {
        if let Some(track) = track {
            if self.cached.track_id == Some(track.id) {
                return;
            }
            self.scroll_offset.set(0.0);
            self.cached.track_id = Some(track.id);
            self.cached.artist_album = format!("{} • {}", track.artist, track.album);

            let mut details_items = Vec::new();
            if let Some(yr) = track.year {
                details_items.push(format!("{}", yr));
            }
            if let Some(ref g) = track.genre {
                let formatted = model::model::format_multi_value(g);
                if !formatted.trim().is_empty() {
                    details_items.push(formatted.into_owned());
                }
            }
            if let Some(t_num) = track.track_num {
                if let Some(d_num) = track.disc_num {
                    details_items.push(format!("Disc {} · Track {}", d_num, t_num));
                } else {
                    details_items.push(format!("Track {}", t_num));
                }
            }
            details_items.push(track.formatted_duration());
            self.cached.details_row = details_items.join("  ·  ");

            self.cached.album_artist_tag = track.album_artist.as_ref().and_then(|alb_artist| {
                if !alb_artist.trim().is_empty() && alb_artist != &track.artist {
                    Some(format!("Album artist: {}", alb_artist))
                } else {
                    None
                }
            });

            self.cached.composer_tag = track.composer.as_ref().and_then(|comp| {
                if !comp.trim().is_empty() {
                    Some(format!("Composer: {}", comp))
                } else {
                    None
                }
            });
        } else {
            self.cached.track_id = None;
            self.cached.artist_album.clear();
            self.cached.details_row.clear();
            self.cached.album_artist_tag = None;
            self.cached.composer_tag = None;
            self.cached.tech_properties.clear();
        }
    }

    pub fn update_next_track(&mut self, next: Option<&TrackRow>) {
        if let Some(next) = next {
            if self.cached.next_track_id == Some(next.id) {
                return;
            }
            self.cached.next_track_id = Some(next.id);
            self.cached.next_subtitle = format!("{} • {}", next.artist, next.album);
        } else {
            self.cached.next_track_id = None;
            self.cached.next_subtitle.clear();
        }
    }

    pub fn update_tech_info(&mut self, tech: Option<&AudioTechnicalInfo>) {
        if let Some(tech) = tech {
            let mut props = Vec::with_capacity(6);
            props.push(("Format", tech.format_name.clone()));
            props.push(("Codec", tech.codec_name.clone()));
            props.push(("Quality", tech.formatted_quality()));
            props.push((
                "Channels",
                format!("{} ({})", tech.channel_layout, tech.channels),
            ));
            if let Some(kbps) = tech.bitrate_kbps {
                props.push(("Bitrate", format!("{} kbps", kbps)));
            }
            if tech.file_size_bytes > 0 {
                props.push(("File size", tech.formatted_file_size()));
            }
            self.cached.tech_properties = props;
        } else {
            self.cached.tech_properties.clear();
        }
    }

    pub fn clear(&mut self) {
        self.current_lyrics = None;
        self.parsed_lyrics = None;
        self.last_active_line = None;
        self.scroll_offset.set(0.0);
        self.update_track(None);
        self.update_next_track(None);
        self.update_tech_info(None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn view<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        fonts: &'a FontConfig,
        current_track: Option<&'a Track>,
        current_cover: Option<&'a image::Handle>,
        blurred_cover: Option<&'a BlurredBackdrop>,
        next_track: Option<&'a TrackRow>,
        repeat_mode: RepeatMode,
        is_shuffle: bool,
        position_ms: u64,
        _tech_info: Option<&'a AudioTechnicalInfo>,
    ) -> Element<'a, Message> {
        let palette = resolve_lyrics_palette(theme_cfg, blurred_cover);

        let content: Element<'a, Message> = match current_track {
            Some(track) => {
                let ui_font = fonts.ui.font();
                let lyrics_font = fonts.lyrics.iced_font_or(ui_font.family);
                let base_size = u32::from(fonts.lyrics.size);
                let inactive_size = base_size.saturating_sub(1).max(10);
                let active_size = base_size.saturating_add(1);

                let lyrics_body: Element<'a, Message> = match &self.parsed_lyrics {
                    Some(ParsedLyrics::Synced(lines)) => {
                        let active_idx = self
                            .parsed_lyrics
                            .as_ref()
                            .and_then(|p| p.active_line_index(position_ms));

                        let mut col = column![].spacing(6).width(Length::Fill);
                        for (idx, line) in lines.iter().enumerate() {
                            let is_active = active_idx == Some(idx);
                            let display_text = if line.text.is_empty() {
                                "•••"
                            } else {
                                line.text.as_str()
                            };
                            let line_color = if is_active {
                                palette.active
                            } else {
                                palette.muted
                            };
                            let line_size = if is_active {
                                active_size
                            } else {
                                inactive_size
                            };
                            let btn = button(
                                text(fonts.ui.font().family, display_text)
                                    .size(line_size)
                                    .color(line_color)
                                    .font(lyrics_font),
                            )
                            .on_press(Message::SeekToMs(line.time_ms))
                            .padding([2, 4])
                            .width(Length::Fill);

                            let lyric_btn = if let Some(hover_bg) = palette.hover_bg {
                                btn.style(move |_, status| {
                                    let background = match status {
                                        iced::widget::button::Status::Hovered => {
                                            Some(iced::Background::Color(hover_bg))
                                        }
                                        iced::widget::button::Status::Pressed => {
                                            Some(iced::Background::Color(iced::Color {
                                                a: (hover_bg.a * 1.5).clamp(0.0, 1.0),
                                                ..hover_bg
                                            }))
                                        }
                                        iced::widget::button::Status::Active
                                        | iced::widget::button::Status::Disabled => None,
                                    };
                                    iced::widget::button::Style {
                                        background,
                                        ..Default::default()
                                    }
                                })
                            } else {
                                let ghost = styles::ghost_button(theme_cfg, false);
                                btn.style(move |theme, status| {
                                    let mut style = ghost(theme, status);
                                    style.border.radius = 0.0.into();
                                    style
                                })
                            };
                            col = col.push(lyric_btn);
                        }
                        col.boxed()
                    }
                    Some(ParsedLyrics::Plain(lyr)) => text(fonts.ui.font().family, lyr)
                        .size(base_size)
                        .color(palette.text)
                        .font(lyrics_font)
                        .selectable(true)
                        .boxed(),
                    None => {
                        if let Some(ref lyr) = self.current_lyrics {
                            text(fonts.ui.font().family, lyr)
                                .size(base_size)
                                .color(palette.text)
                                .font(lyrics_font)
                                .selectable(true)
                                .boxed()
                        } else {
                            column![
                                text(ui_font, "No lyrics found for this track.")
                                    .size(ui_font.px(14.0))
                                    .color(palette.text),
                                Space::new().height(4),
                                text(
                                    ui_font,
                                    "Place a .lrc file in the same directory or embed lyrics in the audio file."
                                )
                                .size(ui_font.px(12.0))
                                .color(palette.muted),
                            ]
                            .boxed()
                        }
                    }
                };

                let padded_lyrics =
                    container(lyrics_body)
                        .width(Length::Fill)
                        .padding(iced::Padding {
                            top: 24.0,
                            right: INFO_PANEL_WIDTH + 44.0,
                            bottom: 24.0,
                            left: 24.0,
                        });

                let scroll_offset = &self.scroll_offset;
                let lyrics_panel = scrollable(padded_lyrics)
                    .id(iced::widget::Id::new("lyrics_scroll"))
                    .on_scroll(move |scroll| {
                        scroll_offset.set(scroll.viewport.absolute_offset().y);
                        None::<Message>
                    })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(styles::scrollable_style(theme_cfg));

                let right_overlay = container(responsive(move |size| {
                    let cover_size = collapsible_size(
                        size.height,
                        INFO_BOX_RESERVED_HEIGHT + COVER_ART_GAP,
                        MIN_COVER_SIZE,
                        INFO_PANEL_WIDTH,
                    );
                    let available_for_card = match cover_size {
                        Some(c) => size.height - c - COVER_ART_GAP,
                        None => size.height,
                    };
                    let needs_scroll = available_for_card < INFO_BOX_SCROLL_THRESHOLD;

                    let title = text(ui_font, &track.title)
                        .size(ui_font.px(17.0))
                        .color(theme_cfg.text)
                        .align_y(Alignment::Center)
                        .selectable(true);

                    let artist_album_str = if !self.cached.artist_album.is_empty() {
                        self.cached.artist_album.as_str()
                    } else {
                        track.album.as_str()
                    };
                    let artist_album_text = text(ui_font, artist_album_str)
                        .size(ui_font.px(13.0))
                        .color(theme_cfg.text_muted)
                        .selectable(true);

                    let details_row = text(ui_font, self.cached.details_row.as_str())
                        .size(ui_font.px(11.0))
                        .color(theme_cfg.text_muted)
                        .selectable(true);

                    // Optional tags (Album Artist, Composer, Label)
                    let mut extra_tags = column![].spacing(2);
                    if let Some(ref alb_artist) = self.cached.album_artist_tag {
                        extra_tags = extra_tags.push(
                            text(ui_font, alb_artist.as_str())
                                .size(ui_font.px(11.0))
                                .color(theme_cfg.text_muted)
                                .selectable(true),
                        );
                    }
                    if let Some(ref comp) = self.cached.composer_tag {
                        extra_tags = extra_tags.push(
                            text(ui_font, comp.as_str())
                                .size(ui_font.px(11.0))
                                .color(theme_cfg.text_muted)
                                .selectable(true),
                        );
                    }

                    // Up Next Section Header (natural casing, font size 11 matching secondary headers)
                    let mut up_next_tags = row![].spacing(6).align_y(Alignment::Center);
                    if repeat_mode != RepeatMode::Off {
                        let repeat_svg = if repeat_mode == RepeatMode::One {
                            icons::REPEAT_ONE_SVG
                        } else {
                            icons::REPEAT_SVG
                        };
                        up_next_tags = up_next_tags.push(
                            row![
                                icons::icon(repeat_svg, 10.0, theme_cfg.primary),
                                text(ui_font, repeat_mode.label())
                                    .size(ui_font.px(10.0))
                                    .color(theme_cfg.primary),
                            ]
                            .spacing(3)
                            .align_y(Alignment::Center),
                        );
                    }
                    if is_shuffle {
                        up_next_tags = up_next_tags.push(
                            row![
                                icons::icon(icons::SHUFFLE_SVG, 10.0, theme_cfg.primary),
                                text(ui_font, "Shuffle")
                                    .size(ui_font.px(10.0))
                                    .color(theme_cfg.primary),
                            ]
                            .spacing(3)
                            .align_y(Alignment::Center),
                        );
                    }

                    let up_next_header = row![
                        text(ui_font, "Up next")
                            .size(ui_font.px(11.0))
                            .color(theme_cfg.primary),
                        Space::new().width(Length::Fill),
                        up_next_tags,
                    ]
                    .align_y(Alignment::Center);

                    // Up Next Content Item
                    let next_track_item: Element<'a, Message> = match next_track {
                        Some(next) => {
                            let next_id = next.id;
                            let next_duration = next.duration_label.as_str();
                            let next_title = &next.title;
                            let next_subtitle = if !self.cached.next_subtitle.is_empty() {
                                self.cached.next_subtitle.as_str()
                            } else {
                                next.album.as_ref()
                            };

                            let next_info = column![
                                text(ui_font, next_title)
                                    .size(ui_font.px(12.0))
                                    .color(theme_cfg.text),
                                text(ui_font, next_subtitle)
                                    .size(ui_font.px(11.0))
                                    .color(theme_cfg.text_muted),
                            ]
                            .spacing(2)
                            .width(Length::Fill);

                            let duration_tag = text(ui_font, next_duration)
                                .size(ui_font.px(11.0))
                                .color(theme_cfg.text_muted);

                            button(
                                row![next_info, duration_tag,]
                                    .spacing(8)
                                    .align_y(Alignment::Center),
                            )
                            .style(styles::tile(theme_cfg))
                            .padding(0)
                            .on_press(Message::PlayTrack(next_id))
                            .width(Length::Fill)
                            .boxed()
                        }
                        None => text(ui_font, "No upcoming tracks")
                            .size(ui_font.px(11.0))
                            .color(theme_cfg.text_muted)
                            .boxed(),
                    };

                    // Technical Details Section ("Properties", size 11, without icon)
                    let tech_info_section: Element<'a, Message> =
                        if !self.cached.tech_properties.is_empty() {
                            let mut prop_col = column![
                                text(ui_font, "Properties")
                                    .size(ui_font.px(11.0))
                                    .color(theme_cfg.primary),
                            ]
                            .spacing(4);

                            for (label, val) in &self.cached.tech_properties {
                                prop_col = prop_col.push(
                                    row![
                                        text(ui_font, *label)
                                            .size(ui_font.px(11.0))
                                            .color(theme_cfg.text_muted)
                                            .width(80),
                                        text(ui_font, val.as_str())
                                            .size(ui_font.px(11.0))
                                            .color(theme_cfg.text)
                                            .selectable(true),
                                    ]
                                    .align_y(Alignment::Center)
                                    .boxed(),
                                );
                            }

                            prop_col.boxed()
                        } else {
                            Space::new().boxed()
                        };

                    let card_inner = column![
                        title,
                        artist_album_text,
                        details_row,
                        extra_tags,
                        component::border_vert(1.0, theme_cfg.border),
                        tech_info_section,
                        component::border_vert(1.0, theme_cfg.border),
                        up_next_header,
                        next_track_item,
                    ]
                    .spacing(8)
                    .width(Length::Fill);

                    let padded_card_inner =
                        container(card_inner)
                            .width(Length::Fill)
                            .padding(iced::Padding {
                                top: 14.0,
                                right: 14.0,
                                bottom: 18.0,
                                left: 14.0,
                            });

                    let card_body: Element<'a, Message> = if needs_scroll {
                        scrollable(padded_card_inner)
                            .id(iced::widget::Id::new("now_playing_info_scroll"))
                            .direction(scrollable::Direction::Vertical(
                                scrollable::Scrollbar::new().width(4).scroller_width(4),
                            ))
                            .width(Length::Fill)
                            .height(Length::Shrink)
                            .style(styles::scrollable_style(theme_cfg))
                            .boxed()
                    } else {
                        padded_card_inner.boxed()
                    };

                    // Card container matching the general app UI with balanced bottom padding
                    let bottom_right_card = container(card_body)
                        .width(INFO_PANEL_WIDTH)
                        .clip(true)
                        .style(move |_| container::Style {
                            background: Some(iced::Background::Color(theme_cfg.surface)),
                            border: iced::Border {
                                radius: theme_cfg.border_radius.md,
                                color: theme_cfg.border,
                                width: 1.0,
                            },
                            text_color: Some(theme_cfg.text),
                            ..Default::default()
                        });

                    let mut right_section = column![Space::new().height(Length::Fill).boxed()]
                        .width(INFO_PANEL_WIDTH)
                        .height(Length::Fill)
                        .align_x(Alignment::Center);

                    if let Some(c_size) = cover_size {
                        let cover_icon_size = (c_size * 0.36).clamp(16.0, 100.0);
                        let cover_art = component::cover_art(
                            theme_cfg,
                            current_cover,
                            c_size,
                            theme_cfg.border_radius.md,
                            icons::ALBUM_SVG,
                            cover_icon_size,
                            theme_cfg.primary,
                        );
                        right_section = right_section
                            .push(cover_art)
                            .push(Space::new().height(COVER_ART_GAP).boxed());
                    }

                    right_section = right_section.push(bottom_right_card.boxed());

                    row![
                        Space::new().width(Length::Fill).boxed(),
                        right_section.boxed()
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .boxed()
                }))
                .padding(24)
                .width(Length::Fill)
                .height(Length::Fill);

                stack![lyrics_panel, right_overlay]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .boxed()
            }
            None => container(component::empty_state(
                theme_cfg,
                fonts.ui.font().family,
                "No track playing",
                "Select a song from the library to view track details and lyrics",
            ))
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .boxed(),
        };

        // Very blurry version of the cover as the background
        let foreground = container(content).width(Length::Fill).height(Length::Fill);

        match blurred_cover {
            Some(backdrop) => {
                let bg_img = image(backdrop.handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover);

                let scrim_overlay = container("")
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(iced::Background::Color(palette.scrim)),
                        ..Default::default()
                    });

                stack![bg_img, scrim_overlay, foreground]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .boxed()
            }
            None => container(foreground)
                .style(styles::main_background(theme_cfg))
                .width(Length::Fill)
                .height(Length::Fill)
                .boxed(),
        }
    }
}

/// Foreground and hover colors for the borderless right-drawer lyrics view.
#[derive(Debug, Clone, Copy)]
pub struct AmbientLyricsColors {
    pub active: iced::Color,
    pub text: iced::Color,
    pub muted: iced::Color,
    pub hover_bg: iced::Color,
}

impl NowPlayingView {
    /// Renders a clean, borderless lyrics column directly over the floating shell's
    /// ambient blurred backdrop (for the collapsible right drawer).
    pub fn view_ambient_lyrics<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        fonts: &'a FontConfig,
        current_track: Option<&'a Track>,
        position_ms: u64,
        colors: AmbientLyricsColors,
    ) -> Element<'a, Message> {
        let AmbientLyricsColors {
            active: active_color,
            text: text_color,
            muted: muted_color,
            hover_bg,
        } = colors;
        let ui_font = fonts.ui.font();
        let Some(_track) = current_track else {
            return container(
                column![
                    text(ui_font, "No track playing")
                        .size(ui_font.px(13.0))
                        .color(text_color),
                    Space::new().height(4),
                    text(ui_font, "Play a song to view synced lyrics here.")
                        .size(ui_font.px(11.0))
                        .color(muted_color),
                ]
                .align_x(Alignment::Start),
            )
            .padding([24, 16])
            .width(Length::Fill)
            .height(Length::Fill)
            .boxed();
        };

        let lyrics_font = fonts.lyrics.iced_font_or(ui_font.family);
        let base_size = u32::from(fonts.lyrics.size);
        let inactive_size = base_size.saturating_sub(1).max(11);
        let active_size = base_size.saturating_add(2);

        let lyrics_body: Element<'a, Message> = match &self.parsed_lyrics {
            Some(ParsedLyrics::Synced(lines)) => {
                let active_idx = self
                    .parsed_lyrics
                    .as_ref()
                    .and_then(|p| p.active_line_index(position_ms));

                let mut col = column![].spacing(10).width(Length::Fill);
                for (idx, line) in lines.iter().enumerate() {
                    let is_active = active_idx == Some(idx);
                    let display_text = if line.text.is_empty() {
                        "•••"
                    } else {
                        line.text.as_str()
                    };
                    let line_color = if is_active { active_color } else { muted_color };
                    let line_size = if is_active {
                        active_size
                    } else {
                        inactive_size
                    };
                    let lyric_btn = button(
                        text(ui_font.family, display_text)
                            .size(line_size)
                            .color(line_color)
                            .font(lyrics_font),
                    )
                    .on_press(Message::SeekToMs(line.time_ms))
                    .padding([4, 6])
                    .width(Length::Fill)
                    .style(move |_, status| {
                        let background = match status {
                            iced::widget::button::Status::Hovered => {
                                Some(iced::Background::Color(hover_bg))
                            }
                            iced::widget::button::Status::Pressed => {
                                Some(iced::Background::Color(iced::Color {
                                    a: (hover_bg.a * 1.6).clamp(0.0, 1.0),
                                    ..hover_bg
                                }))
                            }
                            iced::widget::button::Status::Active
                            | iced::widget::button::Status::Disabled => None,
                        };
                        iced::widget::button::Style {
                            background,
                            border: iced::Border {
                                radius: 8.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    });
                    col = col.push(lyric_btn);
                }
                col.boxed()
            }
            Some(ParsedLyrics::Plain(lyr)) => text(ui_font.family, lyr)
                .size(base_size)
                .color(text_color)
                .font(lyrics_font)
                .selectable(true)
                .boxed(),
            None => {
                if let Some(ref lyr) = self.current_lyrics {
                    text(ui_font.family, lyr)
                        .size(base_size)
                        .color(text_color)
                        .font(lyrics_font)
                        .selectable(true)
                        .boxed()
                } else {
                    column![
                        text(ui_font, "No lyrics available")
                            .size(ui_font.px(13.0))
                            .color(text_color),
                        Space::new().height(4),
                        text(ui_font, "Add a .lrc file or embed lyrics in the track.")
                            .size(ui_font.px(11.0))
                            .color(muted_color),
                    ]
                    .boxed()
                }
            }
        };

        let padded = container(lyrics_body)
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 12.0,
                right: 16.0,
                bottom: 32.0,
                left: 14.0,
            });

        scrollable(padded)
            .id(iced::widget::Id::new("ambient_lyrics_scroll"))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(styles::scrollable_style(theme_cfg))
            .boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadence_definitions::RepeatMode;
    use cadence_theme::ThemeConfig;
    use metadata::AudioTechnicalInfo;
    use model::{Track, TrackRow};

    #[test]
    fn test_now_playing_scroll_state() {
        let mut view = NowPlayingView::default();
        assert_eq!(view.scroll_offset.get(), 0.0);
        view.scroll_offset.set(175.0);
        assert_eq!(view.scroll_offset.get(), 175.0);

        // Updating track to a new track resets scroll
        let track = Track {
            id: 2,
            file_path: "/music/track2.flac".to_string(),
            title: "Track 2".to_string(),
            artist: "Artist".to_string(),
            album_artist: None,
            album: "Album".to_string(),
            genre: None,
            duration_ms: 100_000,
            track_num: None,
            disc_num: None,
            year: None,
            composer: None,
            label: None,
            musicbrainz_track_id: None,
            musicbrainz_artist_id: None,
            musicbrainz_album_id: None,
            added_timestamp: 1700000000,
        };
        view.update_track(Some(&track));
        assert_eq!(view.scroll_offset.get(), 0.0);

        view.scroll_offset.set(90.0);
        // Updating track to the SAME track does not reset scroll
        view.update_track(Some(&track));
        assert_eq!(view.scroll_offset.get(), 90.0);

        view.clear();
        assert_eq!(view.scroll_offset.get(), 0.0);
    }

    #[test]
    fn test_now_playing_empty_state_renders() {
        let theme_cfg = ThemeConfig::default();
        let fonts = FontConfig::default();
        let now_playing_view = NowPlayingView::default();

        let _element = now_playing_view.view(
            &theme_cfg,
            &fonts,
            None,
            None,
            None,
            None,
            RepeatMode::Off,
            false,
            0,
            None,
        );
    }

    #[test]
    fn test_now_playing_with_track_and_next_track() {
        let theme_cfg = ThemeConfig::default();
        let fonts = FontConfig::default();

        let track = Track {
            id: 1,
            file_path: "/music/track1.flac".to_string(),
            title: "Neon Dreams".to_string(),
            artist: "Synthwave Master".to_string(),
            album_artist: None,
            album: "Future Echoes".to_string(),
            genre: Some("Synthwave".to_string()),
            duration_ms: 215_000,
            track_num: Some(3),
            disc_num: Some(1),
            year: Some(2025),
            composer: Some("Composer X".to_string()),
            label: Some("Vibe Records".to_string()),
            musicbrainz_track_id: None,
            musicbrainz_artist_id: None,
            musicbrainz_album_id: None,
            added_timestamp: 1700000000,
        };

        let next_track = TrackRow {
            id: 2,
            file_path: "/music/track2.flac".into(),
            title: "Night Cruise".to_string(),
            artist: "Synthwave Master".into(),
            album: "Future Echoes".into(),
            duration_ms: 198_000,
            duration_label: "3:18".into(),
            year: None,
            track_num: None,
            disc_num: None,
            album_artist: None,
            genre: None,
        };

        let tech_info = AudioTechnicalInfo {
            format_name: "FLAC Lossless".to_string(),
            codec_name: "FLAC".to_string(),
            sample_rate_hz: 48000,
            bit_depth: Some(24),
            channels: 2,
            channel_layout: "Stereo".to_string(),
            bitrate_kbps: Some(960),
            file_size_bytes: 25_800_000,
        };

        let lyrics_text = "[00:00.00] Cruising down the neon street\n[00:15.00] Bass in the night";
        let mut now_playing_view = NowPlayingView::default();
        now_playing_view.set_lyrics(Some(lyrics_text.to_string()));
        now_playing_view.update_track(Some(&track));
        now_playing_view.update_next_track(Some(&next_track));
        now_playing_view.update_tech_info(Some(&tech_info));

        let _element = now_playing_view.view(
            &theme_cfg,
            &fonts,
            Some(&track),
            None,
            None,
            Some(&next_track),
            RepeatMode::One,
            true,
            5_000,
            Some(&tech_info),
        );
    }

    fn backdrop_with_tone(tone: thumbnail::BackdropTone) -> BlurredBackdrop {
        BlurredBackdrop {
            handle: image::Handle::from_bytes(Vec::new()),
            tone: Some(tone),
        }
    }

    #[test]
    fn test_lyrics_palette_without_backdrop_preserves_theme() {
        let theme_cfg = ThemeConfig::default();
        let palette = resolve_lyrics_palette(&theme_cfg, None);
        assert_eq!(palette.active, theme_cfg.primary);
        assert_eq!(palette.text, theme_cfg.text);
        assert_eq!(palette.muted, theme_cfg.text_muted);
        assert_eq!(palette.hover_bg, None);
    }

    #[test]
    fn test_lyrics_palette_light_theme_on_dark_backdrop() {
        let theme_cfg = ThemeConfig {
            primary: iced::Color::from_rgb8(0x16, 0x16, 0x16),
            text: iced::Color::from_rgb8(0x1a, 0x1a, 0x1a),
            text_muted: iced::Color::from_rgb8(0x71, 0x71, 0x71),
            ..Default::default()
        };

        let backdrop = backdrop_with_tone(thumbnail::BackdropTone {
            mean_rgb: [0.05, 0.05, 0.08],
            mean_luminance: 0.02,
            dark_luminance: 0.01,
            bright_luminance: 0.05,
        });

        let palette = resolve_lyrics_palette(&theme_cfg, Some(&backdrop));
        assert_eq!(palette.scrim.r, 0.0);
        assert_eq!(palette.scrim.g, 0.0);
        assert_eq!(palette.scrim.b, 0.0);
        assert!(palette.hover_bg.is_some());

        let eff_mean = (1.0 - palette.scrim.a) * 0.02;
        assert!(cadence_color::effective_contrast(palette.active, eff_mean) >= 4.5);
        assert!(cadence_color::effective_contrast(palette.text, eff_mean) >= 4.5);
        assert!(cadence_color::effective_contrast(palette.muted, eff_mean) >= 4.0);
    }

    #[test]
    fn test_lyrics_palette_dark_theme_on_bright_backdrop() {
        let theme_cfg = ThemeConfig {
            primary: iced::Color::from_rgb8(0xff, 0xff, 0xff),
            text: iced::Color::from_rgb8(0xf0, 0xf0, 0xf0),
            text_muted: iced::Color::from_rgb8(0x78, 0x78, 0x78),
            ..Default::default()
        };

        let backdrop = backdrop_with_tone(thumbnail::BackdropTone {
            mean_rgb: [0.95, 0.95, 0.95],
            mean_luminance: 0.88,
            dark_luminance: 0.78,
            bright_luminance: 0.95,
        });

        let palette = resolve_lyrics_palette(&theme_cfg, Some(&backdrop));
        assert_eq!(palette.scrim.r, 1.0);
        assert_eq!(palette.scrim.g, 1.0);
        assert_eq!(palette.scrim.b, 1.0);
        assert!(palette.hover_bg.is_some());

        let eff_mean = palette.scrim.a + (1.0 - palette.scrim.a) * 0.88;
        assert!(cadence_color::effective_contrast(palette.active, eff_mean) >= 4.5);
        assert!(cadence_color::effective_contrast(palette.text, eff_mean) >= 4.5);
        assert!(cadence_color::effective_contrast(palette.muted, eff_mean) >= 4.0);
    }

    #[test]
    fn test_lyrics_palette_colored_primary_clash_and_pass() {
        let theme_cfg = ThemeConfig {
            primary: iced::Color::from_rgb8(0xfc, 0x5d, 0x7c),
            ..Default::default()
        };

        // On a mid-bright backdrop, #fc5d7c clashes and falls back to dark ink.
        let bright_backdrop = backdrop_with_tone(thumbnail::BackdropTone {
            mean_rgb: [0.75, 0.75, 0.75],
            mean_luminance: 0.55,
            dark_luminance: 0.45,
            bright_luminance: 0.70,
        });
        let bright_palette = resolve_lyrics_palette(&theme_cfg, Some(&bright_backdrop));
        assert_ne!(bright_palette.active, theme_cfg.primary);
        let eff_mean = bright_palette.scrim.a + (1.0 - bright_palette.scrim.a) * 0.55;
        assert!(cadence_color::effective_contrast(bright_palette.active, eff_mean) >= 4.5);

        // On a pitch-black backdrop, #fc5d7c has strong contrast and is preserved.
        let dark_backdrop = backdrop_with_tone(thumbnail::BackdropTone {
            mean_rgb: [0.02, 0.02, 0.02],
            mean_luminance: 0.005,
            dark_luminance: 0.002,
            bright_luminance: 0.02,
        });
        let dark_palette = resolve_lyrics_palette(&theme_cfg, Some(&dark_backdrop));
        assert_eq!(dark_palette.active, theme_cfg.primary);
    }

    #[test]
    fn test_lyrics_palette_split_contrast_backdrop() {
        let theme_cfg = ThemeConfig::default();

        // Dark-leaning split backdrop
        let dark_split = backdrop_with_tone(thumbnail::BackdropTone {
            mean_rgb: [0.45, 0.45, 0.45],
            mean_luminance: 0.38,
            dark_luminance: 0.01,
            bright_luminance: 0.90,
        });
        let dark_palette = resolve_lyrics_palette(&theme_cfg, Some(&dark_split));
        let dark_worst = (1.0 - dark_palette.scrim.a) * 0.90;
        assert!(cadence_color::effective_contrast(dark_palette.active, dark_worst) >= 4.5);
        assert!(cadence_color::effective_contrast(dark_palette.text, dark_worst) >= 4.5);
        assert!(cadence_color::effective_contrast(dark_palette.muted, dark_worst) >= 4.0);

        // Light-leaning split backdrop
        let light_split = backdrop_with_tone(thumbnail::BackdropTone {
            mean_rgb: [0.65, 0.65, 0.65],
            mean_luminance: 0.48,
            dark_luminance: 0.01,
            bright_luminance: 0.90,
        });
        let light_palette = resolve_lyrics_palette(&theme_cfg, Some(&light_split));
        let light_worst = light_palette.scrim.a + (1.0 - light_palette.scrim.a) * 0.01;
        assert!(cadence_color::effective_contrast(light_palette.active, light_worst) >= 4.5);
        assert!(cadence_color::effective_contrast(light_palette.text, light_worst) >= 4.5);
        assert!(cadence_color::effective_contrast(light_palette.muted, light_worst) >= 4.0);
    }
}
