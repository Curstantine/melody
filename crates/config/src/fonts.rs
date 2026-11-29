use serde::{Deserialize, Serialize};

pub const DEFAULT_LYRICS_FONT_SIZE: u16 = 15;
pub const MIN_LYRICS_FONT_SIZE: u16 = 11;
pub const MAX_LYRICS_FONT_SIZE: u16 = 28;

pub type UiFontSlot = cadence_font::FontSlot;
pub type LyricsFontSlot =
    cadence_font::FontSlot<DEFAULT_LYRICS_FONT_SIZE, MIN_LYRICS_FONT_SIZE, MAX_LYRICS_FONT_SIZE>;

/// Persisted UI and lyrics typography preferences backed by [`cadence_font::FontSlot`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FontConfig {
    #[serde(default)]
    pub ui: UiFontSlot,
    #[serde(default)]
    pub lyrics: LyricsFontSlot,
}

impl FontConfig {
    pub fn new(ui: Option<String>, lyrics: Option<String>, ui_size: u16, lyrics_size: u16) -> Self {
        Self {
            ui: UiFontSlot::new(ui, ui_size),
            lyrics: LyricsFontSlot::new(lyrics, lyrics_size),
        }
    }
}
