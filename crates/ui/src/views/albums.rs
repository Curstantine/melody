use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

use iced::widget::{Space, Widget, column, container, image, row, scrollable, text_input};
use iced::{Alignment, Element, Length};

use cadence_component::{self as component, cmp_case_insensitive_fast, icons, styles};
use cadence_definitions::{SortDirection, ViewMode};
use cadence_font::Font;
use cadence_theme::ThemeConfig;

use model::{AlbumSortField, AlbumSummary, TrackFilter, format_duration, format_template};

use crate::message::Message;

use super::ScrollOffset;

#[cfg(test)]
pub const DEFAULT_ALBUM_TILE_WIDTH: u32 = 140;
/// Minimum number of decoded album cover textures retained in RAM/VRAM.
/// The effective cap is `max(MAX_ALBUM_COVERS, window_len)` so covers currently
/// rendered by the virtualized window are never evicted.
pub const MAX_ALBUM_COVERS: usize = 120;

const DEFAULT_COLUMNS: usize = 6;
const DEFAULT_VIEWPORT_HEIGHT: f32 = 720.0;
const HORIZONTAL_PADDING: f32 = 32.0;

/// Cache key used for album covers. Uses a unit-separator that cannot appear in
/// metadata so that `("A:B", "C")` and `("A", "B:C")` do not collide.
fn cover_key(album: &AlbumSummary) -> String {
    format!("{}\u{1f}{}", album.artist, album.album)
}

/// Evaluates `f` with a stack-formatted cover key (`<= 1024` bytes) to avoid heap
/// allocations on hot lookup and LRU touch paths.
#[inline]
fn with_cover_key<R>(album: &AlbumSummary, f: impl FnOnce(&str) -> R) -> R {
    let artist = album.artist.as_bytes();
    let album_name = album.album.as_bytes();
    let total_len = artist.len() + 1 + album_name.len();
    if total_len <= 1024 {
        let mut buf = [0u8; 1024];
        buf[..artist.len()].copy_from_slice(artist);
        buf[artist.len()] = 0x1f;
        buf[artist.len() + 1..total_len].copy_from_slice(album_name);
        if let Ok(key) = std::str::from_utf8(&buf[..total_len]) {
            return f(key);
        }
    }
    let key = cover_key(album);
    f(&key)
}

/// Computes how many tiles fit in a viewport of `width` pixels.
fn columns_for_width(width: f32, tile_width: u32) -> usize {
    component::columns_for_width(width, tile_width, HORIZONTAL_PADDING)
}

#[derive(Clone, Debug, Default)]
pub struct RenderedAlbumStrings {
    pub tile_line1: String,
    pub tile_line2: String,
    pub tile_line3: String,
    pub list_line1: String,
    pub list_line2: String,
    pub list_details: String,
}

/// Self-contained state and view component for the Albums catalog screen.
///
/// The full catalog is held in memory as lightweight summaries, and only the
/// visible window of tiles/rows is materialized. Spacer widgets above and below
/// the window keep the scrollbar proportional to the whole catalog, so there is
/// no incremental "load more" pagination.
pub struct AlbumsView {
    pub view_mode: ViewMode,
    pub tile_width: u32,
    pub albums: Vec<AlbumSummary>,
    pub loaded: bool,
    pub search_query: String,
    pub filter: TrackFilter,
    pub album_covers: HashMap<String, image::Handle>,
    /// Monotonic recency timestamp per cached cover key (higher = more recently used).
    pub cover_lru: HashMap<String, u64>,
    lru_clock: u64,
    pub sort_field: AlbumSortField,
    pub sort_dir: SortDirection,
    /// Inclusive start index of the materialized window.
    pub window_start: usize,
    /// Exclusive end index of the materialized window.
    pub window_end: usize,
    /// Tiles per row in tile mode.
    pub columns: usize,
    pub viewport_height: f32,
    last_viewport_width: f32,
    pub scroll_offset: ScrollOffset,
    /// Cover keys with an in-flight request, mapped to the id of the request
    /// that owns them and the instant it started. Ownership prevents results
    /// from an abandoned request from corrupting a newer request for the same
    /// album; the timestamp lets error/abandoned requests expire.
    pub in_flight: HashMap<String, (u64, Instant)>,
    /// Shared mirror of `in_flight` keys checked by background worker threads
    /// so abandoned cover extractions abort before hitting disk/FFmpeg.
    pub active_in_flight: Arc<RwLock<HashSet<String>>>,
    pub failed: HashSet<String>,
    next_request_id: u64,
    /// Precomputed catalog totals so the status bar never folds over the whole
    /// catalog on every frame.
    pub total_tracks: usize,
    pub total_duration_ms: u64,
    /// Pre-rendered status strings so StatusBar rendering does not allocate per frame.
    pub status_count_str: String,
    pub status_tracks_str: String,
    pub status_duration_str: String,
    pub status_filter_str: String,
    /// Pre-rendered strings for the visible window of albums to eliminate per-frame format allocations.
    pub rendered_window: Vec<RenderedAlbumStrings>,
}

impl AlbumsView {
    #[cfg(test)]
    pub fn new(view_mode: ViewMode, sort_field: AlbumSortField) -> Self {
        Self::with_tile_width(
            view_mode,
            sort_field,
            SortDirection::Ascending,
            DEFAULT_ALBUM_TILE_WIDTH,
        )
    }

    pub fn with_tile_width(
        view_mode: ViewMode,
        sort_field: AlbumSortField,
        sort_dir: SortDirection,
        tile_width: u32,
    ) -> Self {
        let mut view = Self {
            view_mode,
            tile_width,
            albums: Vec::new(),
            loaded: false,
            search_query: String::new(),
            filter: TrackFilter::default(),
            album_covers: HashMap::new(),
            cover_lru: HashMap::new(),
            lru_clock: 0,
            sort_field,
            sort_dir,
            window_start: 0,
            window_end: 0,
            columns: DEFAULT_COLUMNS,
            viewport_height: DEFAULT_VIEWPORT_HEIGHT,
            last_viewport_width: 0.0,
            scroll_offset: ScrollOffset::default(),
            in_flight: HashMap::new(),
            active_in_flight: Arc::new(RwLock::new(HashSet::new())),
            failed: HashSet::new(),
            next_request_id: 0,
            total_tracks: 0,
            total_duration_ms: 0,
            status_count_str: String::new(),
            status_tracks_str: String::new(),
            status_duration_str: String::new(),
            status_filter_str: String::new(),
            rendered_window: Vec::new(),
        };
        view.recompute_totals();
        view
    }

