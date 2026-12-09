//! Receiver data shared by every input source.
//!
//! A source (a recorded `.ubx` file now, a serial port later) produces UBX
//! frames. [`state::ReceiverState`] turns them into the values the views show.
//! This crate has no UI code, so the decoding can be tested without a window.

pub mod nav;
pub mod playback;
pub mod state;
pub mod ubx;
