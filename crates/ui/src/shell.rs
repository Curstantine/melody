use iced::widget::{
    Space, Widget, column, container, image, mouse_area, row, scrollable, slider, stack,
};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Shadow, Vector,
};

use cadence_component::{button, icons, styles, text};
use cadence_definitions::RepeatMode;
use cadence_theme::ThemeConfig;
use cadence_window::WindowControlMessages;

use config::{RightDrawerMode, ViewTab};
use model::format_duration;

use crate::app::App;
use crate::message::Message;

const SHELL_GAP: f32 = 10.0;
const SHELL_OUTER_PADDING: f32 = 10.0;
const RAIL_WIDTH: f32 = 46.0;
const SIDEBAR_WIDTH: f32 = 236.0;
const RIGHT_DRAWER_WIDTH: f32 = 276.0;
const CARD_RADIUS: f32 = 16.0;
const PILL_RADIUS: f32 = 22.0;
const PLAYER_DOCK_RADIUS: f32 = 26.0;
const PLAYER_DOCK_HEIGHT: f32 = 60.0;
const PLAYER_DOCK_MAX_WIDTH: f32 = 640.0;
const RIGHT_DRAWER_QUEUE_LIMIT: usize = 80;

/// macOS-style sidebar toggle icon (left panel outline).
const SIDEBAR_TOGGLE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M4 5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2H4zm0 2h5v10H4V7zm7 0h9v10h-9V7z"/></svg>"#;

/// Speech bubble with quote marks for the synced lyrics drawer toggle.
const LYRICS_QUOTE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M20 2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h4l4 4l4-4h4a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2zM9.5 12.5H7V9.75C7 8.23 8.05 7 9.5 7v1.5c-.62 0-1 .52-1 1.25h1v2.75zm7 0H14V9.75c0-1.52 1.05-2.75 2.5-2.75v1.5c-.62 0-1 .52-1 1.25h1v2.75z"/></svg>"#;

/// Derived glass and ambient colors computed purely from the active [`ThemeConfig`]
/// so the floating shell adapts automatically to any light or dark TOML theme.
#[derive(Debug, Clone, Copy)]
struct ShellPalette {
    is_light: bool,
    ambient_wash: Color,
    ambient_text: Color,
    ambient_active: Color,
    ambient_muted: Color,
    ambient_hover: Color,
    card_bg: Color,
    card_border: Color,
    card_shadow: Shadow,
    pill_bg: Color,
    pill_border: Color,
    pill_shadow: Shadow,
    player_bg: Color,
    player_text: Color,
    player_muted: Color,
    inverted_bg: Color,
    inverted_fg: Color,
}

impl ShellPalette {
    fn from_theme(theme_cfg: &ThemeConfig, has_backdrop: bool) -> Self {
        let bg_lum = cadence_color::relative_luminance(theme_cfg.background);
        let is_light = bg_lum >= 0.45;

        let wash_alpha = if has_backdrop {
            if is_light { 0.64 } else { 0.72 }
        } else {
            1.0
        };
        let ambient_wash = with_alpha(theme_cfg.background, wash_alpha);

        let ambient_text = theme_cfg.text;
        let ambient_active = if cadence_color::contrast_ratio(
            cadence_color::relative_luminance(theme_cfg.primary),
            bg_lum,
        ) >= 3.2
        {
            theme_cfg.primary
        } else {
            theme_cfg.text
        };
        let ambient_muted = with_alpha(theme_cfg.text, if is_light { 0.56 } else { 0.62 });
        let ambient_hover = if is_light {
            Color::from_rgba(0.0, 0.0, 0.0, 0.07)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.09)
        };

        let card_bg = with_alpha(
            theme_cfg.surface,
            if has_backdrop {
                if is_light { 0.94 } else { 0.92 }
            } else {
                1.0
            },
        );
        let card_border = if is_light {
            Color::from_rgba(1.0, 1.0, 1.0, 0.65)
        } else {
            with_alpha(theme_cfg.border, 0.75)
        };
        let card_shadow = Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if is_light { 0.09 } else { 0.34 }),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 18.0,
        };

        let pill_bg = with_alpha(theme_cfg.surface, if is_light { 0.88 } else { 0.86 });
        let pill_border = if is_light {
            with_alpha(theme_cfg.border, 0.75)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
        };
        let pill_shadow = Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if is_light { 0.08 } else { 0.28 }),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 10.0,
        };

        let base_player_bg = theme_cfg.player_bar_bg.unwrap_or(theme_cfg.surface);
        let player_bg = with_alpha(base_player_bg, if is_light { 0.93 } else { 0.92 });
        let player_text = theme_cfg.player_bar_text.unwrap_or(theme_cfg.text);
        let player_muted = with_alpha(player_text, 0.62);

        let inverted_bg = theme_cfg.primary;
        let primary_lum = cadence_color::relative_luminance(theme_cfg.primary);
        let inverted_fg = if primary_lum >= 0.45 {
            Color::from_rgb(0.08, 0.08, 0.08)
        } else {
            Color::from_rgb(0.98, 0.98, 0.98)
        };

        Self {
            is_light,
            ambient_wash,
            ambient_text,
            ambient_active,
            ambient_muted,
            ambient_hover,
            card_bg,
            card_border,
            card_shadow,
            pill_bg,
            pill_border,
            pill_shadow,
            player_bg,
            player_text,
            player_muted,
            inverted_bg,
            inverted_fg,
        }
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

