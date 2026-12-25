pub mod albums;
pub mod artists;
pub mod library;
pub mod now_playing;
pub mod playlists;
pub mod settings;
#[allow(dead_code)]
pub mod status_bar;

use iced::widget::{Space, Widget, row};
use iced::{Alignment, Element};

use cadence_component::{button, icons, styles, text};
use cadence_definitions::SortDirection;
use cadence_font::Font;
use cadence_theme::ThemeConfig;

pub use albums::AlbumsView;
pub use artists::ArtistsView;
pub use cadence_component::{ScrollOffset, collapsible_size};
pub use library::LibraryView;
pub use now_playing::{BlurredBackdrop, NowPlayingView};
pub use playlists::PlaylistsView;
pub use settings::SettingsView;
#[allow(unused_imports)]
pub use status_bar::{StatusBar, StatusBarContext};

/// A row of sort chips without a leading `"Sort:"` label.
pub fn sort_chip_list<'a, T: Copy + PartialEq, M: Clone + 'static>(
    theme_cfg: &'a ThemeConfig,
    font: impl Into<Font>,
    options: &[(&'a str, T)],
    active_field: T,
    sort_dir: SortDirection,
    on_press: impl Fn(T) -> M,
) -> Element<'a, M> {
    let font = font.into();
    let mut sort_row = row![].spacing(4).align_y(Alignment::Center);

    for &(label, field) in options {
        let is_active = active_field == field;
        let text_color = if is_active {
            theme_cfg.primary
        } else {
            theme_cfg.text_muted
        };

        let content: Element<'a, M> = if is_active {
            let sort_icon_svg = match sort_dir {
                SortDirection::Ascending => icons::CHEVRON_UP_SVG,
                SortDirection::Descending => icons::CHEVRON_DOWN_SVG,
            };
            row![
                text(font, label).size(font.px(11.0)).color(text_color),
                Space::new().width(3),
                icons::icon(sort_icon_svg, 11.0, text_color),
            ]
            .align_y(Alignment::Center)
            .boxed()
        } else {
            text(font, label)
                .size(font.px(11.0))
                .color(text_color)
                .boxed()
        };

        let chip = button(content)
            .padding([3, 6])
            .style(styles::ghost_button(theme_cfg, is_active))
            .on_press(on_press(field))
            .boxed();

        sort_row = sort_row.push(chip);
    }

    sort_row.boxed()
}
