//! UBX-ACK-ACK (0x05 0x01) and UBX-ACK-NAK (0x05 0x00): the receiver's
//! answer to a configuration message.

use super::{Describe, Field};
use crate::ubx::MessageKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ack {
    /// True for ACK-ACK, false for ACK-NAK.
    pub accepted: bool,
    /// The message that the receiver answers.
    pub request: MessageKey,
}

impl Ack {
    pub fn decode(p: &[u8], accepted: bool) -> Option<Self> {
        let &[class, id, ..] = p else {
            return None;
        };
        Some(Self {
            accepted,
            request: MessageKey::new(class, id),
        })
    }
}

impl Describe for Ack {
    fn fields(&self) -> Vec<Field> {
        let name = self.request.name().unwrap_or("unknown");
        vec![
            Field::new("clsID", format!("0x{:02X}", self.request.class)),
            Field::new("msgID", format!("0x{:02X} ({name})", self.request.id)),
        ]
    }
}
