//! The window: the title bar, the sidebar, the tabs of the receiver on
//! screen, and the status bar.

mod connect;
mod empty_state;
mod message_setup;
pub mod overview;
pub mod receiver;
pub mod recording;
mod sidebar;
mod status_bar;
pub mod sync;
mod tab;
mod workspace;

pub use workspace::Workspace;