    fn sync_active_in_flight(&self) {
        if let Ok(mut guard) = self.active_in_flight.write() {
            guard.clear();
            guard.extend(self.in_flight.keys().cloned());
        }
    }

    pub fn set_tile_width(&mut self, width: u32) -> bool {
        if self.tile_width == width {
            return false;
        }
        self.tile_width = width;
        self.refresh_window()
    }

    pub fn sort_albums(albums: &mut [AlbumSummary], field: AlbumSortField, dir: SortDirection) {
        albums.sort_by(|a, b| {
            let ord = match field {
                AlbumSortField::Title => cmp_case_insensitive_fast(&a.album, &b.album),
                AlbumSortField::Artist => cmp_case_insensitive_fast(&a.artist, &b.artist)
                    .then_with(|| cmp_case_insensitive_fast(&a.album, &b.album)),
                AlbumSortField::Year => a
                    .year
                    .cmp(&b.year)
                    .then_with(|| cmp_case_insensitive_fast(&a.album, &b.album)),
                AlbumSortField::TrackCount => a
                    .track_count
                    .cmp(&b.track_count)
                    .then_with(|| cmp_case_insensitive_fast(&a.album, &b.album)),
                AlbumSortField::Duration => a
                    .total_duration_ms
                    .cmp(&b.total_duration_ms)
                    .then_with(|| cmp_case_insensitive_fast(&a.album, &b.album)),
                AlbumSortField::DateAdded => a
                    .added_timestamp
                    .cmp(&b.added_timestamp)
                    .then_with(|| cmp_case_insensitive_fast(&a.album, &b.album)),
            };
            match dir {
                SortDirection::Ascending => ord,
                SortDirection::Descending => ord.reverse(),
            }
        });
    }

    pub fn sort(&mut self) {
        Self::sort_albums(&mut self.albums, self.sort_field, self.sort_dir);
    }

    pub fn set_albums(&mut self, mut albums: Vec<AlbumSummary>) {
        Self::sort_albums(&mut albums, self.sort_field, self.sort_dir);
        self.albums = albums;
        self.loaded = true;
        self.recompute_totals();
        self.failed.clear();
        self.in_flight.clear();
        self.sync_active_in_flight();
        self.scroll_offset.set(0.0);
        self.window_start = 0;
        self.window_end = self.default_window_end();
    }

    pub fn set_search_query(&mut self, query: String) {
        self.filter = TrackFilter::parse(&query);
        self.search_query = query;
        self.scroll_offset.set(0.0);
        self.recompute_totals();
    }

    /// The parsed filter, or `None` when it matches the whole album catalog.
    pub fn active_filter(&self) -> Option<TrackFilter> {
        if self.filter.is_empty() {
            None
        } else {
            Some(self.filter.clone())
        }
    }

    fn recompute_totals(&mut self) {
        self.total_tracks = self.albums.iter().map(|a| a.track_count).sum();
        self.total_duration_ms = self.albums.iter().map(|a| a.total_duration_ms).sum();
        let trimmed = self.search_query.trim();
        if !trimmed.is_empty() {
            self.status_count_str = format!("{} matching albums", self.albums.len());
            self.status_filter_str = format!("·  Filter: {}", trimmed);
        } else {
            self.status_count_str = format!("{} albums", self.albums.len());
            self.status_filter_str.clear();
        }
        self.status_tracks_str = format!("{} tracks", self.total_tracks);
        self.status_duration_str = format_duration(self.total_duration_ms);
    }

    pub fn recompute_rendered_window(&mut self, format_cfg: &layout::AlbumsFormatConfig) {
        let visible = self.visible_albums();
        self.rendered_window = visible
            .iter()
            .map(|album| RenderedAlbumStrings {
                tile_line1: format_template(&format_cfg.tile_line1, album),
                tile_line2: format_template(&format_cfg.tile_line2, album),
                tile_line3: format_template(&format_cfg.tile_line3, album),
                list_line1: format_template(&format_cfg.list_line1, album),
                list_line2: format_template(&format_cfg.list_line2, album),
                list_details: format_template(&format_cfg.list_details, album),
            })
            .collect();
    }

    pub fn toggle_sort(&mut self, field: AlbumSortField) {
        if self.sort_field == field {
            self.sort_dir = match self.sort_dir {
                SortDirection::Ascending => SortDirection::Descending,
                SortDirection::Descending => SortDirection::Ascending,
            };
        } else {
            self.sort_field = field;
            self.sort_dir = match field {
                AlbumSortField::Year
                | AlbumSortField::TrackCount
                | AlbumSortField::Duration
                | AlbumSortField::DateAdded => SortDirection::Descending,
                _ => SortDirection::Ascending,
            };
        }
        self.sort();
        // Keep the current scroll position: recompute the window for the new
        // ordering instead of snapping to the top, which would leave the screen
        // showing the bottom spacer with no materialized tiles.
        self.window_start = self.window_start.min(self.albums.len());
        self.window_end = self.window_start;
        self.in_flight.clear();
        self.sync_active_in_flight();
        self.failed.clear();
        self.refresh_window();
    }

    pub fn set_view_mode(&mut self, mode: ViewMode) -> bool {
        if self.view_mode == mode {
            return false;
        }
        self.view_mode = mode;
        self.refresh_window()
    }

    /// Number of albums per row for the active view mode.
    fn items_per_row(&self) -> usize {
        match self.view_mode {
            ViewMode::Tile => self.columns.max(1),
            ViewMode::List => 1,
        }
    }

    pub fn row_height(&self) -> f32 {
        match self.view_mode {
            ViewMode::Tile => {
                self.tile_width as f32
                    + component::CATALOG_TILE_META_HEIGHT
                    + component::CATALOG_ROW_SPACING
            }
            ViewMode::List => component::CATALOG_LIST_ROW_HEIGHT,
        }
    }

    fn total_rows(&self) -> usize {
        let per_row = self.items_per_row();
        self.albums.len().div_ceil(per_row)
    }

    fn default_window_end(&self) -> usize {
        let per_row = self.items_per_row();
        let row_h = self.row_height().max(1.0);
        let rows = (DEFAULT_VIEWPORT_HEIGHT / row_h).ceil() as usize + 2;
        (rows * per_row).min(self.albums.len())
    }

