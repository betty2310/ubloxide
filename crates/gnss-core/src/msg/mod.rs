//! Typed UBX messages. Each message has its own file with its decoder.
//!
//! Field offsets follow the u-blox F9 interface descriptions. A decoder
//! returns None when the payload is shorter than the fields it reads.
//!
//! Every message of the MVP already has a file, a [`Message`] variant, and a
//! line in [`decode`]. To add fields, change only the file of that message.

mod bytes;
mod gnss;

pub mod ack;
pub mod cfg_val;
pub mod mon_rf;
pub mod mon_span;
pub mod mon_txbuf;
pub mod mon_ver;
pub mod nav_clock;
pub mod nav_hpposllh;
pub mod nav_pvt;
pub mod nav_sat;
pub mod nav_sig;
pub mod nav_status;
pub mod rxm_rawx;
pub mod sec_sig;
pub mod sec_siglog;

pub use ack::Ack;
pub use cfg_val::CfgValGet;
pub use gnss::Gnss;
pub use mon_rf::MonRf;
pub use mon_span::MonSpan;
pub use mon_txbuf::MonTxBuf;
pub use mon_ver::MonVer;
pub use nav_clock::NavClock;
pub use nav_hpposllh::NavHpPosLlh;
pub use nav_pvt::{CarrierSolution, FixType, NavPvt};
pub use nav_sat::{NavSat, SatInfo};
pub use nav_sig::NavSig;
pub use nav_status::NavStatus;
pub use rxm_rawx::RxmRawx;
pub use sec_sig::SecSig;
pub use sec_siglog::SecSigLog;

use crate::frame::Frame;
use crate::ubx::MessageKey;

/// One decoded field, for the message monitor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: &'static str,
    /// The value with its unit, such as "1.25 m".
    pub value: String,
}

impl Field {
    pub fn new(name: &'static str, value: impl ToString) -> Self {
        Self {
            name,
            value: value.to_string(),
        }
    }
}

/// Lists the fields of a message for the message monitor.
pub trait Describe {
    /// The decoded fields in the order of the interface description. The
    /// default is no fields; the monitor then shows the raw bytes.
    fn fields(&self) -> Vec<Field> {
        Vec::new()
    }
}

/// A decoded frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    NavPvt(NavPvt),
    NavHpPosLlh(NavHpPosLlh),
    NavSat(NavSat),
    NavSig(NavSig),
    NavStatus(NavStatus),
    NavClock(NavClock),
    RxmRawx(RxmRawx),
    MonRf(MonRf),
    MonSpan(MonSpan),
    MonTxBuf(MonTxBuf),
    MonVer(MonVer),
    SecSig(SecSig),
    SecSigLog(SecSigLog),
    Ack(Ack),
    CfgValGet(CfgValGet),
    /// A frame that has no decoder: NMEA, RTCM, and other UBX messages.
    Undecoded,
    /// A UBX message whose decoder rejected the payload.
    Malformed,
}

/// Decodes a frame. This never fails: a frame with no decoder is
/// [`Message::Undecoded`].
pub fn decode(frame: &Frame) -> Message {
    let Some(key) = frame.ubx_key() else {
        return Message::Undecoded;
    };
    let p = frame.payload();
    let decoded = match key {
        MessageKey::NAV_PVT => NavPvt::decode(p).map(Message::NavPvt),
        MessageKey::NAV_HPPOSLLH => NavHpPosLlh::decode(p).map(Message::NavHpPosLlh),
        MessageKey::NAV_SAT => NavSat::decode(p).map(Message::NavSat),
        MessageKey::NAV_SIG => NavSig::decode(p).map(Message::NavSig),
        MessageKey::NAV_STATUS => NavStatus::decode(p).map(Message::NavStatus),
        MessageKey::NAV_CLOCK => NavClock::decode(p).map(Message::NavClock),
        MessageKey::RXM_RAWX => RxmRawx::decode(p).map(Message::RxmRawx),
        MessageKey::MON_RF => MonRf::decode(p).map(Message::MonRf),
        MessageKey::MON_SPAN => MonSpan::decode(p).map(Message::MonSpan),
        MessageKey::MON_TXBUF => MonTxBuf::decode(p).map(Message::MonTxBuf),
        MessageKey::MON_VER => MonVer::decode(p).map(Message::MonVer),
        MessageKey::SEC_SIG => SecSig::decode(p).map(Message::SecSig),
        MessageKey::SEC_SIGLOG => SecSigLog::decode(p).map(Message::SecSigLog),
        MessageKey::ACK_ACK => Ack::decode(p, true).map(Message::Ack),
        MessageKey::ACK_NAK => Ack::decode(p, false).map(Message::Ack),
        MessageKey::CFG_VALGET => CfgValGet::decode(p).map(Message::CfgValGet),
        _ => return Message::Undecoded,
    };
    decoded.unwrap_or(Message::Malformed)
}

impl Message {
    /// The decoded fields, or an empty list when there is no decoder yet.
    pub fn fields(&self) -> Vec<Field> {
        match self {
            Self::NavPvt(m) => m.fields(),
            Self::NavHpPosLlh(m) => m.fields(),
            Self::NavSat(m) => m.fields(),
            Self::NavSig(m) => m.fields(),
            Self::NavStatus(m) => m.fields(),
            Self::NavClock(m) => m.fields(),
            Self::RxmRawx(m) => m.fields(),
            Self::MonRf(m) => m.fields(),
            Self::MonSpan(m) => m.fields(),
            Self::MonTxBuf(m) => m.fields(),
            Self::MonVer(m) => m.fields(),
            Self::SecSig(m) => m.fields(),
            Self::SecSigLog(m) => m.fields(),
            Self::Ack(m) => m.fields(),
            Self::CfgValGet(m) => m.fields(),
            Self::Undecoded | Self::Malformed => Vec::new(),
        }
    }
}
