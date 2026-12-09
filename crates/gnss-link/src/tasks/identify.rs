//! Asks the receiver which module and firmware it is.
//!
//! Owner: the connect slice.
//!
//! The answer is a MON-VER message. It goes into the state like every other
//! frame, so the views read it from `state.device`.

use std::time::Duration;

use gnss_core::msg::Message;
use gnss_core::state::FrameCx;
use gnss_core::ubx::{self, MessageKey};

use crate::task::{LinkIo, LinkTask, TaskState};

const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct Identify;

impl LinkTask for Identify {
    fn name(&self) -> &'static str {
        "Identify receiver"
    }

    fn start(&mut self, io: &mut dyn LinkIo) -> TaskState {
        match io.send(&ubx::encode(MessageKey::MON_VER, &[])) {
            Ok(()) => TaskState::Running,
            Err(error) => TaskState::Failed(error.to_string()),
        }
    }

    fn on_frame(&mut self, cx: &FrameCx, _io: &mut dyn LinkIo) -> TaskState {
        match cx.msg {
            Message::MonVer(_) => TaskState::Done,
            _ => TaskState::Running,
        }
    }

    fn on_tick(&mut self, since_start: Duration, _io: &mut dyn LinkIo) -> TaskState {
        if since_start > ANSWER_TIMEOUT {
            TaskState::Failed("The receiver did not answer the MON-VER poll.".to_owned())
        } else {
            TaskState::Running
        }
    }
}
