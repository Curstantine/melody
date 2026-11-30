use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{Space, Widget, column, row};
use iced::{Alignment, Color, Element, Length, Point, Task};

use cadence_component::{
    MenuEntry, button, icons, modal, render_context_menu, styles, truncate_label,
};
use cadence_definitions::SortDirection;
use cadence_theme::ThemeConfig;

use config::{PlaylistSection, ViewTab};
use model::{AlbumSummary, ArtistSummary, PlaylistSummary, SortField, TrackFilter, TrackRow};
use playback_queue::DEFAULT_QUEUE_NAME;

use crate::message::{Message, PlaylistOpenIntent};

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackMenuContext {
    Library,
    Playlist { playlist_id: i64, index: usize },
    Queue { queue_id: u64, index: usize },
    PlayerBar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMenuSubmenu {
    Playlists,
}

#[derive(Clone, Debug)]
pub struct ContextMenuState {
    pub position: Point,
    pub target: ContextMenuTarget,
    pub submenu: Option<ContextMenuSubmenu>,
}

#[derive(Clone, Debug)]
pub enum ContextMenuTarget {
    Track {
        track: TrackRow,
        context: TrackMenuContext,
    },
    Album(AlbumSummary),
    Artist(ArtistSummary),
    Playlist(PlaylistSummary),
    Queue {
        id: u64,
        name: String,
    },
}

#[derive(Clone, Debug)]
pub enum ContextMenuAction {
    Close,
    ToggleSubmenu(Option<ContextMenuSubmenu>),
    // Track actions
    PlayTrack(i64),
    PlayPlaylistItem {
        playlist_id: i64,
        index: usize,
    },
    PlayNextTrack(TrackRow),
    AddTrackToQueue(TrackRow),
    GoToAlbum(Arc<str>),
    GoToArtist(Arc<str>),
    RemoveFromPlaylist {
        playlist_id: i64,
        index: usize,
    },
    RemoveFromQueue {
        queue_id: u64,
        index: usize,
    },
    RevealInFileManager(String),
    // Album actions
    PlayAlbum {
        album: Arc<str>,
        shuffle: bool,
    },
    PlayNextAlbum(AlbumSummary),
    AddAlbumToQueue(AlbumSummary),
    // Artist actions
    PlayArtist {
        artist: Arc<str>,
        shuffle: bool,
    },
    PlayNextArtist(ArtistSummary),
    AddArtistToQueue(ArtistSummary),
    // Playlist actions
    PlayPlaylist(i64),
    PlayNextPlaylist(i64),
    AddPlaylistToQueue(i64),
    RenamePlaylist(i64),
    DeletePlaylist(i64),
    // Queue actions
    PlayQueue(u64),
    DeleteQueue(u64),
    // Submenu actions
    NewPlaylistWithTrack(TrackRow),
    NewPlaylistWithAlbum(AlbumSummary),
    NewPlaylistWithArtist(ArtistSummary),
    AddTrackToPlaylist {
        track: TrackRow,
        playlist_id: i64,
    },
    AddAlbumToPlaylist {
        album: AlbumSummary,
        playlist_id: i64,
    },
    AddArtistToPlaylist {
        artist: ArtistSummary,
        playlist_id: i64,
    },
}

impl App {
    pub(super) fn handle_context_menu_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenTrackContextMenu { track_id, context } => {
                let position = self.cursor_position();
                if let Some(track) = self.find_track_row(track_id) {
                    self.context_menu = Some(ContextMenuState {
                        position,
                        target: ContextMenuTarget::Track { track, context },
                        submenu: None,
                    });
                    Task::none()
                } else {
                    let db = self.db.clone();
                    Task::perform(
                        async move {
                            db.get_track_rows_by_ids(&[track_id])
                                .await
                                .ok()
                                .and_then(|mut r| r.remove(&track_id))
                        },
                        move |maybe_track| {
                            if let Some(track) = maybe_track {
                                Message::TrackContextMenuReady {
                                    track,
                                    context,
                                    position,
                                }
                            } else {
                                Message::ContextMenu(ContextMenuAction::Close)
                            }
                        },
                    )
                }
            }

            Message::TrackContextMenuReady {
                track,
                context,
                position,
            } => {
                self.context_menu = Some(ContextMenuState {
                    position,
                    target: ContextMenuTarget::Track { track, context },
                    submenu: None,
                });
                Task::none()
            }

            Message::OpenAlbumContextMenu(idx) => {
                if let Some(album) = self.albums.albums.get(idx).cloned() {
                    let position = self.cursor_position();
                    self.context_menu = Some(ContextMenuState {
                        position,
                        target: ContextMenuTarget::Album(album),
                        submenu: None,
                    });
                }
                Task::none()
            }

            Message::OpenArtistContextMenu(idx) => {
                if let Some(artist) = self.artists.artists.get(idx).cloned() {
                    let position = self.cursor_position();
                    self.context_menu = Some(ContextMenuState {
                        position,
                        target: ContextMenuTarget::Artist(artist),
                        submenu: None,
                    });
                }
                Task::none()
            }

            Message::OpenPlaylistContextMenu(playlist) => {
                let position = self.cursor_position();
                self.context_menu = Some(ContextMenuState {
                    position,
                    target: ContextMenuTarget::Playlist(playlist),
                    submenu: None,
                });
                Task::none()
            }

            Message::OpenQueueContextMenu { id, name } => {
                let position = self.cursor_position();
                self.context_menu = Some(ContextMenuState {
                    position,
                    target: ContextMenuTarget::Queue { id, name },
                    submenu: None,
                });
                Task::none()
            }

            Message::OpenPlayerBarContextMenu => {
                if let Some(ref track) = self.current_track {
                    let track_row = TrackRow::from(track);
                    let position = self.cursor_position();
                    self.context_menu = Some(ContextMenuState {
                        position,
                        target: ContextMenuTarget::Track {
                            track: track_row,
                            context: TrackMenuContext::PlayerBar,
                        },
                        submenu: None,
                    });
                }
                Task::none()
            }

            Message::ContextMenu(action) => self.handle_context_menu(action),

            Message::QueuePlayTracksNext(tracks) => {
                if !tracks.is_empty() {
                    if self.queues.active.is_none() {
                        self.queues.create(DEFAULT_QUEUE_NAME);
                    }
                    if let Some(queue) = self.queues.active_queue_mut() {
                        queue.insert_many_next(tracks);
                    }
                    self.queues.touch_active_summary();
                    return self.persist_active_queue_task();
                }
                Task::none()
            }

            Message::QueueAddTracks(tracks) => {
                if !tracks.is_empty() {
                    if self.queues.active.is_none() {
                        self.queues.create(DEFAULT_QUEUE_NAME);
                    }
                    if let Some(queue) = self.queues.active_queue_mut() {
                        queue.append_many(tracks);
                    }
                    self.queues.touch_active_summary();
                    return self.persist_active_queue_task();
                }
                Task::none()
            }

            Message::NewPlaylistWithTracks(tracks) => {
                self.active_tab = ViewTab::Playlists;
                self.playlists.section = PlaylistSection::Playlists;
                self.playlists.creating = true;
                self.playlists.new_name_input.clear();
                self.pending_playlist_tracks = tracks;
                Task::none()
            }

            Message::ConfirmDuplicatePrompt => {
                if let Some(prompt) = self.duplicate_prompt.take() {
                    match prompt.target {
                        DuplicateTarget::Playlist {
                            track, playlist_id, ..
                        } => self.execute_add_track_to_playlist(track, playlist_id),
                        DuplicateTarget::Queue { track } => self.execute_add_track_to_queue(track),
                    }
                } else {
                    Task::none()
                }
            }

            Message::CancelDuplicatePrompt => {
                self.duplicate_prompt = None;
                Task::none()
            }

            Message::EscapePressed => {
                if self.duplicate_prompt.is_some() {
                    self.duplicate_prompt = None;
                } else if self.context_menu.is_some() {
                    self.context_menu = None;
                }
                Task::none()
            }

            _ => unreachable!("routed in App::update"),
        }
    }

    pub(super) fn handle_context_menu(&mut self, action: ContextMenuAction) -> Task<Message> {
        if let ContextMenuAction::ToggleSubmenu(sub) = action {
            if let Some(ref mut menu) = self.context_menu {
                menu.submenu = sub;
            }
            return Task::none();
        }

        self.context_menu = None;

        match action {
            ContextMenuAction::Close => Task::none(),
            ContextMenuAction::ToggleSubmenu(_) => unreachable!(),

            // Track actions
            ContextMenuAction::PlayTrack(id) => self.start_library_playback(id),
            ContextMenuAction::PlayPlaylistItem { playlist_id, index } => {
                self.update(Message::PlayPlaylistItem(playlist_id, index))
            }
            ContextMenuAction::PlayNextTrack(track) => {
                if self.queues.active.is_none() {
                    self.queues.create(DEFAULT_QUEUE_NAME);
                }
                if let Some(queue) = self.queues.active_queue_mut() {
                    queue.insert_next(track);
                }
                self.queues.touch_active_summary();
                self.persist_active_queue_task()
            }
            ContextMenuAction::AddTrackToQueue(track) => {
                if self.queue_contains_track(&track) {
                    self.duplicate_prompt = Some(DuplicatePromptState {
                        target: DuplicateTarget::Queue { track },
                    });
                    Task::none()
                } else {
                    self.execute_add_track_to_queue(track)
                }
            }
            ContextMenuAction::GoToAlbum(album) => self.update(Message::SelectAlbum(album)),
            ContextMenuAction::GoToArtist(artist) => self.update(Message::SelectArtist(artist)),
            ContextMenuAction::RemoveFromPlaylist { playlist_id, index } => {
                self.update(Message::PlaylistRemoveTrack { playlist_id, index })
            }
            ContextMenuAction::RemoveFromQueue { queue_id, index } => {
                self.update(Message::QueueRemoveTrack { queue_id, index })
            }
            ContextMenuAction::RevealInFileManager(path) => {
                if let Err(err) = path::reveal_in_file_manager(std::path::Path::new(&path)) {
                    tracing::warn!(%path, %err, "Failed to reveal file in file manager");
                }
                Task::none()
            }

            // Album actions
            ContextMenuAction::PlayAlbum { album, shuffle } => self.update(Message::PlayScope {
                filter: TrackFilter::album(album.as_ref()),
                name: album,
                shuffle,
            }),
            ContextMenuAction::PlayNextAlbum(album) => {
                let db = self.db.clone();
                let filter = TrackFilter::album(album.album.as_ref());
                Task::perform(
                    async move {
                        db.get_all_track_rows_filtered(
                            Some(&filter),
                            SortField::TrackNum,
                            SortDirection::Ascending,
                        )
                        .await
                        .unwrap_or_default()
                    },
                    Message::QueuePlayTracksNext,
                )
            }
            ContextMenuAction::AddAlbumToQueue(album) => {
                let db = self.db.clone();
                let filter = TrackFilter::album(album.album.as_ref());
                Task::perform(
                    async move {
                        db.get_all_track_rows_filtered(
                            Some(&filter),
                            SortField::TrackNum,
                            SortDirection::Ascending,
                        )
                        .await
                        .unwrap_or_default()
                    },
                    Message::QueueAddTracks,
                )
            }

            // Artist actions
            ContextMenuAction::PlayArtist { artist, shuffle } => self.update(Message::PlayScope {
                filter: TrackFilter::artist(artist.as_ref()),
                name: artist,
                shuffle,
            }),
            ContextMenuAction::PlayNextArtist(artist) => {
                let db = self.db.clone();
                let filter = TrackFilter::artist(artist.artist.as_ref());
                Task::perform(
                    async move {
                        db.get_all_track_rows_filtered(
                            Some(&filter),
                            SortField::TrackNum,
                            SortDirection::Ascending,
                        )
                        .await
                        .unwrap_or_default()
                    },
                    Message::QueuePlayTracksNext,
                )
            }
            ContextMenuAction::AddArtistToQueue(artist) => {
                let db = self.db.clone();
                let filter = TrackFilter::artist(artist.artist.as_ref());
                Task::perform(
                    async move {
                        db.get_all_track_rows_filtered(
                            Some(&filter),
                            SortField::TrackNum,
                            SortDirection::Ascending,
                        )
                        .await
                        .unwrap_or_default()
                    },
                    Message::QueueAddTracks,
                )
            }

            // Playlist actions
            ContextMenuAction::PlayPlaylist(id) => self.update(Message::PlayPlaylist(id)),
            ContextMenuAction::PlayNextPlaylist(id) => self.update(Message::PlaylistPlayNext(id)),
            ContextMenuAction::AddPlaylistToQueue(id) => self.update(Message::PlaylistToQueue(id)),
            ContextMenuAction::RenamePlaylist(id) => self.update(Message::RenamePlaylist(id)),
            ContextMenuAction::DeletePlaylist(id) => self.update(Message::DeletePlaylist(id)),

            // Queue actions
            ContextMenuAction::PlayQueue(id) => self.update(Message::QueueSelect(id)),
            ContextMenuAction::DeleteQueue(id) => self.update(Message::QueueDelete(id)),

            // Submenu actions
            ContextMenuAction::NewPlaylistWithTrack(track) => {
                self.update(Message::NewPlaylistWithTracks(vec![track]))
            }
            ContextMenuAction::NewPlaylistWithAlbum(album) => {
                let db = self.db.clone();
                let filter = TrackFilter::album(album.album.as_ref());
                Task::perform(
                    async move {
                        db.get_all_track_rows_filtered(
                            Some(&filter),
                            SortField::TrackNum,
                            SortDirection::Ascending,
                        )
                        .await
                        .unwrap_or_default()
                    },
                    Message::NewPlaylistWithTracks,
                )
            }
            ContextMenuAction::NewPlaylistWithArtist(artist) => {
                let db = self.db.clone();
                let filter = TrackFilter::artist(artist.artist.as_ref());
                Task::perform(
                    async move {
                        db.get_all_track_rows_filtered(
                            Some(&filter),
                            SortField::TrackNum,
                            SortDirection::Ascending,
                        )
                        .await
                        .unwrap_or_default()
                    },
                    Message::NewPlaylistWithTracks,
                )
            }
            ContextMenuAction::AddTrackToPlaylist { track, playlist_id } => {
                if self.playlist_contains_track(playlist_id, &track) {
                    let playlist_name = self
                        .playlist_by_id(playlist_id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "Playlist".to_string());
                    self.duplicate_prompt = Some(DuplicatePromptState {
                        target: DuplicateTarget::Playlist {
                            track,
                            playlist_id,
                            playlist_name,
                        },
                    });
                    Task::none()
                } else {
                    self.execute_add_track_to_playlist(track, playlist_id)
                }
            }
            ContextMenuAction::AddAlbumToPlaylist { album, playlist_id } => {
                let playlist = self.playlist_by_id(playlist_id);
                if let Some(p) = playlist {
                    let path = PathBuf::from(&p.file_path);
                    let file_path = p.file_path.clone();
                    let name = p.name.clone();
                    let db = self.db.clone();
                    let filter = TrackFilter::album(album.album.as_ref());
                    let is_open = self.playlists.selected_id == Some(playlist_id);
                    let reload_detail = if is_open {
                        self.resolve_playlist_intent(playlist_id, PlaylistOpenIntent::View)
                    } else {
                        Task::none()
                    };

                    let save_task = Task::perform(
                        async move {
                            let tracks = db
                                .get_all_track_rows_filtered(
                                    Some(&filter),
                                    SortField::TrackNum,
                                    SortDirection::Ascending,
                                )
                                .await
                                .unwrap_or_default();

                            let wrote = tokio::task::spawn_blocking(move || {
                                playlist::append_tracks_to_m3u(&path, &tracks)
                            })
                            .await
                            .ok()
                            .and_then(|r| r.ok());

                            if let Some(count) = wrote {
                                let _ = db.upsert_playlist_file(&file_path, &name, count).await;
                            }
                            db.get_playlists().await.unwrap_or_default()
                        },
                        Message::PlaylistsLoaded,
                    );
                    Task::batch([save_task, reload_detail])
                } else {
                    Task::none()
                }
            }
            ContextMenuAction::AddArtistToPlaylist {
                artist,
                playlist_id,
            } => {
                let playlist = self.playlist_by_id(playlist_id);
                if let Some(p) = playlist {
                    let path = PathBuf::from(&p.file_path);
                    let file_path = p.file_path.clone();
                    let name = p.name.clone();
                    let db = self.db.clone();
                    let filter = TrackFilter::artist(artist.artist.as_ref());
                    let is_open = self.playlists.selected_id == Some(playlist_id);
                    let reload_detail = if is_open {
                        self.resolve_playlist_intent(playlist_id, PlaylistOpenIntent::View)
                    } else {
                        Task::none()
                    };

                    let save_task = Task::perform(
                        async move {
                            let tracks = db
                                .get_all_track_rows_filtered(
                                    Some(&filter),
                                    SortField::TrackNum,
                                    SortDirection::Ascending,
                                )
                                .await
                                .unwrap_or_default();

                            let wrote = tokio::task::spawn_blocking(move || {
                                playlist::append_tracks_to_m3u(&path, &tracks)
                            })
                            .await
                            .ok()
                            .and_then(|r| r.ok());

                            if let Some(count) = wrote {
                                let _ = db.upsert_playlist_file(&file_path, &name, count).await;
                            }
                            db.get_playlists().await.unwrap_or_default()
                        },
                        Message::PlaylistsLoaded,
                    );
                    Task::batch([save_task, reload_detail])
                } else {
                    Task::none()
                }
            }
        }
    }

    pub(super) fn render_context_menu<'a>(
        &'a self,
        menu: &'a ContextMenuState,
        theme_cfg: &'a ThemeConfig,
    ) -> Element<'a, Message> {
        let entries = build_context_menu_entries(menu, &self.playlists.playlists);
        render_context_menu(
            menu.position,
            entries,
            theme_cfg,
            self.fonts.ui.font(),
            self.window_size,
            Message::ContextMenu(ContextMenuAction::Close),
        )
    }

    pub(super) fn render_duplicate_prompt<'a>(
        &'a self,
        prompt: &'a DuplicatePromptState,
        theme_cfg: &'a ThemeConfig,
    ) -> Element<'a, Message> {
        let (header, message_text) = match &prompt.target {
            DuplicateTarget::Playlist {
                track,
                playlist_name,
                ..
            } => (
                "Track Already in Playlist",
                format!(
                    "\"{}\" by {} is already in playlist \"{}\". Do you want to add it again?",
                    track.title,
                    track.display_artist(),
                    playlist_name
                ),
            ),
            DuplicateTarget::Queue { track } => (
                "Track Already in Queue",
                format!(
                    "\"{}\" by {} is already in the playback queue. Do you want to add it again?",
                    track.title,
                    track.display_artist()
                ),
            ),
        };

        let font = self.fonts.ui.font();
        let dialog_content = column![
            row![
                icons::icon(icons::DISC_SVG, 16.0, theme_cfg.primary),
                Space::new().width(8),
                cadence_component::text(font, header)
                    .size(font.px(14.0))
                    .color(theme_cfg.text),
            ]
            .align_y(Alignment::Center),
            Space::new().height(12),
            cadence_component::text(font, message_text)
                .size(font.px(12.0))
                .color(theme_cfg.text_muted),
            Space::new().height(20),
            row![
                Space::new().width(Length::Fill),
                button(
                    cadence_component::text(font, "Cancel")
                        .size(font.px(12.0))
                        .color(theme_cfg.text_muted)
                )
                .padding([6, 14])
                .style(styles::ghost_button(theme_cfg, false))
                .on_press(Message::CancelDuplicatePrompt),
                Space::new().width(8),
                button(
                    cadence_component::text(font, "Add anyway")
                        .size(font.px(12.0))
                        .color(Color::WHITE)
                )
                .padding([6, 14])
                .style(styles::primary_button(theme_cfg))
                .on_press(Message::ConfirmDuplicatePrompt),
            ]
            .align_y(Alignment::Center),
        ]
        .width(Length::Fill);

        modal(
            theme_cfg,
            dialog_content.boxed(),
            380.0,
            Message::CancelDuplicatePrompt,
        )
    }
}