    /// Recomputes the materialized window from an absolute scroll offset and
    /// viewport dimensions. Returns `true` when the window changed.
    fn recompute_window(
        &mut self,
        scroll_y: f32,
        viewport_width: f32,
        viewport_height: f32,
    ) -> bool {
        self.scroll_offset.set(scroll_y);
        if viewport_width > 0.0 {
            self.last_viewport_width = viewport_width;
        }
        if viewport_height > 0.0 {
            self.viewport_height = viewport_height;
        }

        let total = self.albums.len();
        if total == 0 {
            let changed = self.window_start != 0 || self.window_end != 0;
            self.window_start = 0;
            self.window_end = 0;
            return changed;
        }

        let old_cols = self.columns;
        if self.view_mode == ViewMode::Tile && self.last_viewport_width > 0.0 {
            self.columns = columns_for_width(self.last_viewport_width, self.tile_width);
        }
        let cols_changed = self.columns != old_cols;

        let per_row = self.items_per_row();
        let row_h = self.row_height().max(1.0);
        let total_rows = self.total_rows();

        let first_row = (scroll_y.max(0.0) / row_h).floor() as usize;
        let visible_rows = ((self.viewport_height / row_h).ceil() as usize + 1).max(1);
        let buffer_rows = visible_rows;

        let start_row = first_row.saturating_sub(buffer_rows);
        let end_row = (first_row + visible_rows + buffer_rows).min(total_rows);

        let new_start = (start_row * per_row).min(total);
        let new_end = (end_row * per_row).min(total);

        if new_start != self.window_start || new_end != self.window_end || cols_changed {
            self.window_start = new_start;
            self.window_end = new_end;

            // Abandon in-flight cover loads for albums that scrolled out of the
            // window. Fast scrolling otherwise launches pipelines for every
            // intermediate window; their late-arriving chunks churn the LRU and
            // evict the covers of the window we actually landed on. Forgetting
            // out-of-window failures lets transient errors retry on return.
            let window_keys: HashSet<String> =
                self.visible_albums().iter().map(cover_key).collect();
            self.in_flight.retain(|k, _| window_keys.contains(k));
            self.sync_active_in_flight();
            self.failed.retain(|k| window_keys.contains(k));

            // Keep the recency of the newly visible covers current.
            self.touch_visible();

            true
        } else {
            false
        }
    }

    pub fn check_viewport(&self, viewport: &iced::widget::scrollable::Viewport) -> bool {
        self.check_scroll_metrics(
            viewport.absolute_offset().y,
            viewport.bounds.width,
            viewport.bounds.height,
        )
    }

    pub fn check_scroll_metrics(
        &self,
        scroll_y: f32,
        viewport_width: f32,
        viewport_height: f32,
    ) -> bool {
        let total = self.albums.len();
        if total == 0 {
            return false;
        }

        let width = if viewport_width > 0.0 {
            viewport_width
        } else {
            self.last_viewport_width
        };
        let height = if viewport_height > 0.0 {
            viewport_height
        } else {
            self.viewport_height
        };

        let new_cols = if self.view_mode == ViewMode::Tile && width > 0.0 {
            columns_for_width(width, self.tile_width)
        } else {
            self.columns
        };

        if self.view_mode == ViewMode::Tile && new_cols != self.columns {
            return true;
        }

        let per_row = match self.view_mode {
            ViewMode::Tile => new_cols.max(1),
            ViewMode::List => 1,
        };
        let row_h = self.row_height().max(1.0);
        let total_rows = total.div_ceil(per_row);

        let first_row = (scroll_y.max(0.0) / row_h).floor() as usize;
        let visible_rows = ((height / row_h).ceil() as usize + 1).max(1);
        let buffer_rows = visible_rows;

        let start_row = first_row.saturating_sub(buffer_rows);
        let end_row = (first_row + visible_rows + buffer_rows).min(total_rows);

        let new_start = (start_row * per_row).min(total);
        let new_end = (end_row * per_row).min(total);

        new_start != self.window_start || new_end != self.window_end
    }

    pub fn on_window_resized(&mut self, width_diff: f32) -> bool {
        if width_diff.abs() > 0.5 && self.last_viewport_width > 0.0 {
            self.last_viewport_width = (self.last_viewport_width + width_diff).max(0.0);
            self.refresh_window()
        } else {
            false
        }
    }

    pub fn refresh_window(&mut self) -> bool {
        let y = self.scroll_offset.get();
        let width = self.last_viewport_width;
        let height = self.viewport_height;
        self.recompute_window(y, width, height)
    }

    pub fn on_scroll(&mut self, viewport: &iced::widget::scrollable::Viewport) -> bool {
        let y = viewport.absolute_offset().y;
        let width = viewport.bounds.width;
        let height = viewport.bounds.height;
        self.recompute_window(y, width, height)
    }

    /// Testable entry point mirroring [`Self::on_scroll`] without an iced viewport.
    #[cfg(test)]
    pub fn on_scroll_metrics(
        &mut self,
        scroll_y: f32,
        viewport_width: f32,
        viewport_height: f32,
    ) -> bool {
        self.recompute_window(scroll_y, viewport_width, viewport_height)
    }

    pub fn window_len(&self) -> usize {
        self.window_end.saturating_sub(self.window_start)
    }

    /// Returns missing covers in the materialized window, prioritized so the
    /// on-screen viewport rows load first, followed by the lower buffer rows
    /// and then the upper buffer rows.
    pub fn get_missing_covers_to_load(&self) -> Vec<(String, i64)> {
        let visible = self.visible_albums();
        if visible.is_empty() {
            return Vec::new();
        }

        let per_row = self.items_per_row();
        let row_h = self.row_height().max(1.0);
        let first_row = (self.scroll_offset.get().max(0.0) / row_h).floor() as usize;
        let visible_rows = ((self.viewport_height / row_h).ceil() as usize + 1).max(1);

        let abs_vp_start = (first_row * per_row).clamp(self.window_start, self.window_end);
        let abs_vp_end =
            ((first_row + visible_rows) * per_row).clamp(abs_vp_start, self.window_end);

        let rel_vp_start = abs_vp_start - self.window_start;
        let rel_vp_end = abs_vp_end - self.window_start;

        let ordered_iter = visible[rel_vp_start..rel_vp_end]
            .iter()
            .chain(visible[rel_vp_end..].iter())
            .chain(visible[..rel_vp_start].iter());

        let mut out = Vec::new();
        for alb in ordered_iter {
            let Some(id) = alb.cover_track_id else {
                continue;
            };
            let is_known = with_cover_key(alb, |key| {
                self.album_covers.contains_key(key)
                    || self.in_flight.contains_key(key)
                    || self.failed.contains(key)
            });
            if !is_known {
                out.push((cover_key(alb), id));
            }
        }
        out
    }

