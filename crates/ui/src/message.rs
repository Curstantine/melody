use std::{path::PathBuf, sync::Arc};

use cadence_definitions::{RepeatMode, ViewMode};

use config::{PlaylistSection, RightDrawerMode, SettingsTab, ViewTab};
use db::ScanSummary;
use metadata::AudioTechnicalInfo;
use model::{
    AlbumSortField, AlbumSummary, ArtistSortField, ArtistSummary, PlaylistSortField,
    PlaylistSummary, SortField, Track, TrackFilter, TrackRow,
};
use playlist::PlaylistResolution;
use thumbnail::{BackdropTone, CacheStats};

use crate::app::context_menu::{ContextMenuAction, TrackMenuContext};

/// What a resolved playlist should be used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistOpenIntent {
    View,
    Play { start_index: usize },
    AddToQueue,
    PlayNext,
}

#[derive(Clone)]
pub enum Message {
    // Playback Controls
    PlayTrack(i64),
    TogglePlayPause,
    Stop,
    NextTrack,
    PreviousTrack,
    Seek(f32),
    SeekFinished,
    SeekToMs(u64),
    VolumeChanged(f32),
    ToggleMute,
    AudioTick,
    ToggleShuffle,
    ToggleRepeat,
    SetRepeatMode(RepeatMode),
    ToggleGapless(bool),
    SetOutputDevice(Option<String>),
    RefreshOutputDevices,
    SetResamplingFilter(audio::ResamplingFilter),
    SetResamplingQuality(audio::ResamplingQuality),
    ToggleResamplingLinearInterp(bool),
    MediaControlAction(plugin::PlayerAction),

    // Navigation & Views
    SelectTab(ViewTab),
    ToggleLibrarySidebar,
    ToggleRightDrawer(RightDrawerMode),
    OpenSidebarPlaylist(i64),
    OpenSidebarQueue(u64),
    FocusLibrarySearch,
    TabDragStarted(ViewTab),
    TabDraggedOver(ViewTab),
    TabDragReleased,
    TabHovered(Option<ViewTab>),
    SetAlbumsViewMode(ViewMode),
    SetArtistsViewMode(ViewMode),
    SetPlaylistsViewMode(ViewMode),
    SetAlbumTileWidth(u32),
    SetArtistTileWidth(u32),
    SelectLyricsFont(String),
    SetUiFontSize(u16),
    SetLyricsFontSize(u16),

    // Track interactions
    TrackClicked(i64),

    // Context Menus
    OpenTrackContextMenu {
        track_id: i64,
        context: TrackMenuContext,
    },
    TrackContextMenuReady {
        track: TrackRow,
        context: TrackMenuContext,
        position: iced::Point,
    },
    OpenAlbumContextMenu(usize),
    OpenArtistContextMenu(usize),
    OpenPlaylistContextMenu(PlaylistSummary),
    OpenQueueContextMenu {
        id: u64,
        name: String,
    },
    OpenPlayerBarContextMenu,
    ContextMenu(ContextMenuAction),
    WindowResized(iced::Size),
    TitlebarPressed,
    WindowDragResize(iced::window::Direction),
    WindowMinimize,
    WindowToggleMaximize,
    WindowMaximizedChanged(bool),
    WindowFocusedChanged(bool),
    WindowClose,
    WindowOpened(iced::window::Id),
    WindowClosed(iced::window::Id),
    WindowShowSystemMenu,
    ToggleCustomTitlebar(bool),
    ToggleMinimizeToTray(bool),
    TrayAction(crate::tray::TrayAction),
    ActivateWindow,
    CancelDuplicatePrompt,
    ConfirmDuplicatePrompt,
    EscapePressed,

    // Library & Pagination
    SearchInputChanged(String),
    SearchDebounced(u64),
    SortChanged(SortField),
    LibraryScrolled(iced::widget::scrollable::Viewport),
    TrackWindowLoaded {
        offset: usize,
        rows: Vec<TrackRow>,
    },
    SetPageSize(usize),

    // Scanning & File Picking
    ScanProgress {
        current: usize,
        total: usize,
    },
    ScanFinished(ScanSummary),
    ThumbnailsGenerated,

    // Album / Artist Selection & Sorting
    SelectAlbum(Arc<str>),
    SelectArtist(Arc<str>),
    AlbumSearchInputChanged(String),
    AlbumSearchDebounced(u64),
    ArtistSearchInputChanged(String),
    ArtistSearchDebounced(u64),
    AlbumSortChanged(AlbumSortField),
    ArtistSortChanged(ArtistSortField),
    AlbumsScrolled(iced::widget::scrollable::Viewport),
    ArtistsScrolled(iced::widget::scrollable::Viewport),
    EnsureAlbumCovers,
    AlbumCoverChunkLoaded {
        request_id: u64,
        results: Vec<(String, Vec<u8>)>,
        remaining: Vec<(String, i64)>,
    },

