//! Receiver data shared by every input source.
//!
//! Bytes from a receiver or a `.ubx` file go through three steps here:
//!
//! 1. [`frame::FrameReader`] splits the byte stream into UBX, NMEA, and RTCM
//!    frames.
//! 2. [`msg::decode`] turns a UBX frame into a typed [`msg::Message`].
//! 3. [`state::ReceiverState`] gives each frame to the stores that want it.
//!    A store holds what one feature shows.
//!
//! This crate has no UI code and does no IO, so all of it can be tested
//! without a window or a receiver. `docs/ARCHITECTURE.md` says which file
//! belongs to which feature.

pub mod cfg_keys;
pub mod frame;
pub mod msg;
pub mod playback;
pub mod ring;
pub mod state;
pub mod time;
pub mod time_index;
pub mod ubx;