fn build_playlists_submenu<'a>(
    target: &'a ContextMenuTarget,
    playlists: &'a [PlaylistSummary],
) -> Vec<MenuEntry<'a, Message>> {
    let mut sub_entries = vec![MenuEntry::header("Playlists"), MenuEntry::separator()];

    let new_playlist_action = match target {
        ContextMenuTarget::Track { track, .. } => {
            ContextMenuAction::NewPlaylistWithTrack(track.clone())
        }
        ContextMenuTarget::Album(album) => ContextMenuAction::NewPlaylistWithAlbum(album.clone()),
        ContextMenuTarget::Artist(artist) => {
            ContextMenuAction::NewPlaylistWithArtist(artist.clone())
        }
        _ => ContextMenuAction::Close,
    };

    sub_entries.push(MenuEntry::item(
        icons::PLUS_SVG,
        "New playlist...",
        Message::ContextMenu(new_playlist_action),
    ));
    sub_entries.push(MenuEntry::separator());

    if playlists.is_empty() {
        sub_entries.push(MenuEntry::muted_note("No playlists yet"));
    } else {
        for p in playlists {
            let action = match target {
                ContextMenuTarget::Track { track, .. } => ContextMenuAction::AddTrackToPlaylist {
                    track: track.clone(),
                    playlist_id: p.id,
                },
                ContextMenuTarget::Album(album) => ContextMenuAction::AddAlbumToPlaylist {
                    album: album.clone(),
                    playlist_id: p.id,
                },
                ContextMenuTarget::Artist(artist) => ContextMenuAction::AddArtistToPlaylist {
                    artist: artist.clone(),
                    playlist_id: p.id,
                },
                _ => ContextMenuAction::Close,
            };

            sub_entries.push(MenuEntry::item(
                icons::PLAYLIST_SVG,
                format!("{} ({})", truncate_label(&p.name, 14), p.track_count),
                Message::ContextMenu(action),
            ));
        }
    }

    sub_entries
}