    // Playlists
    PlaylistSectionChanged(PlaylistSection),
    PlaylistsLoaded(Vec<PlaylistSummary>),
    PlaylistCoversLoaded(Vec<(i64, Vec<Vec<u8>>)>),
    ImportPlaylistsClicked,
    PlaylistsImported(Option<Vec<PathBuf>>),
    NewPlaylistClicked,
    NewPlaylistNameChanged(String),
    NewPlaylistNameSubmitted(String),
    NewPlaylistCancelled,
    SelectPlaylist(i64),
    PlaylistResolved {
        playlist_id: i64,
        intent: PlaylistOpenIntent,
        resolution: PlaylistResolution,
    },
    PlayPlaylist(i64),
    PlayPlaylistItem(i64, usize),
    PlaylistToQueue(i64),
    PlaylistPlayNext(i64),
    PlaylistDetailClicked {
        playlist_id: i64,
        index: usize,
    },
    PlaylistDetailDragStarted {
        playlist_id: i64,
        index: usize,
    },
    PlaylistDetailDraggedOver {
        playlist_id: i64,
        index: usize,
    },
    PlaylistDetailDragReleased,
    PlaylistDetailHovered(Option<(i64, usize)>),
    PlaylistDetailPersisted {
        playlist_id: i64,
        success: bool,
    },
    PlaylistRemoveTrack {
        playlist_id: i64,
        index: usize,
    },
    RenamePlaylist(i64),
    RenamePlaylistNameChanged(String),
    RenamePlaylistSubmitted(i64, String),
    RenamePlaylistCancelled,
    DeletePlaylist(i64),
    PlaylistSortChanged(PlaylistSortField),
    NewPlaylistWithTracks(Vec<TrackRow>),

    // Queues
    QueueNew,
    QueueSelect(u64),
    QueueDelete(u64),
    QueueDeleteOthers,
    QueueActivated {
        id: u64,
        tracks: Vec<TrackRow>,
    },
    LibraryQueueBuilt {
        track_id: i64,
        name: String,
        /// Serialized [`queue::QueueSource`], kept as a string so this
        /// module stays decoupled from the queue module.
        source_kind: String,
        tracks: Vec<TrackRow>,
    },
    PlayScope {
        filter: TrackFilter,
        name: Arc<str>,
        shuffle: bool,
    },
    QueueRemoveTrack {
        queue_id: u64,
        index: usize,
    },
    QueueClicked {
        queue_id: u64,
        index: usize,
    },
    QueueRowHovered(Option<(u64, usize)>),
    QueueDragStarted {
        queue_id: u64,
        index: usize,
    },
    QueueDraggedOver {
        queue_id: u64,
        index: usize,
    },
    QueueDragReleased,
    QueueSaveClicked,
    QueueSaveNameChanged(String),
    QueueSaveSubmitted(String),
    QueueSaveCancelled,
    QueuesPersisted,
    QueueScrolled(iced::widget::scrollable::Viewport),
    QueuePlayTracksNext(Vec<TrackRow>),
    QueueAddTracks(Vec<TrackRow>),

    // Themes & Settings
    SelectSettingsTab(SettingsTab),
    SetDebugSubpage(bool),
    SelectTheme(String),
    SelectLayout(String),
    ReloadThemesAndLayouts,
    OpenConfigFolder,
    SelectFont(String),
    FontsLoaded(Vec<String>),
    SaveConfig,
    DebouncedConfigSave(u64),
    ConfigSaved,

    // Updates
    CheckForUpdates,
    UpdateCheckFinished(Result<Option<updater::UpdateInfo>, String>),
    StartUpdateDownload(updater::UpdateInfo),
    UpdateDownloadProgress(i16),
    UpdateDownloadFinished(Result<updater::UpdateInfo, String>),
    ApplyUpdateAndRestart,
    OpenUrl(String),

    // Runtime state persistence
    SaveState,
    DebouncedStateSave(u64),
    StateSaved,

    // Extensions
    ToggleExtension(String, bool),
    ExtensionSettingChanged {
        extension_id: String,
        key: String,
        value: plugin::SettingValue,
        save_immediately: bool,
    },
    TriggerExtensionAction {
        extension_id: String,
        action_id: String,
    },
    ExtensionActionFinished {
        extension_id: String,
        action_id: String,
        result: Result<plugin::ExtensionActionOutcome, String>,
    },
    InstallExtensionArchiveClicked,
    InstallExtensionFolderClicked,
    ExtensionInstallPathSelected(Option<PathBuf>),
    ExtensionInstalled(Result<(String, Vec<plugin::ExtensionSnapshot>), String>),
    UninstallExtension(String),
    ExtensionUninstalled(Result<(String, Vec<plugin::ExtensionSnapshot>), String>),
    ReloadExtensions,
    ExtensionsSynced(Vec<plugin::ExtensionSnapshot>),
    OpenExtensionsFolder,

