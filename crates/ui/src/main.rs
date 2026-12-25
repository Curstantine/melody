#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod layout_view;
mod message;
mod shell;
mod tray;
mod views;

use app::App;
use iced::Size;
use tracing::info;

use config::{AppConfig, AppState};

#[cfg(feature = "tracy")]
#[global_allocator]
static GLOBAL: tracy_client::ProfiledAllocator<std::alloc::System> =
    tracy_client::ProfiledAllocator::new(std::alloc::System, 100);

fn main() -> iced::Result {
    updater::init();
    path::init_app_start_time();

    cfg_select! {
        feature = "tracy" => {
            use tracing_subscriber::layer::SubscriberExt;
            use tracing_subscriber::util::SubscriberInitExt;

            let _ = tracing_subscriber::registry()
                .with(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
                )
                .with(tracing_subscriber::fmt::layer())
                .with(tracing_tracy::TracyLayer::default())
                .try_init();

            info!(
                "Tracy profiler integration initialized (with ProfiledAllocator for memory tracking)"
            );
        }
        _ => {
            use tracing_subscriber::EnvFilter;
            let _ = tracing_subscriber::fmt()
                .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
                .try_init();
        }
    };

    let _single_instance = match cadence_window::single_instance::acquire(path::app_name()) {
        cadence_window::single_instance::AcquireOutcome::Primary { guard, activations } => {
            cadence_window::single_instance::install_activation_receiver(activations);
            Some(guard)
        }
        cadence_window::single_instance::AcquireOutcome::Secondary => {
            info!("Another instance of Melody is already running; activated existing window");
            return Ok(());
        }
        cadence_window::single_instance::AcquireOutcome::Unavailable => None,
    };

    let state = AppState::load();
    let config = AppConfig::load();
    let app_config = config.clone();
    let app_state = state.clone();

    let mut builder = iced::daemon(
        move || App::new_with(app_config.clone(), app_state.clone()),
        App::update,
        App::view,
    )
    .title(App::title)
    .theme(App::theme)
    .subscription(App::subscription);

    if let Some(ref font_name) = config.fonts.ui.family {
        info!("Setting ui font from saved config to: {font_name}");
        builder = builder.default_font(config.fonts.ui.iced_font());
    }

    builder.run()
}

pub fn build_window_settings(
    config: &AppConfig,
    width: f32,
    height: f32,
) -> iced::window::Settings {
    let app_icon =
        iced::window::icon::from_file_data(include_bytes!("../../../assets/melody.png"), None).ok();

    cadence_window::build_window_settings(cadence_window::WindowSettingsOptions {
        size: Size::new(width, height),
        min_size: Some(Size::new(
            config::WINDOW_MIN_WIDTH,
            config::WINDOW_MIN_HEIGHT,
        )),
        icon: app_icon,
        custom_titlebar: config.custom_titlebar,
        exit_on_close_request: false,
        application_id: Some(path::app_name().to_string()),
    })
}
