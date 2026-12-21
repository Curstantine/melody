use iced::widget::{Space, Widget, column, container, mouse_area, row, stack};
use iced::{Element, Length};

use cadence_component::{
    PlayerBarActions, PlayerPlaybackState, PlayerTrackInfo, button, icons, styles, text,
};
use cadence_theme::ThemeConfig;
use cadence_window::WindowControlMessages;

use config::ViewTab;
use layout::schema::{ContainerStyle, LayoutComponent, LayoutNode, Orientation};

use crate::app::App;
use crate::message::Message;
use crate::views::{StatusBar, StatusBarContext};

impl App {
    pub fn render_layout<'a>(&'a self, theme_cfg: &'a ThemeConfig) -> Element<'a, Message> {
        let root = &self.layout_manager.current_template.root;
        let layout_element = self.render_layout_node(root, theme_cfg);

        container(layout_element)
            .style(styles::main_background(theme_cfg))
            .width(Length::Fill)
            .height(Length::Fill)
            .boxed()
    }

    pub fn render_layout_node<'a>(
        &'a self,
        node: &'a LayoutNode,
        theme_cfg: &'a ThemeConfig,
    ) -> Element<'a, Message> {
        match node {
            LayoutNode::Column {
                children,
                width,
                height,
                spacing,
                padding,
                align,
            } => {
                let mut col = column![]
                    .spacing(*spacing)
                    .padding(to_iced_padding(*padding))
                    .align_x(align.to_iced_alignment())
                    .width(width.to_iced_length())
                    .height(height.to_iced_length());

                for child in children {
                    col = col.push(self.render_layout_node(child, theme_cfg));
                }
                col.boxed()
            }

            LayoutNode::Row {
                children,
                width,
                height,
                spacing,
                padding,
                align,
            } => {
                let mut r = row![]
                    .spacing(*spacing)
                    .padding(to_iced_padding(*padding))
                    .align_y(align.to_iced_alignment())
                    .width(width.to_iced_length())
                    .height(height.to_iced_length());

                for child in children {
                    r = r.push(self.render_layout_node(child, theme_cfg));
                }
                r.boxed()
            }

            LayoutNode::Stack {
                children,
                width,
                height,
            } => {
                let mut st = stack![]
                    .width(width.to_iced_length())
                    .height(height.to_iced_length());

                for child in children {
                    st = st.push(self.render_layout_node(child, theme_cfg));
                }
                st.boxed()
            }

            LayoutNode::Container {
                child,
                width,
                height,
                padding,
                style,
            } => {
                let content = self.render_layout_node(child, theme_cfg);
                let cont = container(content)
                    .padding(to_iced_padding(*padding))
                    .width(width.to_iced_length())
                    .height(height.to_iced_length());

                match style {
                    ContainerStyle::Surface => cont.style(styles::sidebar_container(theme_cfg)),
                    ContainerStyle::MainBackground => {
                        cont.style(styles::main_background(theme_cfg))
                    }
                    ContainerStyle::Panel => cont.style(styles::sidebar_container(theme_cfg)),
                    ContainerStyle::Transparent => cont,
                }
                .boxed()
            }

            LayoutNode::Divider { orientation, size } => match orientation {
                Orientation::Horizontal => container("")
                    .width(Length::Fill)
                    .height(Length::Fixed(*size))
                    .style(move |_| container::Style {
                        background: Some(iced::Background::Color(theme_cfg.border)),
                        ..Default::default()
                    })
                    .boxed(),
                Orientation::Vertical => container("")
                    .width(Length::Fixed(*size))
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(iced::Background::Color(theme_cfg.border)),
                        ..Default::default()
                    })
                    .boxed(),
            },

            LayoutNode::Spacer { width, height } => Space::new()
                .width(width.to_iced_length())
                .height(height.to_iced_length())
                .boxed(),

            LayoutNode::Component(component) => self.render_component(component, theme_cfg),
        }
    }

    pub fn render_component<'a>(
        &'a self,
        component: &'a LayoutComponent,
        theme_cfg: &'a ThemeConfig,
    ) -> Element<'a, Message> {
        match component {
            LayoutComponent::Navbar {
                orientation,
                show_settings,
            } => self.render_navbar(*orientation, *show_settings, theme_cfg),

            LayoutComponent::MainView => container(self.render_main_view(theme_cfg))
                .width(Length::Fill)
                .height(Length::Fill)
                .clip(true)
                .boxed(),

            LayoutComponent::Tracks => container(self.library.view(
                theme_cfg,
                self.fonts.ui.font(),
                self.current_track_id,
                self.is_playing,
                &self.layout_manager.current_template.view_formats.library,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .boxed(),

            LayoutComponent::Albums => container(self.albums.view(
                theme_cfg,
                self.fonts.ui.font(),
                &self.layout_manager.current_template.view_formats.albums,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .boxed(),

            LayoutComponent::Artists => container(self.artists.view(
                theme_cfg,
                self.fonts.ui.font(),
                &self.layout_manager.current_template.view_formats.artists,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .boxed(),

            LayoutComponent::Playlists => container(self.playlists.view(
                theme_cfg,
                self.fonts.ui.font(),
                &self.queues,
                self.dragging_queue_track,
                self.dragging_detail,
                &self.layout_manager.current_template.view_formats.playlists,
                &self.layout_manager.current_template.view_formats.queue,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .boxed(),

            LayoutComponent::Queue => container(self.playlists.view_queues(
                theme_cfg,
                self.fonts.ui.font(),
                &self.queues,
                self.dragging_queue_track,
                &self.layout_manager.current_template.view_formats.queue,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .boxed(),

            LayoutComponent::Lyrics => {
                let next_track = self.get_next_track();
                container(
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
                    ),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .clip(true)
                .boxed()
            }

            LayoutComponent::Settings => container(self.render_settings_view(theme_cfg))
                .width(Length::Fill)
                .height(Length::Fill)
                .clip(true)
                .boxed(),

            LayoutComponent::PlayerBar => self.player_bar.view(
                theme_cfg,
                self.fonts.ui.font(),
                self.player_track_info(),
                "Melody",
                self.current_cover.as_ref(),
                PlayerPlaybackState {
                    is_playing: self.is_playing,
                    position_ms: self.position_ms,
                    duration_ms: self.duration_ms,
                    volume: self.volume,
                    is_shuffle: self.is_shuffle,
                    repeat_mode: self.repeat_mode,
                },
                PlayerBarActions {
                    on_previous: Message::PreviousTrack,
                    on_toggle_play_pause: Message::TogglePlayPause,
                    on_stop: Message::Stop,
                    on_next: Message::NextTrack,
                    on_seek: Message::Seek,
                    on_seek_finished: Message::SeekFinished,
                    on_volume_changed: Message::VolumeChanged,
                    on_volume_release: Some(Message::SaveState),
                    on_toggle_mute: Message::ToggleMute,
                    on_toggle_shuffle: Message::ToggleShuffle,
                    on_toggle_repeat: Message::ToggleRepeat,
                    on_track_right_press: Some(Message::OpenPlayerBarContextMenu),
                },
            ),

            LayoutComponent::TrackInfo => container(self.player_bar.view_track_info(
                theme_cfg,
                self.fonts.ui.font(),
                self.player_track_info(),
                "Melody",
                self.current_cover.as_ref(),
                Some(Message::OpenPlayerBarContextMenu),
            ))
            .padding([4, 8])
            .boxed(),

            LayoutComponent::PlayerControls => container(self.player_bar.view_controls(
                theme_cfg,
                self.is_playing,
                Message::PreviousTrack,
                Message::TogglePlayPause,
                Message::Stop,
                Message::NextTrack,
            ))
            .padding([4, 8])
            .boxed(),

            LayoutComponent::SeekBar => container(self.player_bar.view_seek_bar(
                theme_cfg,
                self.fonts.ui.font(),
                self.position_ms,
                self.duration_ms,
                Message::Seek,
                Message::SeekFinished,
            ))
            .padding([4, 8])
            .boxed(),

            LayoutComponent::VolumeControl => container(self.player_bar.view_volume(
                theme_cfg,
                self.fonts.ui.font(),
                self.volume,
                Message::VolumeChanged,
                Some(Message::SaveState),
                Message::ToggleMute,
            ))
            .padding([4, 8])
            .boxed(),

            LayoutComponent::PlaybackOptions => container(self.player_bar.view_options(
                theme_cfg,
                self.is_shuffle,
                self.repeat_mode,
                Message::ToggleShuffle,
                Message::ToggleRepeat,
            ))
            .padding([4, 8])
            .boxed(),

            LayoutComponent::StatusBar => StatusBar::view(
                theme_cfg,
                self.fonts.ui.font(),
                self.create_status_bar_context(),
            ),
        }
    }

    pub fn render_navbar<'a>(
        &'a self,
        orientation: Orientation,
        show_settings: bool,
        theme_cfg: &'a ThemeConfig,
    ) -> Element<'a, Message> {
        let is_any_dragging = self.dragging_tab.is_some();

        let tab_buttons = self.tab_order.iter().map(|&tab| -> Element<'_, Message> {
            let is_selected = self.active_tab == tab;
            let is_dragging = self.dragging_tab == Some(tab);
            let is_hovered = self.hovered_tab == Some(tab);

            let tab_icon_color = if is_selected || is_dragging {
                theme_cfg.primary
            } else if is_hovered {
                theme_cfg.text
            } else {
                theme_cfg.text_muted
            };

            let ui_font = self.fonts.ui.font();
            let tab_inner = row![
                icons::icon(view_tab_icon_svg(tab), 12.0, tab_icon_color),
                text(ui_font, tab.label())
                    .size(ui_font.px(11.0))
                    .line_height(1.0)
                    .color(if is_selected || is_dragging {
                        theme_cfg.primary
                    } else if is_hovered {
                        theme_cfg.text
                    } else {
                        theme_cfg.text_muted
                    }),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center);

            let mut tab_container =
                container(tab_inner)
                    .padding([5, 10])
                    .style(styles::header_tab_container(
                        theme_cfg,
                        is_selected,
                        is_hovered,
                        is_dragging,
                    ));

            if orientation == Orientation::Vertical {
                tab_container = tab_container.width(Length::Fill);
            }

            mouse_area(tab_container)
                .on_press(Message::TabDragStarted(tab))
                .on_release(Message::TabDragReleased)
                .on_enter(if is_any_dragging {
                    Message::TabDraggedOver(tab)
                } else {
                    Message::TabHovered(Some(tab))
                })
                .on_exit(Message::TabHovered(None))
                .boxed()
        });

        let settings_btn = button(icons::icon(
            icons::SETTINGS_SVG,
            14.0,
            if self.active_tab == ViewTab::Settings {
                theme_cfg.primary
            } else {
                theme_cfg.text_muted
            },
        ))
        .padding([4, 8])
        .style(styles::icon_control_button(theme_cfg))
        .on_press(Message::SelectTab(ViewTab::Settings));

        match orientation {
            Orientation::Horizontal => {
                let merged_titlebar = self.use_custom_titlebar()
                    && self
                        .layout_manager
                        .current_template
                        .root
                        .has_top_horizontal_navbar();
                let mut nav_row = row![].spacing(4).align_y(iced::Alignment::Center);
                for btn in tab_buttons {
                    nav_row = nav_row.push(btn);
                }

                if merged_titlebar {
                    let drag_space =
                        mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(32.0)))
                            .on_press(Message::TitlebarPressed)
                            .on_right_press(Message::WindowShowSystemMenu);
                    nav_row = nav_row.push(drag_space.boxed());

                    if show_settings {
                        nav_row = nav_row.push(settings_btn.boxed());
                    }
                    nav_row = nav_row.push(cadence_window::window_controls_row(
                        theme_cfg,
                        self.is_maximized,
                        self.is_window_focused,
                        WindowControlMessages {
                            on_minimize: Message::WindowMinimize,
                            on_toggle_maximize: Message::WindowToggleMaximize,
                            on_close: Message::WindowClose,
                        },
                    ));

                    let pad = iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 12.0,
                    };
                    container(nav_row.padding(pad).height(32))
                        .style(styles::top_bar_container(theme_cfg))
                        .width(Length::Fill)
                        .height(32)
                        .boxed()
                } else {
                    if show_settings {
                        nav_row = nav_row.push(Space::new().width(Length::Fill).boxed());
                        nav_row = nav_row.push(settings_btn.boxed());
                    }

                    container(nav_row.padding([4, 12]).height(32))
                        .style(styles::top_bar_container(theme_cfg))
                        .width(Length::Fill)
                        .height(32)
                        .boxed()
                }
            }

            Orientation::Vertical => {
                let mut nav_col = column![]
                    .spacing(4)
                    .align_x(iced::Alignment::Start)
                    .width(Length::Fill);

                for btn in tab_buttons {
                    nav_col = nav_col.push(btn);
                }

                if show_settings {
                    nav_col = nav_col.push(Space::new().height(Length::Fill).boxed());
                    let settings_is_selected = self.active_tab == ViewTab::Settings;
                    let settings_row = row![
                        icons::icon(
                            icons::SETTINGS_SVG,
                            12.0,
                            if settings_is_selected {
                                theme_cfg.primary
                            } else {
                                theme_cfg.text_muted
                            },
                        ),
                        text(self.fonts.ui.font(), "Settings")
                            .size(self.fonts.ui.font().px(11.0))
                            .line_height(1.0)
                            .color(if settings_is_selected {
                                theme_cfg.primary
                            } else {
                                theme_cfg.text_muted
                            })
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center);

                    let settings_container = mouse_area(
                        container(settings_row)
                            .padding([5, 10])
                            .width(Length::Fill)
                            .style(styles::header_tab_container(
                                theme_cfg,
                                settings_is_selected,
                                false,
                                false,
                            )),
                    )
                    .on_press(Message::SelectTab(ViewTab::Settings));

                    nav_col = nav_col.push(settings_container.boxed());
                }

                container(nav_col.padding([8, 8]))
                    .style(styles::top_bar_container(theme_cfg))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .boxed()
            }
        }
    }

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

    pub fn create_status_bar_context(&self) -> StatusBarContext<'_> {
        let (queue_name, queue_tracks) = if self.queues.active_queue().is_some() {
            (
                Some(self.status_queue_name.as_str()),
                Some(self.status_queue_tracks.as_str()),
            )
        } else {
            (None, None)
        };

        StatusBarContext {
            active_tab: self.active_tab,
            tracks_count_label: &self.library.status_count_str,
            filter_indicator_label: &self.library.status_filter_str,
            album_count_label: &self.albums.status_count_str,
            album_tracks_label: &self.albums.status_tracks_str,
            album_duration_label: &self.albums.status_duration_str,
            album_filter_label: &self.albums.status_filter_str,
            artist_count_label: &self.artists.status_count_str,
            artist_albums_label: &self.artists.status_albums_str,
            artist_tracks_label: &self.artists.status_tracks_str,
            artist_filter_label: &self.artists.status_filter_str,
            now_playing_label: if self.current_track.is_some() {
                Some(&self.status_now_playing_title)
            } else {
                None
            },
            now_playing_album: self.current_track.as_ref().map(|t| t.album.as_str()),
            now_playing_duration: if self.current_track.is_some() {
                Some(&self.status_now_playing_duration)
            } else {
                None
            },
            is_playing: self.is_playing,
            queue_name_label: queue_name,
            queue_tracks_label: queue_tracks,
            playlist_count_label: &self.status_playlist_count,
            queue_count_label: &self.status_queue_count,
            settings_indexed_label: &self.status_settings_str,
            is_scanning: self.is_scanning,
            scan_progress: self.scan_progress,
            is_generating_thumbnails: self.is_generating_thumbnails,
        }
    }

    fn player_track_info(&self) -> Option<PlayerTrackInfo<'_>> {
        self.current_track.as_ref().map(|t| PlayerTrackInfo {
            title: &t.title,
            subtitle: &self.player_bar_subtitle,
        })
    }
}

fn to_iced_padding(p: [f32; 4]) -> iced::Padding {
    iced::Padding {
        top: p[0],
        right: p[1],
        bottom: p[2],
        left: p[3],
    }
}

fn view_tab_icon_svg(tab: ViewTab) -> &'static str {
    match tab {
        ViewTab::Tracks => icons::MUSIC_NOTE_SVG,
        ViewTab::Lyrics => icons::SPEAKER_PLAYING_SVG,
        ViewTab::Albums => icons::ALBUM_SVG,
        ViewTab::Artists => icons::USER_AVATAR_SVG,
        ViewTab::Playlists => icons::PLAYLIST_SVG,
        ViewTab::Settings => icons::SETTINGS_SVG,
    }
}
