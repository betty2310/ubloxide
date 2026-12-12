//! The window: the title bar, the sidebar, the panes and their tabs, and
//! the status bar.

mod connect;
mod empty_state;
mod layout;
mod message_setup;
pub mod overview;
mod panes;
pub mod receiver;
pub mod recording;
mod reset;
mod settings_dialog;
mod sidebar;
mod status_bar;
pub mod sync;
mod tab;
mod toasts;
mod update;
mod workspace;

pub use tab::bind_keys;
pub use workspace::{CheckForUpdates, OpenRecording, OpenSettings, Workspace};