impl App {
    /// Renders the macOS / Cider-inspired 4-zone floating shell over an ambient
    /// album-art backdrop that adapts to the active [`ThemeConfig`].
    pub fn render_floating_shell<'a>(&'a self, theme_cfg: &'a ThemeConfig) -> Element<'a, Message> {
        let palette = ShellPalette::from_theme(theme_cfg, self.current_blurred_cover.is_some());

        let mut zones = row![]
            .spacing(SHELL_GAP)
            .width(Length::Fill)
            .height(Length::Fill);

        // Zone 1: Far-left slim icon rail
        zones = zones.push(self.render_icon_rail(theme_cfg, palette));

        // Zone 2: Floating "Library" sidebar card (collapsible)
        if self.show_library_sidebar {
            zones = zones.push(self.render_library_sidebar_card(theme_cfg, palette));
        }

        // Zone 3: Floating center main content card (with floating glass toolbar & bottom player dock)
        zones = zones.push(self.render_center_card(theme_cfg, palette));

        // Zone 4: Collapsible right ambient drawer (Lyrics or Up Next Queue)
        if self.right_drawer != RightDrawerMode::None {
            zones = zones.push(self.render_right_ambient_drawer(theme_cfg, palette));
        }

        let foreground = container(zones)
            .padding(SHELL_OUTER_PADDING)
            .width(Length::Fill)
            .height(Length::Fill);

        match &self.current_blurred_cover {
            Some(backdrop) => {
                let bg_img = image(backdrop.handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover);

                let wash = container("")
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(palette.ambient_wash)),
                        ..Default::default()
                    });