    // Library Maintenance
    AddLibraryFolderClicked,
    LibraryFolderAdded(Option<PathBuf>),
    RemoveLibraryFolder(String),
    RescanLibraryFolder(PathBuf),
    ScanLibraryForNewFiles,
    ReindexLibrary,
    ToggleWatchLibrary(bool),
    ClearLibrary,
    ClearThumbnailCache,

    // Loaded data callbacks
    TracksLoaded(Vec<TrackRow>, usize),
    AlbumsLoaded(Vec<AlbumSummary>),
    ArtistsLoaded(Vec<ArtistSummary>),
    LibraryFoldersLoaded(Vec<String>),
    TrackResolvedForPlayback(Box<Option<Track>>),
    TrackResolvedForRestore(Box<Option<Track>>),
    TrackDetailsLoaded(Box<Option<Track>>),
    PlaybackAssetsLoaded {
        track_id: i64,
        cover: Option<Vec<u8>>,
        now_playing_cover: Option<Vec<u8>>,
        blurred: Option<Vec<u8>>,
        blurred_tone: Option<BackdropTone>,
        tech_info: Option<AudioTechnicalInfo>,
        lyrics: Option<String>,
    },
    NowPlayingCoverLoaded {
        track_id: i64,
        cover: Option<Vec<u8>>,
        blurred: Option<Vec<u8>>,
        blurred_tone: Option<BackdropTone>,
    },
    StorageStatsLoaded(CacheStats, u64, db::LibraryCounts),

    // Debug playground samples
    DebugNoop,
    DebugToggle(bool),
    DebugSliderChanged(f32),
    DebugInputChanged(String),
    DebugPickSelected(String),
    DebugChipSelected(usize),
    DebugViewModeChanged(ViewMode),
    DebugSortChanged(SortField),
}