    /// Marks `keys` as in-flight under a fresh request id, which is returned so
    /// the caller can tag the eventual results.
    pub fn mark_loading(&mut self, keys: impl IntoIterator<Item = String>) -> u64 {
        self.next_request_id = self.next_request_id.wrapping_add(1);
        let id = self.next_request_id;
        let now = Instant::now();
        for key in keys {
            self.in_flight.insert(key, (id, now));
        }
        self.sync_active_in_flight();
        id
    }

    pub fn is_in_flight(&self, key: &str) -> bool {
        self.in_flight.contains_key(key)
    }

    /// Releases in-flight keys whose owning request never delivered a result
    /// (e.g. a failed task), so they can be retried. Returns `true` if anything
    /// was released.
    pub fn expire_stale_in_flight(&mut self, max_age: Duration) -> bool {
        let now = Instant::now();
        let before = self.in_flight.len();
        self.in_flight
            .retain(|_, (_, started)| now.saturating_duration_since(*started) < max_age);
        let changed = self.in_flight.len() != before;
        if changed {
            self.sync_active_in_flight();
        }
        changed
    }

    /// Marks every currently visible, cached cover as most recently used using a
    /// zero-allocation stack key lookup and monotonic generation counter.
    pub fn touch_visible(&mut self) {
        if self.album_covers.is_empty() {
            return;
        }
        let start = self.window_start.min(self.albums.len());
        let end = self.window_end.min(self.albums.len()).max(start);
        for alb in &self.albums[start..end] {
            self.lru_clock = self.lru_clock.wrapping_add(1);
            let stamp = self.lru_clock;
            with_cover_key(alb, |key| {
                if let Some(entry) = self.cover_lru.get_mut(key) {
                    *entry = stamp;
                }
            });
        }
    }

    pub fn insert_covers(&mut self, request_id: u64, loaded: Vec<(String, Vec<u8>)>) {
        for (key, bytes) in loaded {
            // Ignore results for keys that are no longer requested.
            let Some(&(owner, _)) = self.in_flight.get(&key) else {
                continue;
            };

            if bytes.is_empty() {
                // A failure only taints the key if it belongs to the current
                // request; a stale abandoned request must not poison a fresh one.
                if owner == request_id {
                    self.in_flight.remove(&key);
                    self.failed.insert(key);
                }
                continue;
            }

            // Successful bytes are always worth keeping, even from a stale task.
            self.in_flight.remove(&key);

            let handle = image::Handle::from_bytes(bytes);
            self.lru_clock = self.lru_clock.wrapping_add(1);
            self.cover_lru.insert(key.clone(), self.lru_clock);
            self.album_covers.insert(key, handle);
        }

        self.sync_active_in_flight();
        self.touch_visible();

        // Windowed virtualization bounds `window_len`, so this cap only evicts
        // covers that have scrolled out of the window.
        let cap = MAX_ALBUM_COVERS.max(self.window_len());
        if self.album_covers.len() > cap {
            let excess = self.album_covers.len() - cap;
            let mut entries: Vec<(u64, String)> = self
                .cover_lru
                .iter()
                .map(|(k, &ts)| (ts, k.clone()))
                .collect();
            entries.sort_unstable_by_key(|(ts, _)| *ts);
            for (_, key) in entries.into_iter().take(excess) {
                self.album_covers.remove(&key);
                self.cover_lru.remove(&key);
            }
        }
    }

    pub fn clear(&mut self) {
        // Replace with empty collections to drop the backing allocations entirely.
        // `.clear()` would retain the heap capacity; we want the memory gone.
        self.albums = Vec::new();
        self.loaded = false;
        self.rendered_window = Vec::new();
        self.failed = HashSet::new();
        self.total_tracks = 0;
        self.total_duration_ms = 0;
        self.scroll_offset.set(0.0);
        self.window_start = 0;
        self.window_end = self.default_window_end();
        self.recompute_totals();
        self.clear_covers();
    }

    pub fn clear_covers(&mut self) {
        // Same reasoning: replace rather than clear so capacity is freed.
        self.album_covers = HashMap::new();
        self.cover_lru = HashMap::new();
        self.in_flight = HashMap::new();
        self.sync_active_in_flight();
    }

    pub fn visible_albums(&self) -> &[AlbumSummary] {
        let start = self.window_start.min(self.albums.len());
        let end = self.window_end.min(self.albums.len()).max(start);
        &self.albums[start..end]
    }

    pub fn len(&self) -> usize {
        self.albums.len()
    }

    pub fn is_empty(&self) -> bool {
        self.albums.is_empty()
    }

    pub fn get_album_cover(&self, album: &AlbumSummary) -> Option<&image::Handle> {
        let artist = album.artist.as_bytes();
        let album_name = album.album.as_bytes();
        let total_len = artist.len() + 1 + album_name.len();

        // Note(Curstantine): fast-path, 1024 byte key from artist/album name.
        if total_len <= 1024 {
            let mut buf = [0u8; 1024];
            buf[..artist.len()].copy_from_slice(artist);
            buf[artist.len()] = 0x1f;
            buf[artist.len() + 1..total_len].copy_from_slice(album_name);
            if let Ok(key) = std::str::from_utf8(&buf[..total_len]) {
                return self.album_covers.get(key);
            }
        }

        let key = cover_key(album);
        self.album_covers.get(&key)
    }