                stack![bg_img, wash, foreground]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .boxed()
            }
            None => container(foreground)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(theme_cfg.background)),
                    ..Default::default()
                })
                .boxed(),
        }
    }

    fn render_icon_rail<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        palette: ShellPalette,
    ) -> Element<'a, Message> {
        let is_any_dragging = self.dragging_tab.is_some();

        let search_btn = button(icons::icon(icons::SEARCH_SVG, 17.0, palette.ambient_text))
            .width(Length::Fixed(38.0))
            .height(Length::Fixed(38.0))
            .padding(0)
            .style(rail_icon_style(palette, false, false))
            .on_press(Message::FocusLibrarySearch);

        let mut rail_col = column![search_btn.boxed()]
            .spacing(8)
            .align_x(Alignment::Center)
            .width(Length::Fixed(RAIL_WIDTH))
            .height(Length::Fill)
            .padding(Padding {
                top: 4.0,
                right: 0.0,
                bottom: 4.0,
                left: 0.0,
            });

        for &tab in &self.tab_order {
            let is_selected = self.active_tab == tab;
            let is_dragging = self.dragging_tab == Some(tab);
            let is_hovered = self.hovered_tab == Some(tab);

            let icon_color = if is_selected || is_dragging {
                palette.ambient_active
            } else if is_hovered {
                palette.ambient_text
            } else {
                palette.ambient_muted
            };

            let pill = container(icons::icon(shell_tab_icon_svg(tab), 17.0, icon_color))
                .width(Length::Fixed(38.0))
                .height(Length::Fixed(38.0))
                .center_x(Length::Fixed(38.0))
                .center_y(Length::Fixed(38.0))
                .style(move |_| {
                    if is_selected || is_dragging {
                        container::Style {
                            background: Some(Background::Color(palette.card_bg)),
                            border: Border {
                                color: palette.card_border,
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            shadow: palette.pill_shadow,
                            ..Default::default()
                        }
                    } else if is_hovered {
                        container::Style {
                            background: Some(Background::Color(palette.ambient_hover)),
                            border: Border {
                                radius: 12.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    } else {
                        container::Style::default()
                    }
                });

            let interactive = mouse_area(pill)
                .on_press(Message::TabDragStarted(tab))
                .on_release(Message::TabDragReleased)
                .on_enter(if is_any_dragging {
                    Message::TabDraggedOver(tab)
                } else {
                    Message::TabHovered(Some(tab))
                })
                .on_exit(Message::TabHovered(None));

            rail_col = rail_col.push(interactive.boxed());
        }

        // Draggable spacer in the middle when custom titlebar is active
        let spacer: Element<'a, Message> = if self.use_custom_titlebar() {
            mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                .on_press(Message::TitlebarPressed)
                .on_right_press(Message::WindowShowSystemMenu)
                .boxed()
        } else {
            Space::new()
                .width(Length::Fill)
                .height(Length::Fill)
                .boxed()
        };
        rail_col = rail_col.push(spacer);

        let settings_selected = self.active_tab == ViewTab::Settings;
        let settings_color = if settings_selected {
            palette.ambient_active
        } else {
            palette.ambient_muted
        };
        let settings_btn = button(icons::icon(icons::SETTINGS_SVG, 17.0, settings_color))
            .width(Length::Fixed(38.0))
            .height(Length::Fixed(38.0))
            .padding(0)
            .style(rail_icon_style(palette, settings_selected, false))
            .on_press(Message::SelectTab(ViewTab::Settings));

        rail_col = rail_col.push(settings_btn.boxed());
        let _ = theme_cfg;
        rail_col.boxed()
    }

    fn render_library_sidebar_card<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        palette: ShellPalette,
    ) -> Element<'a, Message> {
        let ui_font = self.fonts.ui.font();

        let header = row![
            text(ui_font, "Library")
                .size(ui_font.px(16.0))
                .color(theme_cfg.text),
            Space::new().width(Length::Fill),
            button(icons::icon(icons::PLUS_SVG, 15.0, theme_cfg.text_muted))
                .padding([5, 6])
                .style(subtle_icon_btn_style(theme_cfg))
                .on_press(Message::NewPlaylistClicked),
        ]
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 14.0,
            right: 12.0,
            bottom: 8.0,
            left: 14.0,
        });

        let mut list_col = column![]
            .spacing(4)
            .padding(Padding {
                top: 2.0,
                right: 8.0,
                bottom: 14.0,
                left: 8.0,
            })
            .width(Length::Fill);

        // Queues section
        if !self.queues.summaries.is_empty() {
            list_col = list_col.push(
                container(
                    text(ui_font, "Queues")
                        .size(ui_font.px(11.0))
                        .color(theme_cfg.text_muted),
                )
                .padding(Padding {
                    top: 6.0,
                    right: 6.0,
                    bottom: 4.0,
                    left: 6.0,
                })
                .boxed(),
            );

            for summary in &self.queues.summaries {
                let is_active = self.queues.active == Some(summary.id);
                let queue_id = summary.id;
                let badge = container(icons::icon(
                    if is_active {
                        icons::SPEAKER_PLAYING_SVG
                    } else {
                        icons::QUEUE_SVG
                    },
                    15.0,
                    if is_active {
                        theme_cfg.primary
                    } else {
                        theme_cfg.text_muted
                    },
                ))
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(34.0))
                .center_x(Length::Fixed(34.0))
                .center_y(Length::Fixed(34.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(theme_cfg.surface_hover)),
                    border: Border {
                        radius: 8.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

                let subtitle = if summary.track_count == 1 {
                    "Queue · 1 track".to_string()
                } else {
                    format!("Queue · {} tracks", summary.track_count)
                };

                let item_row = row![
                    badge,
                    column![
                        text(ui_font, &summary.name)
                            .size(ui_font.px(12.5))
                            .color(if is_active {
                                theme_cfg.primary
                            } else {
                                theme_cfg.text
                            }),
                        text(ui_font, subtitle)
                            .size(ui_font.px(10.5))
                            .color(theme_cfg.text_muted),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center);

                list_col = list_col.push(
                    button(item_row)
                        .width(Length::Fill)
                        .padding([6, 6])
                        .style(sidebar_item_btn_style(theme_cfg, is_active))
                        .on_press(Message::OpenSidebarQueue(queue_id))
                        .boxed(),
                );
            }
        }

        // Playlists section
        list_col = list_col.push(
            container(
                text(ui_font, "Playlists")
                    .size(ui_font.px(11.0))
                    .color(theme_cfg.text_muted),
            )
            .padding(Padding {
                top: 10.0,
                right: 6.0,
                bottom: 4.0,
                left: 6.0,
            })
            .boxed(),
        );

        if self.playlists.playlists.is_empty() {
            list_col = list_col.push(
                container(
                    text(ui_font, "No playlists yet")
                        .size(ui_font.px(11.5))
                        .color(theme_cfg.text_muted),
                )
                .padding([6, 8])
                .boxed(),
            );
        } else {
            for pl in &self.playlists.playlists {
                let is_selected = self.active_tab == ViewTab::Playlists
                    && self.playlists.selected_id == Some(pl.id);
                let pl_id = pl.id;

                let thumb: Element<'a, Message> = self
                    .playlists
                    .playlist_covers
                    .get(&pl.id)
                    .and_then(|handles| handles.first())
                    .map(|handle| {
                        container(
                            image(handle.clone())
                                .width(Length::Fixed(34.0))
                                .height(Length::Fixed(34.0))
                                .content_fit(ContentFit::Cover),
                        )
                        .width(Length::Fixed(34.0))
                        .height(Length::Fixed(34.0))
                        .clip(true)
                        .style(move |_| container::Style {
                            border: Border {
                                radius: 8.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                        .boxed()
                    })
                    .unwrap_or_else(|| {
                        container(icons::icon(icons::PLAYLIST_SVG, 15.0, theme_cfg.text_muted))
                            .width(Length::Fixed(34.0))
                            .height(Length::Fixed(34.0))
                            .center_x(Length::Fixed(34.0))
                            .center_y(Length::Fixed(34.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(theme_cfg.surface_hover)),
                                border: Border {
                                    radius: 8.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .boxed()
                    });

                let subtitle = if pl.track_count == 1 {
                    "Playlist · 1 track".to_string()
                } else {
                    format!("Playlist · {} tracks", pl.track_count)
                };

                let item_row = row![
                    thumb,
                    column![
                        text(ui_font, &pl.name)
                            .size(ui_font.px(12.5))
                            .color(if is_selected {
                                theme_cfg.primary
                            } else {
                                theme_cfg.text
                            }),
                        text(ui_font, subtitle)
                            .size(ui_font.px(10.5))
                            .color(theme_cfg.text_muted),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center);

                list_col = list_col.push(
                    button(item_row)
                        .width(Length::Fill)
                        .padding([6, 6])
                        .style(sidebar_item_btn_style(theme_cfg, is_selected))
                        .on_press(Message::OpenSidebarPlaylist(pl_id))
                        .boxed(),
                );
            }
        }

        let body = scrollable(list_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(styles::scrollable_style(theme_cfg));

        container(
            column![header, body]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fixed(SIDEBAR_WIDTH))
        .height(Length::Fill)
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.card_bg)),
            border: Border {
                color: palette.card_border,
                width: 1.0,
                radius: CARD_RADIUS.into(),
            },
            shadow: palette.card_shadow,
            ..Default::default()
        })
        .boxed()
    }

    fn render_center_card<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        palette: ShellPalette,
    ) -> Element<'a, Message> {
        let top_toolbar = self.render_center_toolbar(theme_cfg, palette);

        let main_content = container(self.render_main_view(theme_cfg))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: PLAYER_DOCK_HEIGHT + 22.0,
                left: 0.0,
            })
            .clip(true);

        let base_col = column![top_toolbar, main_content]
            .width(Length::Fill)
            .height(Length::Fill);

        // Floating glass player dock anchored centered at the bottom of the center card
        let floating_player = container(self.render_floating_player_dock(theme_cfg, palette))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 20.0,
                bottom: 12.0,
                left: 20.0,
            });

        let mut layers: Vec<Element<'a, Message>> = vec![base_col.boxed(), floating_player.boxed()];

        // Subtle floating scan progress pill when indexing or generating thumbnails
        if self.is_scanning || self.is_generating_thumbnails {
            let ui_font = self.fonts.ui.font();
            let status_label = if let Some((cur, total)) = self.scan_progress {
                format!("Scanning {cur}/{total}…")
            } else if self.is_scanning {
                "Scanning library…".to_string()
            } else {
                "Generating artwork…".to_string()
            };
            let pill = container(
                container(
                    text(ui_font, status_label)
                        .size(ui_font.px(11.0))
                        .color(theme_cfg.text_muted),
                )
                .padding([4, 12])
                .style(move |_| container::Style {
                    background: Some(Background::Color(palette.pill_bg)),
                    border: Border {
                        color: palette.pill_border,
                        width: 1.0,
                        radius: 14.0.into(),
                    },
                    shadow: palette.pill_shadow,
                    ..Default::default()
                }),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 16.0,
                bottom: PLAYER_DOCK_HEIGHT + 22.0,
                left: 0.0,
            });
            layers.push(pill.boxed());
        }

        container(stack(layers).width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(palette.card_bg)),
                border: Border {
                    color: palette.card_border,
                    width: 1.0,
                    radius: CARD_RADIUS.into(),
                },
                shadow: palette.card_shadow,
                ..Default::default()
            })
            .boxed()
    }

    fn render_center_toolbar<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        palette: ShellPalette,
    ) -> Element<'a, Message> {
        let ui_font = self.fonts.ui.font();

        let sidebar_btn = button(icons::icon(
            SIDEBAR_TOGGLE_SVG,
            15.0,
            if self.show_library_sidebar {
                theme_cfg.primary
            } else {
                theme_cfg.text_muted
            },
        ))
        .padding([6, 8])
        .style(pill_inner_btn_style(theme_cfg, false, palette))
        .on_press(Message::ToggleLibrarySidebar);

        let left_pill = container(
            row![
                sidebar_btn,
                text(ui_font, self.active_tab.label())
                    .size(ui_font.px(12.5))
                    .color(theme_cfg.text),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding(Padding {
                top: 2.0,
                right: 12.0,
                bottom: 2.0,
                left: 4.0,
            }),
        )
        .style(glass_pill_container_style(palette));

        let drag_space: Element<'a, Message> = if self.use_custom_titlebar() {
            mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(34.0)))
                .on_press(Message::TitlebarPressed)
                .on_right_press(Message::WindowShowSystemMenu)
                .boxed()
        } else {
            Space::new()
                .width(Length::Fill)
                .height(Length::Fixed(34.0))
                .boxed()
        };

        let lyrics_active = self.right_drawer == RightDrawerMode::Lyrics;
        let queue_active = self.right_drawer == RightDrawerMode::Queue;

        let lyrics_btn = button(icons::icon(
            LYRICS_QUOTE_SVG,
            15.0,
            if lyrics_active {
                palette.inverted_fg
            } else {
                theme_cfg.text_muted
            },
        ))
        .padding([6, 10])
        .style(pill_inner_btn_style(theme_cfg, lyrics_active, palette))
        .on_press(Message::ToggleRightDrawer(RightDrawerMode::Lyrics));

        let queue_btn = button(icons::icon(
            icons::QUEUE_SVG,
            15.0,
            if queue_active {
                palette.inverted_fg
            } else {
                theme_cfg.text_muted
            },
        ))
        .padding([6, 10])
        .style(pill_inner_btn_style(theme_cfg, queue_active, palette))
        .on_press(Message::ToggleRightDrawer(RightDrawerMode::Queue));

        let right_pill = container(
            row![lyrics_btn, queue_btn]
                .spacing(4)
                .align_y(Alignment::Center)
                .padding([3, 4]),
        )
        .style(glass_pill_container_style(palette));

        let mut bar_row = row![left_pill, drag_space, right_pill]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);

        // If right ambient drawer is closed, keep window controls accessible at top-right
        if self.use_custom_titlebar() && self.right_drawer == RightDrawerMode::None {
            bar_row = bar_row.push(cadence_window::window_controls_row(
                theme_cfg,
                self.is_maximized,
                self.is_window_focused,
                WindowControlMessages {
                    on_minimize: Message::WindowMinimize,
                    on_toggle_maximize: Message::WindowToggleMaximize,
                    on_close: Message::WindowClose,
                },
            ));
        }

        container(bar_row)
            .padding(Padding {
                top: 10.0,
                right: 14.0,
                bottom: 6.0,
                left: 14.0,
            })
            .width(Length::Fill)
            .boxed()
    }

    fn render_floating_player_dock<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        palette: ShellPalette,
    ) -> Element<'a, Message> {
        let ui_font = self.fonts.ui.font();

        // Left: Shuffle, Prev, Play/Pause, Next, Repeat
        let shuffle_btn = button(icons::icon(
            icons::SHUFFLE_SVG,
            13.0,
            if self.is_shuffle {
                theme_cfg.primary
            } else {
                palette.player_muted
            },
        ))
        .padding(6)
        .style(subtle_icon_btn_style(theme_cfg))
        .on_press(Message::ToggleShuffle);

        let prev_btn = button(icons::icon(icons::PREV_SVG, 16.0, palette.player_text))
            .padding(6)
            .style(subtle_icon_btn_style(theme_cfg))
            .on_press(Message::PreviousTrack);

        let play_pause_btn = button(icons::icon(
            if self.is_playing {
                icons::PAUSE_SVG
            } else {
                icons::PLAY_SVG
            },
            18.0,
            palette.player_text,
        ))
        .padding(6)
        .style(subtle_icon_btn_style(theme_cfg))
        .on_press(Message::TogglePlayPause);

        let next_btn = button(icons::icon(icons::NEXT_SVG, 16.0, palette.player_text))
            .padding(6)
            .style(subtle_icon_btn_style(theme_cfg))
            .on_press(Message::NextTrack);

        let repeat_svg = if self.repeat_mode == RepeatMode::One {
            icons::REPEAT_ONE_SVG
        } else {
            icons::REPEAT_SVG
        };
        let repeat_btn = button(icons::icon(
            repeat_svg,
            13.0,
            if self.repeat_mode != RepeatMode::Off {
                theme_cfg.primary
            } else {
                palette.player_muted
            },
        ))
        .padding(6)
        .style(subtle_icon_btn_style(theme_cfg))
        .on_press(Message::ToggleRepeat);

        let transport = row![shuffle_btn, prev_btn, play_pause_btn, next_btn, repeat_btn]
            .spacing(2)
            .align_y(Alignment::Center);

        // Center: Rounded album art + title/artist + compact seek slider
        let cover_widget: Element<'a, Message> = match &self.current_cover {
            Some(handle) => container(
                image(handle.clone())
                    .width(Length::Fixed(38.0))
                    .height(Length::Fixed(38.0))
                    .content_fit(ContentFit::Cover),
            )
            .width(Length::Fixed(38.0))
            .height(Length::Fixed(38.0))
            .clip(true)
            .style(move |_| container::Style {
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .boxed(),
            None => container(icons::icon(
                icons::MUSIC_NOTE_SVG,
                16.0,
                palette.player_muted,
            ))
            .width(Length::Fixed(38.0))
            .height(Length::Fixed(38.0))
            .center_x(Length::Fixed(38.0))
            .center_y(Length::Fixed(38.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(theme_cfg.surface_hover)),
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .boxed(),
        };

        let title_str = self
            .current_track
            .as_ref()
            .map(|t| t.title.as_str())
            .unwrap_or("Melody");
        let subtitle_str = if self.current_track.is_some() && !self.player_bar_subtitle.is_empty() {
            self.player_bar_subtitle.as_str()
        } else {
            "Ready to play"
        };

        let duration_secs = (self.duration_ms as f32 / 1000.0).max(1.0);
        let pos_secs = (self.position_ms as f32 / 1000.0).min(duration_secs);
        let seek = slider(0.0..=duration_secs, pos_secs, Message::Seek)
            .on_release(Message::SeekFinished)
            .step(0.5)
            .height(10.0)
            .width(Length::Fill)
            .style(styles::seek_slider_style(theme_cfg));

        let time_label = if self.duration_ms > 0 {
            format!(
                "{} / {}",
                format_duration(self.position_ms),
                format_duration(self.duration_ms)
            )
        } else {
            String::new()
        };

        let track_meta = column![
            row![
                text(ui_font, title_str)
                    .size(ui_font.px(12.0))
                    .color(palette.player_text),
                Space::new().width(Length::Fill),
                text(ui_font, time_label)
                    .size(ui_font.px(10.0))
                    .color(palette.player_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            text(ui_font, subtitle_str)
                .size(ui_font.px(10.5))
                .color(palette.player_muted),
            seek,
        ]
        .spacing(1)
        .width(Length::Fill);

        let track_section = mouse_area(
            row![cover_widget, track_meta]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .on_right_press(Message::OpenPlayerBarContextMenu);

        // Right: Volume icon + compact slider
        let vol_svg = if self.volume <= 0.001 {
            icons::VOL_MUTE_SVG
        } else if self.volume < 0.5 {
            icons::VOL_LOW_SVG
        } else {
            icons::VOL_HIGH_SVG
        };
        let vol_btn = button(icons::icon(vol_svg, 15.0, palette.player_muted))
            .padding(6)
            .style(subtle_icon_btn_style(theme_cfg))
            .on_press(Message::ToggleMute);

        let vol_slider = slider(0.0..=1.0, self.volume, Message::VolumeChanged)
            .on_release(Message::SaveState)
            .step(0.01)
            .width(Length::Fixed(64.0))
            .height(12.0)
            .style(styles::volume_slider_style(theme_cfg));

        let volume_group = row![vol_btn, vol_slider]
            .spacing(4)
            .align_y(Alignment::Center);

        let dock_row = row![transport, track_section, volume_group]
            .spacing(14)
            .align_y(Alignment::Center)
            .padding([6, 16])
            .width(Length::Fill);

        let reserved_width = SHELL_OUTER_PADDING * 2.0
            + RAIL_WIDTH
            + SHELL_GAP
            + if self.show_library_sidebar {
                SIDEBAR_WIDTH + SHELL_GAP
            } else {
                0.0
            }
            + if self.right_drawer != RightDrawerMode::None {
                RIGHT_DRAWER_WIDTH + SHELL_GAP
            } else {
                0.0
            }
            + 48.0;
        let dock_width =
            (self.window_size.width - reserved_width).clamp(340.0, PLAYER_DOCK_MAX_WIDTH);

        container(dock_row)
            .width(Length::Fixed(dock_width))
            .height(Length::Fixed(PLAYER_DOCK_HEIGHT))
            .center_y(Length::Fixed(PLAYER_DOCK_HEIGHT))
            .style(move |_| container::Style {
                background: Some(Background::Color(palette.player_bg)),
                border: Border {
                    color: palette.pill_border,
                    width: 1.0,
                    radius: PLAYER_DOCK_RADIUS.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(
                        0.0,
                        0.0,
                        0.0,
                        if palette.is_light { 0.14 } else { 0.42 },
                    ),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 24.0,
                },
                ..Default::default()
            })
            .boxed()
    }

    fn render_right_ambient_drawer<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        palette: ShellPalette,
    ) -> Element<'a, Message> {
        let ui_font = self.fonts.ui.font();

        let header_title = match self.right_drawer {
            RightDrawerMode::Lyrics => "Lyrics",
            RightDrawerMode::Queue => "Up Next",
            RightDrawerMode::None => "",
        };

        let drag_space: Element<'a, Message> = if self.use_custom_titlebar() {
            mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(32.0)))
                .on_press(Message::TitlebarPressed)
                .on_right_press(Message::WindowShowSystemMenu)
                .boxed()
        } else {
            Space::new()
                .width(Length::Fill)
                .height(Length::Fixed(32.0))
                .boxed()
        };

        let mut top_row = row![
            text(ui_font, header_title)
                .size(ui_font.px(12.0))
                .color(palette.ambient_muted),
            drag_space,
        ]
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 2.0,
            right: 4.0,
            bottom: 4.0,
            left: 14.0,
        });

        if self.use_custom_titlebar() {
            top_row = top_row.push(cadence_window::window_controls_row(
                theme_cfg,
                self.is_maximized,
                self.is_window_focused,
                WindowControlMessages {
                    on_minimize: Message::WindowMinimize,
                    on_toggle_maximize: Message::WindowToggleMaximize,
                    on_close: Message::WindowClose,
                },
            ));
        }

        let body: Element<'a, Message> = match self.right_drawer {
            RightDrawerMode::Lyrics => self.now_playing.view_ambient_lyrics(
                theme_cfg,
                &self.fonts,
                self.current_track.as_ref(),
                self.position_ms,
                crate::views::now_playing::AmbientLyricsColors {
                    active: palette.ambient_active,
                    text: palette.ambient_text,
                    muted: palette.ambient_muted,
                    hover_bg: palette.ambient_hover,
                },
            ),
            RightDrawerMode::Queue => self.render_ambient_queue_drawer(theme_cfg, palette),
            RightDrawerMode::None => Space::new().boxed(),
        };

        column![top_row, body]
            .width(Length::Fixed(RIGHT_DRAWER_WIDTH))
            .height(Length::Fill)
            .boxed()
    }

    fn render_ambient_queue_drawer<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        palette: ShellPalette,
    ) -> Element<'a, Message> {
        let ui_font = self.fonts.ui.font();
        let Some(queue) = self.queues.active_queue() else {
            return container(column![
                text(ui_font, "Queue is empty")
                    .size(ui_font.px(13.0))
                    .color(palette.ambient_text),
                Space::new().height(4),
                text(ui_font, "Play any song or album to build a queue.")
                    .size(ui_font.px(11.0))
                    .color(palette.ambient_muted),
            ])
            .padding([24, 14])
            .width(Length::Fill)
            .height(Length::Fill)
            .boxed();
        };

        let queue_id = queue.id;
        let current_idx = queue.current_index();
        let start = current_idx.unwrap_or(0).saturating_sub(2);
        let end = (start + RIGHT_DRAWER_QUEUE_LIMIT).min(queue.tracks.len());

        let mut col = column![].spacing(4).padding([8, 10]).width(Length::Fill);

        for (offset, track) in queue.tracks[start..end].iter().enumerate() {
            let idx = start + offset;
            let is_current = current_idx == Some(idx);

            let item_row = row![
                column![
                    text(ui_font, track.title.as_str())
                        .size(ui_font.px(12.5))
                        .color(if is_current {
                            palette.ambient_active
                        } else {
                            palette.ambient_text
                        }),
                    text(ui_font, track.artist.as_ref())
                        .size(ui_font.px(10.5))
                        .color(palette.ambient_muted),
                ]
                .spacing(1)
                .width(Length::Fill),
                text(ui_font, track.duration_label.as_str())
                    .size(ui_font.px(10.5))
                    .color(palette.ambient_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            col = col.push(
                button(item_row)
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(move |_, status| {
                        let bg = match status {
                            iced::widget::button::Status::Hovered => Some(palette.ambient_hover),
                            iced::widget::button::Status::Pressed => Some(with_alpha(
                                palette.ambient_hover,
                                (palette.ambient_hover.a * 1.6).clamp(0.0, 1.0),
                            )),
                            _ if is_current => Some(with_alpha(palette.ambient_hover, 0.7)),
                            _ => None,
                        };
                        iced::widget::button::Style {
                            background: bg.map(Background::Color),
                            border: Border {
                                radius: 10.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::QueueClicked {
                        queue_id,
                        index: idx,
                    })
                    .boxed(),
            );
        }

        if end < queue.tracks.len() {
            let remaining = queue.tracks.len() - end;
            col = col.push(
                container(
                    text(ui_font, format!("+ {remaining} more in queue"))
                        .size(ui_font.px(11.0))
                        .color(palette.ambient_muted),
                )
                .padding([8, 8])
                .boxed(),
            );
        }

        scrollable(col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(styles::scrollable_style(theme_cfg))
            .boxed()
    }
}

fn shell_tab_icon_svg(tab: ViewTab) -> &'static str {
    match tab {
        ViewTab::Tracks => icons::MUSIC_NOTE_SVG,
        ViewTab::Lyrics => icons::SPEAKER_PLAYING_SVG,
        ViewTab::Albums => icons::ALBUM_SVG,
        ViewTab::Artists => icons::USER_AVATAR_SVG,
        ViewTab::Playlists => icons::PLAYLIST_SVG,
        ViewTab::Settings => icons::SETTINGS_SVG,
    }
}

fn glass_pill_container_style(palette: ShellPalette) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(palette.pill_bg)),
        border: Border {
            color: palette.pill_border,
            width: 1.0,
            radius: PILL_RADIUS.into(),
        },
        shadow: palette.pill_shadow,
        ..Default::default()
    }
}

