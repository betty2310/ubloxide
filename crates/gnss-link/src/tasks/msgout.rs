//! Turns on every UBX and NMEA output message, and puts the old
//! configuration back.
//!
//! Stub. Owner: the message setup slice. The task must:
//!
//! 1. Send CFG-VALGET with a wildcard on the CFG-MSGOUT group, to list the
//!    output keys that this firmware has, with their RAM values.
//! 2. Keep those values, so that [`RestoreMessages`] can put them back.
//! 3. Send CFG-VALSET, RAM layer only, to set each output on the active
//!    port to once per epoch, and wait for ACK-ACK.
//!
//! The F9P (HPG firmware) and the F9K (LAP firmware) have different keys.

use crate::task::{LinkIo, LinkTask, TaskState};

#[derive(Debug, Default)]
pub struct EnableAllMessages;

impl LinkTask for EnableAllMessages {
    fn name(&self) -> &'static str {
        "Turn on all messages"
    }

    fn start(&mut self, _io: &mut dyn LinkIo) -> TaskState {
        TaskState::Failed("This build cannot set the output messages yet.".to_owned())
    }
}

#[derive(Debug, Default)]
pub struct RestoreMessages;

impl LinkTask for RestoreMessages {
    fn name(&self) -> &'static str {
        "Restore output messages"
    }

    fn start(&mut self, _io: &mut dyn LinkIo) -> TaskState {
        TaskState::Failed("This build cannot set the output messages yet.".to_owned())
    }
}