// Manual `Debug` so `iced_debug` never formats multi-KB payloads (cover JPEG
// bytes, track/album vectors, lyrics). The derived impl printed every byte of
// every `Vec<u8>`, costing ~2-4ms per message and tripping iced's
// "Slow `Debug` implementation" warning on hot paths like
// `AlbumCoverChunkLoaded`. Summarize with lengths instead.
impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn bytes_len(b: &Option<Vec<u8>>) -> Option<usize> {
            b.as_ref().map(Vec::len)
        }
        match self {
            Self::PlayTrack(id) => f.debug_tuple("PlayTrack").field(id).finish(),
            Self::TogglePlayPause => write!(f, "TogglePlayPause"),
            Self::Stop => write!(f, "Stop"),
            Self::NextTrack => write!(f, "NextTrack"),
            Self::PreviousTrack => write!(f, "PreviousTrack"),
            Self::Seek(v) => f.debug_tuple("Seek").field(v).finish(),
            Self::SeekFinished => write!(f, "SeekFinished"),
            Self::SeekToMs(ms) => f.debug_tuple("SeekToMs").field(ms).finish(),
            Self::VolumeChanged(v) => f.debug_tuple("VolumeChanged").field(v).finish(),
            Self::ToggleMute => write!(f, "ToggleMute"),
            Self::AudioTick => write!(f, "AudioTick"),
            Self::ToggleShuffle => write!(f, "ToggleShuffle"),
            Self::ToggleRepeat => write!(f, "ToggleRepeat"),
            Self::SetRepeatMode(m) => f.debug_tuple("SetRepeatMode").field(m).finish(),
            Self::ToggleGapless(v) => f.debug_tuple("ToggleGapless").field(v).finish(),
            Self::SetOutputDevice(d) => f.debug_tuple("SetOutputDevice").field(d).finish(),
            Self::RefreshOutputDevices => write!(f, "RefreshOutputDevices"),
            Self::SetResamplingFilter(filter) => {
                f.debug_tuple("SetResamplingFilter").field(filter).finish()
            }
            Self::SetResamplingQuality(quality) => f
                .debug_tuple("SetResamplingQuality")
                .field(quality)
                .finish(),
            Self::ToggleResamplingLinearInterp(v) => f
                .debug_tuple("ToggleResamplingLinearInterp")
                .field(v)
                .finish(),
            Self::MediaControlAction(a) => f.debug_tuple("MediaControlAction").field(a).finish(),
            Self::SelectTab(t) => f.debug_tuple("SelectTab").field(t).finish(),
            Self::ToggleLibrarySidebar => write!(f, "ToggleLibrarySidebar"),
            Self::ToggleRightDrawer(m) => f.debug_tuple("ToggleRightDrawer").field(m).finish(),
            Self::OpenSidebarPlaylist(id) => {
                f.debug_tuple("OpenSidebarPlaylist").field(id).finish()
            }
            Self::OpenSidebarQueue(id) => f.debug_tuple("OpenSidebarQueue").field(id).finish(),
            Self::FocusLibrarySearch => write!(f, "FocusLibrarySearch"),
            Self::TabDragStarted(t) => f.debug_tuple("TabDragStarted").field(t).finish(),
            Self::TabDraggedOver(t) => f.debug_tuple("TabDraggedOver").field(t).finish(),
            Self::TabDragReleased => write!(f, "TabDragReleased"),
            Self::TabHovered(t) => f.debug_tuple("TabHovered").field(t).finish(),
            Self::SetAlbumsViewMode(m) => f.debug_tuple("SetAlbumsViewMode").field(m).finish(),
            Self::SetArtistsViewMode(m) => f.debug_tuple("SetArtistsViewMode").field(m).finish(),
            Self::SetPlaylistsViewMode(m) => {
                f.debug_tuple("SetPlaylistsViewMode").field(m).finish()
            }
            Self::SetAlbumTileWidth(w) => f.debug_tuple("SetAlbumTileWidth").field(w).finish(),
            Self::SetArtistTileWidth(w) => f.debug_tuple("SetArtistTileWidth").field(w).finish(),
            Self::SelectLyricsFont(s) => f.debug_tuple("SelectLyricsFont").field(s).finish(),
            Self::SetUiFontSize(s) => f.debug_tuple("SetUiFontSize").field(s).finish(),
            Self::SetLyricsFontSize(s) => f.debug_tuple("SetLyricsFontSize").field(s).finish(),
            Self::TrackClicked(id) => f.debug_tuple("TrackClicked").field(id).finish(),
            Self::OpenTrackContextMenu { track_id, context } => f
                .debug_struct("OpenTrackContextMenu")
                .field("track_id", track_id)
                .field("context", context)
                .finish(),
            Self::TrackContextMenuReady { track, context, .. } => f
                .debug_struct("TrackContextMenuReady")
                .field("track_id", &track.id)
                .field("context", context)
                .finish(),
            Self::OpenAlbumContextMenu(idx) => f
                .debug_struct("OpenAlbumContextMenu")
                .field("index", idx)
                .finish(),
            Self::OpenArtistContextMenu(idx) => f
                .debug_struct("OpenArtistContextMenu")
                .field("index", idx)
                .finish(),
            Self::OpenPlaylistContextMenu(p) => f
                .debug_struct("OpenPlaylistContextMenu")
                .field("id", &p.id)
                .field("name", &p.name)
                .finish(),
            Self::OpenQueueContextMenu { id, name } => f
                .debug_struct("OpenQueueContextMenu")
                .field("id", id)
                .field("name", name)
                .finish(),
            Self::OpenPlayerBarContextMenu => write!(f, "OpenPlayerBarContextMenu"),
            Self::ContextMenu(action) => f.debug_tuple("ContextMenu").field(action).finish(),
            Self::WindowResized(size) => f.debug_tuple("WindowResized").field(size).finish(),
            Self::TitlebarPressed => write!(f, "TitlebarPressed"),
            Self::WindowDragResize(dir) => f.debug_tuple("WindowDragResize").field(dir).finish(),
            Self::WindowMinimize => write!(f, "WindowMinimize"),
            Self::WindowToggleMaximize => write!(f, "WindowToggleMaximize"),
            Self::WindowMaximizedChanged(m) => {
                f.debug_tuple("WindowMaximizedChanged").field(m).finish()
            }
            Self::WindowFocusedChanged(focused) => f
                .debug_tuple("WindowFocusedChanged")
                .field(focused)
                .finish(),
            Self::WindowClose => write!(f, "WindowClose"),
            Self::WindowOpened(id) => f.debug_tuple("WindowOpened").field(id).finish(),
            Self::WindowClosed(id) => f.debug_tuple("WindowClosed").field(id).finish(),
            Self::WindowShowSystemMenu => write!(f, "WindowShowSystemMenu"),
            Self::ToggleCustomTitlebar(enabled) => f
                .debug_tuple("ToggleCustomTitlebar")
                .field(enabled)
                .finish(),
            Self::ToggleMinimizeToTray(enabled) => f
                .debug_tuple("ToggleMinimizeToTray")
                .field(enabled)
                .finish(),
            Self::TrayAction(action) => f.debug_tuple("TrayAction").field(action).finish(),
            Self::ActivateWindow => write!(f, "ActivateWindow"),
            Self::CancelDuplicatePrompt => write!(f, "CancelDuplicatePrompt"),
            Self::ConfirmDuplicatePrompt => write!(f, "ConfirmDuplicatePrompt"),
            Self::EscapePressed => write!(f, "EscapePressed"),
            Self::SearchInputChanged(s) => f
                .debug_struct("SearchInputChanged")
                .field("len", &s.len())
                .finish(),
            Self::SearchDebounced(seq) => f.debug_tuple("SearchDebounced").field(seq).finish(),
            Self::SortChanged(s) => f.debug_tuple("SortChanged").field(s).finish(),
            Self::LibraryScrolled(v) => f.debug_tuple("LibraryScrolled").field(v).finish(),
            Self::TrackWindowLoaded { offset, rows } => f
                .debug_struct("TrackWindowLoaded")
                .field("offset", offset)
                .field("rows_len", &rows.len())
                .finish(),
            Self::SetPageSize(n) => f.debug_tuple("SetPageSize").field(n).finish(),
            Self::ScanProgress { current, total } => f
                .debug_struct("ScanProgress")
                .field("current", current)
                .field("total", total)
                .finish(),
            Self::ScanFinished(s) => f.debug_tuple("ScanFinished").field(s).finish(),
            Self::ThumbnailsGenerated => write!(f, "ThumbnailsGenerated"),
            Self::SelectAlbum(s) => f.debug_tuple("SelectAlbum").field(s).finish(),
            Self::SelectArtist(s) => f.debug_tuple("SelectArtist").field(s).finish(),
            Self::AlbumSearchInputChanged(s) => f
                .debug_struct("AlbumSearchInputChanged")
                .field("len", &s.len())
                .finish(),
            Self::AlbumSearchDebounced(seq) => {
                f.debug_tuple("AlbumSearchDebounced").field(seq).finish()
            }
            Self::ArtistSearchInputChanged(s) => f
                .debug_struct("ArtistSearchInputChanged")
                .field("len", &s.len())
                .finish(),
            Self::ArtistSearchDebounced(seq) => {
                f.debug_tuple("ArtistSearchDebounced").field(seq).finish()
            }
            Self::AlbumSortChanged(s) => f.debug_tuple("AlbumSortChanged").field(s).finish(),
            Self::ArtistSortChanged(s) => f.debug_tuple("ArtistSortChanged").field(s).finish(),
            Self::AlbumsScrolled(v) => f.debug_tuple("AlbumsScrolled").field(v).finish(),
            Self::ArtistsScrolled(v) => f.debug_tuple("ArtistsScrolled").field(v).finish(),
            Self::EnsureAlbumCovers => write!(f, "EnsureAlbumCovers"),
            Self::AlbumCoverChunkLoaded {
                request_id,
                results,
                remaining,
            } => {
                let sizes: Vec<(&str, usize)> =
                    results.iter().map(|(k, b)| (k.as_str(), b.len())).collect();
                f.debug_struct("AlbumCoverChunkLoaded")
                    .field("request_id", request_id)
                    .field("results", &sizes)
                    .field("remaining_len", &remaining.len())
                    .finish()
            }
            Self::PlaylistSectionChanged(s) => {
                f.debug_tuple("PlaylistSectionChanged").field(s).finish()
            }
            Self::PlaylistsLoaded(v) => f
                .debug_struct("PlaylistsLoaded")
                .field("len", &v.len())
                .finish(),
            Self::PlaylistCoversLoaded(v) => f
                .debug_struct("PlaylistCoversLoaded")
                .field("playlists_len", &v.len())
                .finish(),
            Self::ImportPlaylistsClicked => write!(f, "ImportPlaylistsClicked"),
            Self::PlaylistsImported(p) => f.debug_tuple("PlaylistsImported").field(p).finish(),
            Self::NewPlaylistClicked => write!(f, "NewPlaylistClicked"),
            Self::NewPlaylistNameChanged(s) => {
                f.debug_tuple("NewPlaylistNameChanged").field(s).finish()
            }
            Self::NewPlaylistNameSubmitted(s) => {
                f.debug_tuple("NewPlaylistNameSubmitted").field(s).finish()
            }
            Self::NewPlaylistCancelled => write!(f, "NewPlaylistCancelled"),
            Self::SelectPlaylist(id) => f.debug_tuple("SelectPlaylist").field(id).finish(),
            Self::PlaylistResolved {
                playlist_id,
                intent,
                resolution,
            } => f
                .debug_struct("PlaylistResolved")
                .field("playlist_id", playlist_id)
                .field("intent", intent)
                .field("items_len", &resolution.items.len())
                .field("entries_len", &resolution.entries.len())
                .field("tracks_len", &resolution.tracks.len())
                .finish(),
            Self::PlayPlaylist(id) => f.debug_tuple("PlayPlaylist").field(id).finish(),
            Self::PlayPlaylistItem(id, i) => f
                .debug_tuple("PlayPlaylistItem")
                .field(id)
                .field(i)
                .finish(),
            Self::PlaylistToQueue(id) => f.debug_tuple("PlaylistToQueue").field(id).finish(),
            Self::PlaylistPlayNext(id) => f.debug_tuple("PlaylistPlayNext").field(id).finish(),
            Self::PlaylistDetailClicked { playlist_id, index } => f
                .debug_struct("PlaylistDetailClicked")
                .field("playlist_id", playlist_id)
                .field("index", index)
                .finish(),
            Self::PlaylistDetailDragStarted { playlist_id, index } => f
                .debug_struct("PlaylistDetailDragStarted")
                .field("playlist_id", playlist_id)
                .field("index", index)
                .finish(),
            Self::PlaylistDetailDraggedOver { playlist_id, index } => f
                .debug_struct("PlaylistDetailDraggedOver")
                .field("playlist_id", playlist_id)
                .field("index", index)
                .finish(),
            Self::PlaylistDetailDragReleased => write!(f, "PlaylistDetailDragReleased"),
            Self::PlaylistDetailHovered(h) => {
                f.debug_tuple("PlaylistDetailHovered").field(h).finish()
            }
            Self::PlaylistDetailPersisted {
                playlist_id,
                success,
            } => f
                .debug_struct("PlaylistDetailPersisted")
                .field("playlist_id", playlist_id)
                .field("success", success)
                .finish(),
            Self::PlaylistRemoveTrack { playlist_id, index } => f
                .debug_struct("PlaylistRemoveTrack")
                .field("playlist_id", playlist_id)
                .field("index", index)
                .finish(),
            Self::RenamePlaylist(id) => f.debug_tuple("RenamePlaylist").field(id).finish(),
            Self::RenamePlaylistNameChanged(s) => {
                f.debug_tuple("RenamePlaylistNameChanged").field(s).finish()
            }
            Self::RenamePlaylistSubmitted(id, s) => f
                .debug_tuple("RenamePlaylistSubmitted")
                .field(id)
                .field(s)
                .finish(),
            Self::RenamePlaylistCancelled => write!(f, "RenamePlaylistCancelled"),
            Self::DeletePlaylist(id) => f.debug_tuple("DeletePlaylist").field(id).finish(),
            Self::PlaylistSortChanged(s) => f.debug_tuple("PlaylistSortChanged").field(s).finish(),
            Self::NewPlaylistWithTracks(tracks) => f
                .debug_struct("NewPlaylistWithTracks")
                .field("len", &tracks.len())
                .finish(),
            Self::QueueNew => write!(f, "QueueNew"),
            Self::QueueSelect(id) => f.debug_tuple("QueueSelect").field(id).finish(),
            Self::QueueDelete(id) => f.debug_tuple("QueueDelete").field(id).finish(),
            Self::QueueDeleteOthers => write!(f, "QueueDeleteOthers"),
            Self::QueueActivated { id, tracks } => f
                .debug_struct("QueueActivated")
                .field("id", id)
                .field("tracks_len", &tracks.len())
                .finish(),
            Self::LibraryQueueBuilt {
                track_id,
                name,
                source_kind,
                tracks,
            } => f
                .debug_struct("LibraryQueueBuilt")
                .field("track_id", track_id)
                .field("name", name)
                .field("source_kind", source_kind)
                .field("tracks_len", &tracks.len())
                .finish(),
            Self::PlayScope {
                filter,
                name,
                shuffle,
            } => f
                .debug_struct("PlayScope")
                .field("filter", filter)
                .field("name", name)
                .field("shuffle", shuffle)
                .finish(),
            Self::QueueRemoveTrack { queue_id, index } => f
                .debug_struct("QueueRemoveTrack")
                .field("queue_id", queue_id)
                .field("index", index)
                .finish(),
            Self::QueueClicked { queue_id, index } => f
                .debug_struct("QueueClicked")
                .field("queue_id", queue_id)
                .field("index", index)
                .finish(),
            Self::QueueRowHovered(h) => f.debug_tuple("QueueRowHovered").field(h).finish(),
            Self::QueueDragStarted { queue_id, index } => f
                .debug_struct("QueueDragStarted")
                .field("queue_id", queue_id)
                .field("index", index)
                .finish(),
            Self::QueueDraggedOver { queue_id, index } => f
                .debug_struct("QueueDraggedOver")
                .field("queue_id", queue_id)
                .field("index", index)
                .finish(),
            Self::QueueDragReleased => write!(f, "QueueDragReleased"),
            Self::QueueSaveClicked => write!(f, "QueueSaveClicked"),
            Self::QueueSaveNameChanged(s) => {
                f.debug_tuple("QueueSaveNameChanged").field(s).finish()
            }
            Self::QueueSaveSubmitted(s) => f.debug_tuple("QueueSaveSubmitted").field(s).finish(),
            Self::QueueSaveCancelled => write!(f, "QueueSaveCancelled"),
            Self::QueuesPersisted => write!(f, "QueuesPersisted"),
            Self::QueueScrolled(v) => f.debug_tuple("QueueScrolled").field(v).finish(),
            Self::QueuePlayTracksNext(tracks) => f
                .debug_struct("QueuePlayTracksNext")
                .field("len", &tracks.len())
                .finish(),
            Self::QueueAddTracks(tracks) => f
                .debug_struct("QueueAddTracks")
                .field("len", &tracks.len())
                .finish(),
            Self::SelectSettingsTab(t) => f.debug_tuple("SelectSettingsTab").field(t).finish(),
            Self::SetDebugSubpage(open) => f.debug_tuple("SetDebugSubpage").field(open).finish(),
            Self::SelectTheme(s) => f.debug_tuple("SelectTheme").field(s).finish(),
            Self::SelectLayout(s) => f.debug_tuple("SelectLayout").field(s).finish(),
            Self::ReloadThemesAndLayouts => write!(f, "ReloadThemesAndLayouts"),
            Self::OpenConfigFolder => write!(f, "OpenConfigFolder"),
            Self::SelectFont(s) => f.debug_tuple("SelectFont").field(s).finish(),
            Self::FontsLoaded(fonts) => f
                .debug_struct("FontsLoaded")
                .field("count", &fonts.len())
                .finish(),
            Self::SaveConfig => write!(f, "SaveConfig"),
            Self::DebouncedConfigSave(seq) => {
                f.debug_tuple("DebouncedConfigSave").field(seq).finish()
            }
            Self::ConfigSaved => write!(f, "ConfigSaved"),
            Self::CheckForUpdates => write!(f, "CheckForUpdates"),
            Self::UpdateCheckFinished(r) => f.debug_tuple("UpdateCheckFinished").field(r).finish(),
            Self::StartUpdateDownload(i) => f.debug_tuple("StartUpdateDownload").field(i).finish(),
            Self::UpdateDownloadProgress(p) => {
                f.debug_tuple("UpdateDownloadProgress").field(p).finish()
            }
            Self::UpdateDownloadFinished(r) => {
                f.debug_tuple("UpdateDownloadFinished").field(r).finish()
            }
            Self::ApplyUpdateAndRestart => write!(f, "ApplyUpdateAndRestart"),
            Self::OpenUrl(u) => f.debug_tuple("OpenUrl").field(u).finish(),
            Self::SaveState => write!(f, "SaveState"),
            Self::DebouncedStateSave(seq) => {
                f.debug_tuple("DebouncedStateSave").field(seq).finish()
            }
            Self::StateSaved => write!(f, "StateSaved"),
            Self::ToggleExtension(id, enabled) => f
                .debug_tuple("ToggleExtension")
                .field(id)
                .field(enabled)
                .finish(),
            Self::ExtensionSettingChanged {
                extension_id,
                key,
                save_immediately,
                ..
            } => f
                .debug_struct("ExtensionSettingChanged")
                .field("extension_id", extension_id)
                .field("key", key)
                .field("value", &"<redacted>")
                .field("save_immediately", save_immediately)
                .finish(),
            Self::TriggerExtensionAction {
                extension_id,
                action_id,
            } => f
                .debug_struct("TriggerExtensionAction")
                .field("extension_id", extension_id)
                .field("action_id", action_id)
                .finish(),
            Self::ExtensionActionFinished {
                extension_id,
                action_id,
                result,
            } => f
                .debug_struct("ExtensionActionFinished")
                .field("extension_id", extension_id)
                .field("action_id", action_id)
                .field("result", result)
                .finish(),
            Self::InstallExtensionArchiveClicked => write!(f, "InstallExtensionArchiveClicked"),
            Self::InstallExtensionFolderClicked => write!(f, "InstallExtensionFolderClicked"),
            Self::ExtensionInstallPathSelected(p) => f
                .debug_tuple("ExtensionInstallPathSelected")
                .field(p)
                .finish(),
            Self::ExtensionInstalled(res) => match res {
                Ok((name, list)) => f
                    .debug_tuple("ExtensionInstalled")
                    .field(&Ok::<(&String, usize), &String>((name, list.len())))
                    .finish(),
                Err(e) => f
                    .debug_tuple("ExtensionInstalled")
                    .field(&Err::<(), &String>(e))
                    .finish(),
            },
            Self::UninstallExtension(id) => f.debug_tuple("UninstallExtension").field(id).finish(),
            Self::ExtensionUninstalled(res) => match res {
                Ok((id, list)) => f
                    .debug_tuple("ExtensionUninstalled")
                    .field(&Ok::<(&String, usize), &String>((id, list.len())))
                    .finish(),
                Err(e) => f
                    .debug_tuple("ExtensionUninstalled")
                    .field(&Err::<(), &String>(e))
                    .finish(),
            },
            Self::ReloadExtensions => write!(f, "ReloadExtensions"),
            Self::ExtensionsSynced(list) => f
                .debug_struct("ExtensionsSynced")
                .field("len", &list.len())
                .finish(),
            Self::OpenExtensionsFolder => write!(f, "OpenExtensionsFolder"),
            Self::AddLibraryFolderClicked => write!(f, "AddLibraryFolderClicked"),
            Self::LibraryFolderAdded(p) => f.debug_tuple("LibraryFolderAdded").field(p).finish(),
            Self::RemoveLibraryFolder(s) => f.debug_tuple("RemoveLibraryFolder").field(s).finish(),
            Self::RescanLibraryFolder(p) => f.debug_tuple("RescanLibraryFolder").field(p).finish(),
            Self::ScanLibraryForNewFiles => write!(f, "ScanLibraryForNewFiles"),
            Self::ReindexLibrary => write!(f, "ReindexLibrary"),
            Self::ToggleWatchLibrary(b) => f.debug_tuple("ToggleWatchLibrary").field(b).finish(),
            Self::ClearLibrary => write!(f, "ClearLibrary"),
            Self::ClearThumbnailCache => write!(f, "ClearThumbnailCache"),
            Self::TracksLoaded(rows, total) => f
                .debug_struct("TracksLoaded")
                .field("rows_len", &rows.len())
                .field("total", total)
                .finish(),
            Self::AlbumsLoaded(v) => f
                .debug_struct("AlbumsLoaded")
                .field("len", &v.len())
                .finish(),
            Self::ArtistsLoaded(v) => f
                .debug_struct("ArtistsLoaded")
                .field("len", &v.len())
                .finish(),
            Self::LibraryFoldersLoaded(v) => f
                .debug_struct("LibraryFoldersLoaded")
                .field("len", &v.len())
                .finish(),
            Self::TrackResolvedForPlayback(t) => f
                .debug_struct("TrackResolvedForPlayback")
                .field("is_some", &t.is_some())
                .finish(),
            Self::TrackResolvedForRestore(t) => f
                .debug_struct("TrackResolvedForRestore")
                .field("is_some", &t.is_some())
                .finish(),
            Self::TrackDetailsLoaded(t) => f
                .debug_struct("TrackDetailsLoaded")
                .field("is_some", &t.is_some())
                .finish(),
            Self::PlaybackAssetsLoaded {
                track_id,
                cover,
                now_playing_cover,
                blurred,
                blurred_tone,
                tech_info,
                lyrics,
            } => f
                .debug_struct("PlaybackAssetsLoaded")
                .field("track_id", track_id)
                .field("cover_len", &bytes_len(cover))
                .field("now_playing_cover_len", &bytes_len(now_playing_cover))
                .field("blurred_len", &bytes_len(blurred))
                .field("blurred_tone", blurred_tone)
                .field("has_tech_info", &tech_info.is_some())
                .field("lyrics_len", &lyrics.as_ref().map(String::len))
                .finish(),
            Self::NowPlayingCoverLoaded {
                track_id,
                cover,
                blurred,
                blurred_tone,
            } => f
                .debug_struct("NowPlayingCoverLoaded")
                .field("track_id", track_id)
                .field("cover_len", &bytes_len(cover))
                .field("blurred_len", &bytes_len(blurred))
                .field("blurred_tone", blurred_tone)
                .finish(),
            Self::StorageStatsLoaded(stats, size, counts) => f
                .debug_tuple("StorageStatsLoaded")
                .field(stats)
                .field(size)
                .field(counts)
                .finish(),
            Self::DebugNoop => f.write_str("DebugNoop"),
            Self::DebugToggle(v) => f.debug_tuple("DebugToggle").field(v).finish(),
            Self::DebugSliderChanged(v) => f.debug_tuple("DebugSliderChanged").field(v).finish(),
            Self::DebugInputChanged(s) => f.debug_tuple("DebugInputChanged").field(s).finish(),
            Self::DebugPickSelected(s) => f.debug_tuple("DebugPickSelected").field(s).finish(),
            Self::DebugChipSelected(i) => f.debug_tuple("DebugChipSelected").field(i).finish(),
            Self::DebugViewModeChanged(m) => {
                f.debug_tuple("DebugViewModeChanged").field(m).finish()
            }
            Self::DebugSortChanged(s) => f.debug_tuple("DebugSortChanged").field(s).finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_watch_library_and_scan_new_messages() {
        let msg1 = Message::ScanLibraryForNewFiles;
        let msg2 = Message::ToggleWatchLibrary(true);
        let msg3 = Message::ToggleWatchLibrary(false);

        assert_eq!(format!("{:?}", msg1), "ScanLibraryForNewFiles");
        assert_eq!(format!("{:?}", msg2), "ToggleWatchLibrary(true)");
        assert_eq!(format!("{:?}", msg3), "ToggleWatchLibrary(false)");
    }
}