    pub fn view<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        font: impl Into<Font>,
        format_cfg: &'a layout::AlbumsFormatConfig,
    ) -> Element<'a, Message> {
        let font = font.into();

        let search_input = text_input(
            "Search albums... (album:\"…\" artist:… album_artist:… genre:… year:… composer:… label:…)",
            &self.search_query,
        )
        .font(font.family)
        .size(font.px(12.0))
        .on_input(Message::AlbumSearchInputChanged)
        .padding([4, 8])
        .style(styles::search_input_style(theme_cfg))
        .width(Length::Fill);

        let toolbar = container(search_input)
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 0.0,
                right: 16.0,
                bottom: 4.0,
                left: 16.0,
            });

        let header_bar = row![
            super::sort_chip_list(
                theme_cfg,
                font,
                &[
                    ("Title", AlbumSortField::Title),
                    ("Artist", AlbumSortField::Artist),
                    ("Year", AlbumSortField::Year),
                    ("Tracks", AlbumSortField::TrackCount),
                    ("Duration", AlbumSortField::Duration),
                    ("Date added", AlbumSortField::DateAdded),
                ],
                self.sort_field,
                self.sort_dir,
                Message::AlbumSortChanged,
            ),
            Space::new().width(Length::Fill),
            component::view_mode_toggle(
                theme_cfg,
                font,
                self.view_mode,
                Message::SetAlbumsViewMode
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .padding(iced::Padding {
            top: 0.0,
            right: 16.0,
            bottom: 4.0,
            left: 16.0,
        });

        let content_area: Element<'a, Message> = if self.albums.is_empty() {
            if !self.search_query.trim().is_empty() {
                component::empty_state(
                    theme_cfg,
                    font,
                    "No matching albums",
                    "Try adjusting or clearing your search query",
                )
            } else {
                component::empty_state(
                    theme_cfg,
                    font,
                    "No albums indexed",
                    "Scan a folder to populate the album catalog",
                )
            }
        } else {
            match self.view_mode {
                ViewMode::Tile => self.view_tiles(theme_cfg, font, format_cfg),
                ViewMode::List => self.view_list(theme_cfg, font, format_cfg),
            }
        };

        column![toolbar, header_bar, content_area]
            .spacing(4)
            .padding(iced::Padding {
                top: 8.0,
                right: 1.0,
                bottom: 0.0,
                left: 0.0,
            })
            .height(Length::Fill)
            .width(Length::Fill)
            .boxed()
    }

    fn view_tiles<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        font: Font,
        format_cfg: &'a layout::AlbumsFormatConfig,
    ) -> Element<'a, Message> {
        let per_row = self.items_per_row();
        let total_rows = self.total_rows();
        let start_row = self.window_start / per_row;
        let end_row = self.window_end.div_ceil(per_row);
        let row_h = self.row_height();
        let tile_w = self.tile_width as f32;
        let disc_icon_size = (tile_w * 0.32).clamp(32.0, 72.0);

        let mut content = column![].spacing(0).width(Length::Fill);

        let top = start_row as f32 * row_h;
        if top > 0.0 {
            content = content.push(Space::new().height(top).boxed());
        }

        let visible = self.visible_albums();
        for (chunk_idx, chunk) in visible.chunks(per_row).enumerate() {
            let mut tile_row = row![]
                .spacing(component::CATALOG_ROW_SPACING)
                .align_y(Alignment::Start);

            for (item_in_chunk, album) in chunk.iter().enumerate() {
                let win_idx = chunk_idx * per_row + item_in_chunk;
                let abs_idx = self.window_start + win_idx;
                let leading = component::catalog_cover_art(
                    theme_cfg,
                    self.get_album_cover(album),
                    tile_w,
                    theme_cfg.border_radius.md,
                    icons::DISC_SVG,
                    disc_icon_size,
                    theme_cfg.primary,
                    Message::SelectAlbum(album.album.clone()),
                );

                let (line1, line2, line3) = if let Some(cached) = self.rendered_window.get(win_idx)
                {
                    (
                        std::borrow::Cow::Borrowed(cached.tile_line1.as_str()),
                        std::borrow::Cow::Borrowed(cached.tile_line2.as_str()),
                        std::borrow::Cow::Borrowed(cached.tile_line3.as_str()),
                    )
                } else {
                    (
                        std::borrow::Cow::Owned(format_template(&format_cfg.tile_line1, album)),
                        std::borrow::Cow::Owned(format_template(&format_cfg.tile_line2, album)),
                        std::borrow::Cow::Owned(format_template(&format_cfg.tile_line3, album)),
                    )
                };

                tile_row = tile_row.push(
                    component::CatalogTile {
                        theme: theme_cfg,
                        font,
                        tile_width: tile_w,
                        leading,
                        title: line1,
                        mid_left: line2,
                        mid_right: "".into(),
                        bottom_left: line3,
                        bottom_right: "".into(),
                        on_select: Message::SelectAlbum(album.album.clone()),
                        on_play: Message::PlayScope {
                            filter: TrackFilter::album(album.album.as_ref()),
                            name: album.album.clone(),
                            shuffle: false,
                        },
                        on_shuffle: Message::PlayScope {
                            filter: TrackFilter::album(album.album.as_ref()),
                            name: album.album.clone(),
                            shuffle: true,
                        },
                        on_right_press: Some(Message::OpenAlbumContextMenu(abs_idx)),
                    }
                    .view(),
                );
            }

            content = content.push(
                container(tile_row)
                    .height(row_h)
                    .width(Length::Fill)
                    .align_y(Alignment::Start)
                    .boxed(),
            );
        }

        let bottom = total_rows.saturating_sub(end_row) as f32 * row_h;
        if bottom > 0.0 {
            content = content.push(Space::new().height(bottom).boxed());
        }

        let scroll_offset = &self.scroll_offset;
        scrollable(container(content).width(Length::Fill).padding([0, 16]))
            .id(iced::widget::Id::new("albums_scroll"))
            .on_scroll(move |scroll| {
                let y = scroll.viewport.absolute_offset().y;
                scroll_offset.set(y);
                if self.check_viewport(&scroll.viewport) {
                    Some(Message::AlbumsScrolled(scroll.viewport))
                } else {
                    None
                }
            })
            .height(Length::Fill)
            .style(styles::scrollable_style(theme_cfg))
            .boxed()
    }

    fn view_list<'a>(
        &'a self,
        theme_cfg: &'a ThemeConfig,
        font: Font,
        format_cfg: &'a layout::AlbumsFormatConfig,
    ) -> Element<'a, Message> {
        let total_rows = self.albums.len();
        let row_h = component::CATALOG_LIST_ROW_HEIGHT;

        let mut content = column![].spacing(0).width(Length::Fill);

        let top = self.window_start as f32 * row_h;
        if top > 0.0 {
            content = content.push(Space::new().height(top).boxed());
        }

        let visible = self.visible_albums();
        for (win_idx, album) in visible.iter().enumerate() {
            let abs_idx = self.window_start + win_idx;
            let (line1, line2, details) = if let Some(cached) = self.rendered_window.get(win_idx) {
                (
                    std::borrow::Cow::Borrowed(cached.list_line1.as_str()),
                    std::borrow::Cow::Borrowed(cached.list_line2.as_str()),
                    std::borrow::Cow::Borrowed(cached.list_details.as_str()),
                )
            } else {
                (
                    std::borrow::Cow::Owned(format_template(&format_cfg.list_line1, album)),
                    std::borrow::Cow::Owned(format_template(&format_cfg.list_line2, album)),
                    std::borrow::Cow::Owned(format_template(&format_cfg.list_details, album)),
                )
            };

            content = content.push(
                component::CatalogRow {
                    theme: theme_cfg,
                    font,
                    leading: component::cover_art(
                        theme_cfg,
                        self.get_album_cover(album),
                        component::CATALOG_LIST_ART_SIZE,
                        theme_cfg.border_radius.sm,
                        icons::DISC_SVG,
                        20.0,
                        theme_cfg.primary,
                    ),
                    title: line1,
                    subtitle_left: line2,
                    subtitle_right: "".into(),
                    details: if details.is_empty() {
                        None
                    } else {
                        Some((details, "".into()))
                    },
                    on_select: Message::SelectAlbum(album.album.clone()),
                    on_play: Message::PlayScope {
                        filter: TrackFilter::album(album.album.as_ref()),
                        name: album.album.clone(),
                        shuffle: false,
                    },
                    on_shuffle: Message::PlayScope {
                        filter: TrackFilter::album(album.album.as_ref()),
                        name: album.album.clone(),
                        shuffle: true,
                    },
                    on_right_press: Some(Message::OpenAlbumContextMenu(abs_idx)),
                    width: Length::Fill,
                    height: Length::Fixed(row_h),
                }
                .view(),
            );
        }

        let bottom = total_rows.saturating_sub(self.window_end) as f32 * row_h;
        if bottom > 0.0 {
            content = content.push(Space::new().height(bottom).boxed());
        }

        let scroll_offset = &self.scroll_offset;
        scrollable(content)
            .id(iced::widget::Id::new("albums_scroll"))
            .on_scroll(move |scroll| {
                let y = scroll.viewport.absolute_offset().y;
                scroll_offset.set(y);
                if self.check_viewport(&scroll.viewport) {
                    Some(Message::AlbumsScrolled(scroll.viewport))
                } else {
                    None
                }
            })
            .height(Length::Fill)
            .style(styles::scrollable_style(theme_cfg))
            .boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::ArtistsView;
    use cadence_theme::ThemeConfig;
    use layout::{AlbumsFormatConfig, ArtistsFormatConfig};
    use model::{AlbumSummary, ArtistSortField, ArtistSummary};

    fn sample_albums(count: usize) -> Vec<AlbumSummary> {
        (0..count)
            .map(|i| AlbumSummary {
                album: format!("Album {}", i).into(),
                artist: format!("Artist {}", i % 500).into(),
                track_count: 10,
                total_duration_ms: 180_000,
                year: Some(2020),
                cover_track_id: Some(i as i64 + 1),
                added_timestamp: 1_700_000_000 + i as i64,
                year_label: "2020".to_string(),
                tracks_label: "10 tracks".to_string(),
                duration_label: "3:00".to_string(),
            })
            .collect()
    }

    #[test]
    fn test_fast_scroll_abandons_stale_cover_loads() {
        let mut view = AlbumsView::new(ViewMode::List, AlbumSortField::Title);
        view.set_albums(sample_albums(5_000));

        // Begin loading covers for the initial window.
        let initial = view.get_missing_covers_to_load();
        assert!(!initial.is_empty());
        view.mark_loading(initial.iter().map(|(k, _)| k.clone()));
        assert!(!view.in_flight.is_empty());

        // Jump to the bottom: in-flight loads for the abandoned window must be dropped.
        let bottom = 5_000.0 * view.row_height();
        view.on_scroll_metrics(bottom, 1_100.0, 720.0);

        let visible_keys: std::collections::HashSet<String> = view
            .visible_albums()
            .iter()
            .map(|a| format!("{}\u{1f}{}", a.artist, a.album))
            .collect();
        assert!(
            view.in_flight.keys().all(|k| visible_keys.contains(k)),
            "stale in-flight cover loads were not abandoned"
        );

        // The landing window has covers to (re)load.
        assert!(!view.get_missing_covers_to_load().is_empty());

        // Scrolling back to the top must also report missing covers to reload.
        view.on_scroll_metrics(0.0, 1_100.0, 720.0);
        assert!(!view.get_missing_covers_to_load().is_empty());
    }

    #[test]
    fn in_flight_requests_expire_so_they_can_retry() {
        let mut view = AlbumsView::new(ViewMode::List, AlbumSortField::Title);
        view.set_albums(sample_albums(10));

        let to_load = view.get_missing_covers_to_load();
        view.mark_loading(to_load.iter().map(|(k, _)| k.clone()));
        assert!(!view.in_flight.is_empty());

        // A generous age leaves fresh requests alone.
        assert!(!view.expire_stale_in_flight(std::time::Duration::from_secs(60)));
        assert!(!view.in_flight.is_empty());

        // An expired age releases them so they can be requested again.
        assert!(view.expire_stale_in_flight(std::time::Duration::ZERO));
        assert!(view.in_flight.is_empty());
        assert!(!view.get_missing_covers_to_load().is_empty());
    }

    #[test]
    fn stale_failure_does_not_poison_a_new_request() {
        let mut view = AlbumsView::new(ViewMode::List, AlbumSortField::Title);
        view.set_albums(sample_albums(100));

        // A first request owns the visible covers.
        let to_load = view.get_missing_covers_to_load();
        let stale_id = view.mark_loading(to_load.iter().map(|(k, _)| k.clone()));
        let key = to_load[0].0.clone();

        // The album is re-requested under a newer id while still visible.
        let fresh_id = view.mark_loading(vec![key.clone()]);
        assert_ne!(stale_id, fresh_id);

        // The abandoned request fails for that key: it must not poison the fresh one.
        view.insert_covers(stale_id, vec![(key.clone(), Vec::new())]);
        assert!(
            !view.failed.contains(&key),
            "stale failure permanently poisoned the key"
        );
        assert!(view.is_in_flight(&key), "fresh request was wrongly cleared");

        // The fresh request succeeds and caches the cover.
        view.insert_covers(fresh_id, vec![(key.clone(), vec![1u8, 2, 3])]);
        assert!(view.album_covers.contains_key(&key));
        assert!(!view.failed.contains(&key));
    }

    #[test]
    fn sim_fast_scroll_roundtrip_converges() {
        // Mirrors the real-world pattern: user flings down, landing at multiple
        // intermediate offsets, then flings back up. Each step issues cover load
        // requests, some of which succeed, some fail, some arrive out of order.
        let mut view = AlbumsView::new(ViewMode::List, AlbumSortField::Title);
        view.set_albums(sample_albums(2_000));

        let row_h = view.row_height();
        let offsets = [
            0.0,
            200.0 * row_h,
            600.0 * row_h,
            1_200.0 * row_h,
            1_900.0 * row_h,
            1_100.0 * row_h,
            400.0 * row_h,
            0.0,
        ];

        // Store pending batch completions: (request_id, [(key, bytes)])
        struct PendingBatch {
            id: u64,
            covers: Vec<(String, Vec<u8>)>,
        }
        let mut pending: Vec<PendingBatch> = Vec::new();

        fn schedule(view: &mut AlbumsView, step: usize, pending: &mut Vec<PendingBatch>) {
            let missing = view.get_missing_covers_to_load();
            if missing.is_empty() {
                return;
            }
            let req_id = view.mark_loading(missing.iter().map(|(k, _)| k.clone()));
            let covers = missing
                .into_iter()
                .map(|(k, _)| {
                    // Fail 1 in 5 covers artificially to simulate corrupt/missing art
                    let bytes = if (k.len() + step).is_multiple_of(5) {
                        Vec::new()
                    } else {
                        vec![0xFF, 0xD8, 0xFF] // dummy jpeg header
                    };
                    (k, bytes)
                })
                .collect();
            pending.push(PendingBatch { id: req_id, covers });
        }

        // Fling down & up
        for (step, &y) in offsets.iter().enumerate() {
            view.on_scroll_metrics(y, 1_100.0, 720.0);
            schedule(&mut view, step, &mut pending);

            // Periodically deliver some out-of-order responses
            if step % 2 == 1 && !pending.is_empty() {
                let batch = pending.remove(0);
                view.insert_covers(batch.id, batch.covers);
            }
        }

        // Deliver all remaining pending responses
        while let Some(batch) = pending.pop() {
            view.insert_covers(batch.id, batch.covers);
        }

        // The user has rested at offset 0. Now run the idle retry loop: any missing
        // covers in the rest window must converge (either cached or marked failed).
        for _ in 0..10 {
            let missing = view.get_missing_covers_to_load();
            if missing.is_empty() {
                break;
            }
            let req_id = view.mark_loading(missing.iter().map(|(k, _)| k.clone()));
            let covers: Vec<(String, Vec<u8>)> = missing
                .into_iter()
                .map(|(k, _)| (k, vec![0xFF, 0xD8, 0xFF]))
                .collect();
            view.insert_covers(req_id, covers);
        }

        // Terminal invariant: at rest, every visible album's cover is resolved.
        let visible = view.visible_albums();
        assert!(!visible.is_empty());
        for album in visible {
            let key = format!("{}\u{1f}{}", album.artist, album.album);
            assert!(
                view.album_covers.contains_key(&key) || view.failed.contains(&key),
                "cover for visible album '{}' was neither cached nor marked failed",
                key
            );
        }
        assert!(
            view.get_missing_covers_to_load().is_empty(),
            "at rest there should be no missing covers left to load"
        );
    }

    #[test]
    fn test_albums_are_virtualized_not_paginated() {
        for view_mode in [ViewMode::Tile, ViewMode::List] {
            let mut view = AlbumsView::new(view_mode, AlbumSortField::Title);
            let albums = sample_albums(2_000);
            view.set_albums(albums);

            // Before any scroll, the initial slice is bounded.
            assert_eq!(view.window_start, 0);
            assert!(view.window_len() < 200, "window_len={}", view.window_len());

            // Recomputing with a viewport scrolled to the bottom keeps the window bounded.
            let bottom = 2_000.0 * view.row_height();
            view.on_scroll_metrics(bottom, 1_100.0, 720.0);
            assert!(view.window_len() < 200, "window_len={}", view.window_len());
            assert!(view.window_end <= 2_000);
            assert!(view.window_start > 0);

            // And visible_albums() matches the window.
            assert_eq!(view.visible_albums().len(), view.window_len());
        }
    }

    #[test]
    fn test_album_and_artist_views_render_sliced() {
        let theme_cfg = ThemeConfig::default();

        let albums_list: Vec<AlbumSummary> = (0..120)
            .map(|i| AlbumSummary {
                album: format!("Album {}", i).into(),
                artist: format!("Artist {}", i).into(),
                track_count: 10,
                total_duration_ms: 180_000,
                year: Some(2020),
                cover_track_id: None,
                added_timestamp: 1700000000 + i as i64,
                year_label: "2020".to_string(),
                tracks_label: "10 tracks".to_string(),
                duration_label: "3:00".to_string(),
            })
            .collect();

        let artists_list: Vec<ArtistSummary> = (0..120)
            .map(|i| ArtistSummary {
                artist: format!("Artist {}", i).into(),
                track_count: 5,
                album_count: 1,
                stats_label: "1 albums • 5 tracks".to_string(),
            })
            .collect();

        // Sliced view for albums (first 60 items)
        let albums_fmt = AlbumsFormatConfig::default();
        let artists_fmt = ArtistsFormatConfig::default();

        let mut albums_view_tile = AlbumsView::new(ViewMode::Tile, AlbumSortField::Title);
        albums_view_tile.set_albums(albums_list.clone());
        let _album_tile = albums_view_tile.view(&theme_cfg, iced::Font::DEFAULT, &albums_fmt);

        let mut albums_view_list = AlbumsView::new(ViewMode::List, AlbumSortField::Title);
        albums_view_list.set_albums(albums_list);
        let _album_list = albums_view_list.view(&theme_cfg, iced::Font::DEFAULT, &albums_fmt);

        // Sliced view for artists (first 60 items)
        let mut artists_view_tile = ArtistsView::new(ViewMode::Tile, ArtistSortField::Artist);
        artists_view_tile.set_artists(artists_list.clone());
        let _artist_tile = artists_view_tile.view(&theme_cfg, iced::Font::DEFAULT, &artists_fmt);

        let mut artists_view_list = ArtistsView::new(ViewMode::List, ArtistSortField::Artist);
        artists_view_list.set_artists(artists_list);
        let _artist_list = artists_view_list.view(&theme_cfg, iced::Font::DEFAULT, &artists_fmt);
    }

    #[test]
    fn test_scroll_messages_variants() {
        fn check_message(_m: Message) {}
        check_message(Message::NextTrack);
    }

    #[test]
    fn test_albums_window_resize_rebuilds_columns() {
        let mut albums_view = AlbumsView::new(ViewMode::Tile, AlbumSortField::Title);
        let albums_list = sample_albums(100);
        albums_view.set_albums(albums_list);

        // Initial layout at 800px width
        assert!(albums_view.on_scroll_metrics(0.0, 800.0, 600.0));
        let initial_cols = albums_view.columns;
        assert_eq!(initial_cols, 5);

        // At the exact same scroll position (0.0), resizing window to 1400px width
        // must report that the viewport changed without any scrolling.
        assert!(albums_view.check_scroll_metrics(0.0, 1400.0, 600.0));
        assert!(albums_view.on_scroll_metrics(0.0, 1400.0, 600.0));
        assert_eq!(albums_view.columns, 8);

        // A tiny scroll that doesn't change visible rows or columns should return false
        assert!(!albums_view.check_scroll_metrics(2.0, 1400.0, 600.0));

        // on_window_resized updates last_viewport_width and rebuilds window
        assert!(albums_view.on_window_resized(-600.0));
        assert_eq!(albums_view.columns, 5);
    }

    #[test]
    fn test_albums_scroll_state_persists_across_cover_clearing() {
        let mut albums_view = AlbumsView::new(ViewMode::Tile, AlbumSortField::Title);
        let albums_list = sample_albums(100);
        albums_view.set_albums(albums_list);
        assert_eq!(albums_view.scroll_offset.get(), 0.0);

        // Simulate scrolling down
        albums_view.on_scroll_metrics(1500.0, 1000.0, 800.0);
        assert_eq!(albums_view.scroll_offset.get(), 1500.0);
        assert!(albums_view.window_start > 0);

        // Clearing covers (e.g. cache flush) should NOT wipe out the scroll offset
        albums_view.clear_covers();
        assert_eq!(albums_view.scroll_offset.get(), 1500.0);

        // Refreshing window keeps window matching scroll_offset
        albums_view.refresh_window();
        assert_eq!(albums_view.scroll_offset.get(), 1500.0);

        // But full clear() resets scroll
        albums_view.clear();
        assert_eq!(albums_view.scroll_offset.get(), 0.0);
        assert_eq!(albums_view.window_start, 0);
    }

    #[test]
    fn test_albums_view_component_state() {
        let mut albums_view = AlbumsView::new(ViewMode::Tile, AlbumSortField::Title);
        assert!(albums_view.is_empty());
        assert_eq!(albums_view.len(), 0);
        assert_eq!(albums_view.tile_width, 140);
        albums_view.set_tile_width(180);
        assert_eq!(albums_view.tile_width, 180);

        let albums_list: Vec<AlbumSummary> = (0..50)
            .map(|i| AlbumSummary {
                album: format!("Album {}", i).into(),
                artist: format!("Artist {}", i).into(),
                track_count: 10,
                total_duration_ms: 180_000,
                year: Some(2020),
                cover_track_id: None,
                added_timestamp: 1700000000 + i as i64,
                year_label: "2020".to_string(),
                tracks_label: "10 tracks".to_string(),
                duration_label: "3:00".to_string(),
            })
            .collect();
        albums_view.set_albums(albums_list);
        assert!(!albums_view.is_empty());
        assert_eq!(albums_view.len(), 50);

        albums_view.toggle_sort(AlbumSortField::Title);
        albums_view.set_view_mode(ViewMode::List);

        albums_view.clear();
        assert!(albums_view.is_empty());
        assert_eq!(albums_view.len(), 0);
        assert!(albums_view.album_covers.is_empty());
        assert!(albums_view.cover_lru.is_empty());

        let theme_cfg = ThemeConfig::default();
        let albums_fmt = AlbumsFormatConfig::default();
        let _rendered = albums_view.view(&theme_cfg, iced::Font::DEFAULT, &albums_fmt);
    }

    #[test]
    fn test_get_album_cover_lookup() {
        let mut view = AlbumsView::new(ViewMode::Tile, AlbumSortField::Title);

        let long_artist = "A".repeat(600);
        let long_album = "B".repeat(600);
        let test_cases = vec![
            ("Artist 1", "Album 1"),
            ("宇多田ヒカル", "First Love"),
            ("周杰伦", "范特西"),
            ("아이유 🎵", "Palette ✨"),
            (long_artist.as_str(), long_album.as_str()), // > 1024 bytes fallback
        ];

        let mut summaries = Vec::new();
        for (i, (artist, album)) in test_cases.into_iter().enumerate() {
            let key = format!("{}\u{1f}{}", artist, album);
            // Create 1x1 RGBA dummy image
            let handle = iced::widget::image::Handle::from_rgba(1, 1, vec![255, 0, 0, 255]);
            view.album_covers.insert(key, handle);

            summaries.push(AlbumSummary {
                album: album.into(),
                artist: artist.into(),
                track_count: 1,
                total_duration_ms: 60_000,
                year: Some(2024),
                cover_track_id: Some(i as i64 + 1),
                added_timestamp: 0,
                year_label: "2024".to_string(),
                tracks_label: "1 track".to_string(),
                duration_label: "1:00".to_string(),
            });
        }

        // Verify all covers resolve correctly via get_album_cover
        for summary in &summaries {
            assert!(
                view.get_album_cover(summary).is_some(),
                "Cover lookup failed for artist='{}', album='{}'",
                summary.artist,
                summary.album
            );
        }

        // Verify missing cover returns None
        let missing_summary = AlbumSummary {
            album: "Nonexistent".into(),
            artist: "Nobody".into(),
            track_count: 1,
            total_duration_ms: 60_000,
            year: None,
            cover_track_id: None,
            added_timestamp: 0,
            year_label: "".to_string(),
            tracks_label: "1 track".to_string(),
            duration_label: "1:00".to_string(),
        };
        assert!(view.get_album_cover(&missing_summary).is_none());
    }

    #[test]
    fn test_albums_search_state_and_empty_results() {
        let mut view = AlbumsView::new(ViewMode::Tile, AlbumSortField::Title);
        assert!(view.active_filter().is_none());
        assert_eq!(view.status_count_str, "0 albums");
        assert!(view.status_filter_str.is_empty());

        view.set_search_query("genre:Jazz year:1959".to_string());
        let filter = view.active_filter().expect("filter should be active");
        assert_eq!(filter.genre.as_deref(), Some("Jazz"));
        assert_eq!(filter.year, Some(1959));
        assert_eq!(view.status_count_str, "0 matching albums");
        assert_eq!(view.status_filter_str, "·  Filter: genre:Jazz year:1959");

        // Rendering with 0 matching albums still renders cleanly without panicking.
        let theme_cfg = ThemeConfig::default();
        let albums_fmt = AlbumsFormatConfig::default();
        let _ = view.view(&theme_cfg, iced::Font::DEFAULT, &albums_fmt);

        // Clearing query restores unfiltered status labels.
        view.set_search_query(String::new());
        assert!(view.active_filter().is_none());
        assert_eq!(view.status_count_str, "0 albums");
        assert!(view.status_filter_str.is_empty());
    }
}
