pub mod installer;
mod local_ipc;
pub mod manager;
pub mod manifest;
pub mod runtime;
pub mod types;

pub use manager::PluginManager;
pub use manifest::{ExtensionManifest, ExtensionOrigin, ExtensionSnapshot, ExtensionStatus};
pub use melody_extension_sdk::{
    ABI_VERSION, ExtensionConfigEntry, ExtensionPermission, SelectChoice, SettingKind,
    SettingOption, SettingValue, SettingsMap,
};
pub use runtime::ExtensionActionOutcome;
pub use types::{PlayerAction, TrackMetadata};
