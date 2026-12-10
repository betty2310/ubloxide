//! UBX message identity and encoding: `B5 62 class id len_lo len_hi payload ck_a ck_b`.

pub const SYNC: [u8; 2] = [0xB5, 0x62];
/// Sync (2) + class (1) + id (1) + length (2).
pub const HEADER_LEN: usize = 6;
pub const CHECKSUM_LEN: usize = 2;

/// Identifies a UBX message type by its class and ID bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MessageKey {
    pub class: u8,
    pub id: u8,
}

impl MessageKey {
    pub const NAV_STATUS: Self = Self::new(0x01, 0x03);
    pub const NAV_PVT: Self = Self::new(0x01, 0x07);
    pub const NAV_HPPOSLLH: Self = Self::new(0x01, 0x14);
    pub const NAV_CLOCK: Self = Self::new(0x01, 0x22);
    pub const NAV_SAT: Self = Self::new(0x01, 0x35);
    pub const NAV_SIG: Self = Self::new(0x01, 0x43);
    pub const RXM_SFRBX: Self = Self::new(0x02, 0x13);
    pub const RXM_RAWX: Self = Self::new(0x02, 0x15);
    pub const ACK_NAK: Self = Self::new(0x05, 0x00);
    pub const ACK_ACK: Self = Self::new(0x05, 0x01);
    pub const CFG_VALSET: Self = Self::new(0x06, 0x8A);
    pub const CFG_VALGET: Self = Self::new(0x06, 0x8B);
    pub const MON_VER: Self = Self::new(0x0A, 0x04);
    pub const MON_TXBUF: Self = Self::new(0x0A, 0x08);
    pub const MON_SPAN: Self = Self::new(0x0A, 0x31);
    pub const MON_RF: Self = Self::new(0x0A, 0x38);
    pub const SEC_SIG: Self = Self::new(0x27, 0x09);
    pub const SEC_SIGLOG: Self = Self::new(0x27, 0x10);

    pub const fn new(class: u8, id: u8) -> Self {
        Self { class, id }
    }