fn rail_icon_style(
    palette: ShellPalette,
    is_selected: bool,
    _is_hovered: bool,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_, status| {
        if is_selected {
            return iced::widget::button::Style {
                background: Some(Background::Color(palette.card_bg)),
                border: Border {
                    color: palette.card_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                shadow: palette.pill_shadow,
                ..Default::default()
            };
        }
        let bg = match status {
            iced::widget::button::Status::Hovered => Some(palette.ambient_hover),
            iced::widget::button::Status::Pressed => Some(with_alpha(
                palette.ambient_hover,
                (palette.ambient_hover.a * 1.6).clamp(0.0, 1.0),
            )),
            _ => None,
        };
        iced::widget::button::Style {
            background: bg.map(Background::Color),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

fn pill_inner_btn_style(
    theme_cfg: &ThemeConfig,
    is_active: bool,
    palette: ShellPalette,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    let hover = theme_cfg.surface_hover;
    move |_, status| {
        if is_active {
            return iced::widget::button::Style {
                background: Some(Background::Color(palette.inverted_bg)),
                border: Border {
                    radius: 16.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            };
        }
        let bg = match status {
            iced::widget::button::Status::Hovered => Some(hover),
            iced::widget::button::Status::Pressed => Some(with_alpha(hover, 0.8)),
            _ => None,
        };
        iced::widget::button::Style {
            background: bg.map(Background::Color),
            border: Border {
                radius: 16.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

fn subtle_icon_btn_style(
    theme_cfg: &ThemeConfig,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    let hover = theme_cfg.surface_hover;
    move |_, status| {
        let bg = match status {
            iced::widget::button::Status::Hovered => Some(hover),
            iced::widget::button::Status::Pressed => Some(with_alpha(hover, 0.75)),
            _ => None,
        };
        iced::widget::button::Style {
            background: bg.map(Background::Color),
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

fn sidebar_item_btn_style(
    theme_cfg: &ThemeConfig,
    is_active: bool,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    let hover = theme_cfg.surface_hover;
    move |_, status| {
        let bg = match status {
            iced::widget::button::Status::Hovered => Some(hover),
            iced::widget::button::Status::Pressed => Some(with_alpha(hover, 0.85)),
            _ if is_active => Some(with_alpha(hover, 0.75)),
            _ => None,
        };
        iced::widget::button::Style {
            background: bg.map(Background::Color),
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}