fn build_context_menu_entries<'a>(
    menu: &'a ContextMenuState,
    playlists: &'a [PlaylistSummary],
) -> Vec<MenuEntry<'a, Message>> {
    let mut entries = Vec::new();
    let submenu_open = menu.submenu == Some(ContextMenuSubmenu::Playlists);
    let submenu_toggle = Message::ContextMenu(if submenu_open {
        ContextMenuAction::ToggleSubmenu(None)
    } else {
        ContextMenuAction::ToggleSubmenu(Some(ContextMenuSubmenu::Playlists))
    });

    match &menu.target {
        ContextMenuTarget::Track { track, context } => {
            entries.push(MenuEntry::header(track.title.as_str()));
            entries.push(MenuEntry::separator());

            let play_action = match context {
                TrackMenuContext::Playlist { playlist_id, index } => {
                    ContextMenuAction::PlayPlaylistItem {
                        playlist_id: *playlist_id,
                        index: *index,
                    }
                }
                _ => ContextMenuAction::PlayTrack(track.id),
            };
            entries.push(MenuEntry::item(
                icons::PLAY_SVG,
                "Play",
                Message::ContextMenu(play_action),
            ));
            entries.push(MenuEntry::item(
                icons::NEXT_SVG,
                "Play next",
                Message::ContextMenu(ContextMenuAction::PlayNextTrack(track.clone())),
            ));
            entries.push(MenuEntry::item(
                icons::QUEUE_SVG,
                "Add to queue",
                Message::ContextMenu(ContextMenuAction::AddTrackToQueue(track.clone())),
            ));
            entries.push(MenuEntry::submenu(
                icons::PLAYLIST_SVG,
                "Add to playlist",
                submenu_open,
                submenu_toggle,
                build_playlists_submenu(&menu.target, playlists),
            ));

            if !track.album.is_empty() || !track.artist.is_empty() {
                entries.push(MenuEntry::separator());
            }
            if !track.album.is_empty() {
                entries.push(MenuEntry::item(
                    icons::ALBUM_SVG,
                    format!("Go to album \"{}\"", truncate_label(&track.album, 14)),
                    Message::ContextMenu(ContextMenuAction::GoToAlbum(track.album.clone())),
                ));
            }
            if !track.artist.is_empty() {
                entries.push(MenuEntry::item(
                    icons::USER_AVATAR_SVG,
                    format!("Go to artist \"{}\"", truncate_label(&track.artist, 14)),
                    Message::ContextMenu(ContextMenuAction::GoToArtist(track.artist.clone())),
                ));
            }

            if !track.file_path.is_empty() {
                entries.push(MenuEntry::separator());
                entries.push(MenuEntry::item(
                    icons::FOLDER_SVG,
                    "Reveal in file manager",
                    Message::ContextMenu(ContextMenuAction::RevealInFileManager(
                        track.file_path.to_string(),
                    )),
                ));
            }

            match context {
                TrackMenuContext::Playlist { playlist_id, index } => {
                    entries.push(MenuEntry::separator());
                    entries.push(MenuEntry::danger_item(
                        icons::TRASH_SVG,
                        "Remove from playlist",
                        Message::ContextMenu(ContextMenuAction::RemoveFromPlaylist {
                            playlist_id: *playlist_id,
                            index: *index,
                        }),
                    ));
                }
                TrackMenuContext::Queue { queue_id, index } => {
                    entries.push(MenuEntry::separator());
                    entries.push(MenuEntry::danger_item(
                        icons::TRASH_SVG,
                        "Remove from queue",
                        Message::ContextMenu(ContextMenuAction::RemoveFromQueue {
                            queue_id: *queue_id,
                            index: *index,
                        }),
                    ));
                }
                _ => {}
            }
        }
        ContextMenuTarget::Album(album) => {
            entries.push(MenuEntry::header(album.album.as_ref()));
            entries.push(MenuEntry::separator());
            entries.push(MenuEntry::item(
                icons::PLAY_SVG,
                "Play album",
                Message::ContextMenu(ContextMenuAction::PlayAlbum {
                    album: album.album.clone(),
                    shuffle: false,
                }),
            ));
            entries.push(MenuEntry::item(
                icons::SHUFFLE_SVG,
                "Shuffle album",
                Message::ContextMenu(ContextMenuAction::PlayAlbum {
                    album: album.album.clone(),
                    shuffle: true,
                }),
            ));
            entries.push(MenuEntry::item(
                icons::NEXT_SVG,
                "Play next",
                Message::ContextMenu(ContextMenuAction::PlayNextAlbum(album.clone())),
            ));
            entries.push(MenuEntry::item(
                icons::QUEUE_SVG,
                "Add album to queue",
                Message::ContextMenu(ContextMenuAction::AddAlbumToQueue(album.clone())),
            ));
            entries.push(MenuEntry::submenu(
                icons::PLAYLIST_SVG,
                "Add to playlist",
                submenu_open,
                submenu_toggle,
                build_playlists_submenu(&menu.target, playlists),
            ));
            if !album.artist.is_empty() {
                entries.push(MenuEntry::separator());
                entries.push(MenuEntry::item(
                    icons::USER_AVATAR_SVG,
                    format!("Go to artist \"{}\"", truncate_label(&album.artist, 14)),
                    Message::ContextMenu(ContextMenuAction::GoToArtist(album.artist.clone())),
                ));
            }
        }
        ContextMenuTarget::Artist(artist) => {
            entries.push(MenuEntry::header(artist.artist.as_ref()));
            entries.push(MenuEntry::separator());
            entries.push(MenuEntry::item(
                icons::PLAY_SVG,
                "Play artist",
                Message::ContextMenu(ContextMenuAction::PlayArtist {
                    artist: artist.artist.clone(),
                    shuffle: false,
                }),
            ));
            entries.push(MenuEntry::item(
                icons::SHUFFLE_SVG,
                "Shuffle artist",
                Message::ContextMenu(ContextMenuAction::PlayArtist {
                    artist: artist.artist.clone(),
                    shuffle: true,
                }),
            ));
            entries.push(MenuEntry::item(
                icons::NEXT_SVG,
                "Play next",
                Message::ContextMenu(ContextMenuAction::PlayNextArtist(artist.clone())),
            ));
            entries.push(MenuEntry::item(
                icons::QUEUE_SVG,
                "Add artist to queue",
                Message::ContextMenu(ContextMenuAction::AddArtistToQueue(artist.clone())),
            ));
            entries.push(MenuEntry::submenu(
                icons::PLAYLIST_SVG,
                "Add to playlist",
                submenu_open,
                submenu_toggle,
                build_playlists_submenu(&menu.target, playlists),
            ));
        }
        ContextMenuTarget::Playlist(playlist) => {
            entries.push(MenuEntry::header(playlist.name.as_str()));
            entries.push(MenuEntry::separator());
            entries.push(MenuEntry::item(
                icons::PLAY_SVG,
                "Play playlist",
                Message::ContextMenu(ContextMenuAction::PlayPlaylist(playlist.id)),
            ));
            entries.push(MenuEntry::item(
                icons::NEXT_SVG,
                "Play next",
                Message::ContextMenu(ContextMenuAction::PlayNextPlaylist(playlist.id)),
            ));
            entries.push(MenuEntry::item(
                icons::QUEUE_SVG,
                "Add to queue",
                Message::ContextMenu(ContextMenuAction::AddPlaylistToQueue(playlist.id)),
            ));
            entries.push(MenuEntry::separator());
            entries.push(MenuEntry::item(
                icons::SETTINGS_SVG,
                "Rename playlist",
                Message::ContextMenu(ContextMenuAction::RenamePlaylist(playlist.id)),
            ));
            entries.push(MenuEntry::danger_item(
                icons::TRASH_SVG,
                "Delete playlist",
                Message::ContextMenu(ContextMenuAction::DeletePlaylist(playlist.id)),
            ));
        }
        ContextMenuTarget::Queue { id, name } => {
            entries.push(MenuEntry::header(name.as_str()));
            entries.push(MenuEntry::separator());
            entries.push(MenuEntry::item(
                icons::PLAY_SVG,
                "Play queue",
                Message::ContextMenu(ContextMenuAction::PlayQueue(*id)),
            ));
            entries.push(MenuEntry::separator());
            entries.push(MenuEntry::danger_item(
                icons::TRASH_SVG,
                "Delete queue",
                Message::ContextMenu(ContextMenuAction::DeleteQueue(*id)),
            ));
        }
    }

    entries
}