    /// The u-blox name, such as "NAV-PVT", or None for a type this table
    /// does not list yet.
    pub fn name(self) -> Option<&'static str> {
        let name = match (self.class, self.id) {
            (0x01, 0x01) => "NAV-POSECEF",
            (0x01, 0x02) => "NAV-POSLLH",
            (0x01, 0x03) => "NAV-STATUS",
            (0x01, 0x04) => "NAV-DOP",
            (0x01, 0x07) => "NAV-PVT",
            (0x01, 0x09) => "NAV-ODO",
            (0x01, 0x11) => "NAV-VELECEF",
            (0x01, 0x12) => "NAV-VELNED",
            (0x01, 0x13) => "NAV-HPPOSECEF",
            (0x01, 0x14) => "NAV-HPPOSLLH",
            (0x01, 0x20) => "NAV-TIMEGPS",
            (0x01, 0x21) => "NAV-TIMEUTC",
            (0x01, 0x22) => "NAV-CLOCK",
            (0x01, 0x23) => "NAV-TIMEGLO",
            (0x01, 0x24) => "NAV-TIMEBDS",
            (0x01, 0x25) => "NAV-TIMEGAL",
            (0x01, 0x26) => "NAV-TIMELS",
            (0x01, 0x27) => "NAV-TIMEQZSS",
            (0x01, 0x32) => "NAV-SBAS",
            (0x01, 0x34) => "NAV-ORB",
            (0x01, 0x35) => "NAV-SAT",
            (0x01, 0x36) => "NAV-COV",
            (0x01, 0x3B) => "NAV-SVIN",
            (0x01, 0x3C) => "NAV-RELPOSNED",
            (0x01, 0x43) => "NAV-SIG",
            (0x01, 0x61) => "NAV-EOE",
            (0x02, 0x13) => "RXM-SFRBX",
            (0x02, 0x14) => "RXM-MEASX",
            (0x02, 0x15) => "RXM-RAWX",
            (0x05, 0x00) => "ACK-NAK",
            (0x05, 0x01) => "ACK-ACK",
            (0x06, 0x8A) => "CFG-VALSET",
            (0x06, 0x8B) => "CFG-VALGET",
            (0x0A, 0x02) => "MON-IO",
            (0x0A, 0x04) => "MON-VER",
            (0x0A, 0x06) => "MON-MSGPP",
            (0x0A, 0x07) => "MON-RXBUF",
            (0x0A, 0x08) => "MON-TXBUF",
            (0x0A, 0x09) => "MON-HW",
            (0x0A, 0x0B) => "MON-HW2",
            (0x0A, 0x31) => "MON-SPAN",
            (0x0A, 0x36) => "MON-COMMS",
            (0x0A, 0x37) => "MON-HW3",
            (0x0A, 0x38) => "MON-RF",
            (0x0A, 0x39) => "MON-SYS",
            (0x0D, 0x01) => "TIM-TP",
            (0x10, 0x10) => "ESF-STATUS",
            (0x27, 0x03) => "SEC-UNIQID",
            (0x27, 0x09) => "SEC-SIG",
            (0x27, 0x10) => "SEC-SIGLOG",
            (0x01, 0x17) => "NAV-PVAT",
            (0x01, 0x05) => "NAV-ATT",
            (0x02, 0x32) => "RXM-RTCM",
            (0x02, 0x34) => "RXM-COR",
            (0x02, 0x59) => "RXM-RLM",
            (0x02, 0x72) => "RXM-SPARTN",
            (0x04, 0x00) => "INF-ERROR",
            (0x04, 0x01) => "INF-WARNING",
            (0x04, 0x02) => "INF-NOTICE",
            (0x04, 0x03) => "INF-TEST",
            (0x04, 0x04) => "INF-DEBUG",
            (0x06, 0x8C) => "CFG-VALDEL",
            (0x10, 0x02) => "ESF-MEAS",
            (0x10, 0x03) => "ESF-RAW",
            (0x10, 0x14) => "ESF-ALG",
            (0x10, 0x15) => "ESF-INS",
            (0x0D, 0x03) => "TIM-TM2",
            (0x0D, 0x06) => "TIM-VRFY",
            // A ZED-F9P with HPG 1.51 sends these by default on USB.
            (0x01, 0x39) => "NAV-GEOFENCE",
            (0x01, 0x42) => "NAV-SLAS",
            (0x01, 0x62) => "NAV-PL",
            (0x01, 0x64) => "NAV-TIMETRUSTED",
            (0x27, 0x0A) => "SEC-OSNMA",
            // The interface description does not list this message. The
            // name comes from its output key, CFG-MSGOUT-UBX_DBG_31.
            (0x0C, 0x31) => "DBG-31",
            _ => return None,
        };
        Some(name)
    }
}

/// Builds a complete UBX frame, such as a poll request or a CFG-VALSET.
pub fn encode(key: MessageKey, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len()).expect("a UBX payload is at most 65535 bytes");
    let mut frame = Vec::with_capacity(HEADER_LEN + payload.len() + CHECKSUM_LEN);
    frame.extend_from_slice(&SYNC);
    frame.extend_from_slice(&[key.class, key.id]);
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(payload);
    let checksum = checksum(&frame[2..]);
    frame.extend_from_slice(&checksum);
    frame
}

/// The 8-bit Fletcher checksum over class, ID, length, and payload.
pub fn checksum(bytes: &[u8]) -> [u8; 2] {
    let (mut a, mut b) = (0u8, 0u8);
    for &byte in bytes {
        a = a.wrapping_add(byte);
        b = b.wrapping_add(a);
    }
    [a, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_frames_printed_in_the_interface_description() {
        // Copied from the u-blox interface description, so the expected
        // checksums do not come from this code.
        assert_eq!(
            encode(MessageKey::MON_VER, &[]),
            [0xB5, 0x62, 0x0A, 0x04, 0x00, 0x00, 0x0E, 0x34]
        );
        assert_eq!(
            encode(MessageKey::ACK_ACK, &[0x06, 0x00]),
            [0xB5, 0x62, 0x05, 0x01, 0x02, 0x00, 0x06, 0x00, 0x0E, 0x37]
        );
    }
}
