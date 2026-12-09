//! UBX framing: `B5 62 class id len_lo len_hi payload ck_a ck_b`.

const SYNC: [u8; 2] = [0xB5, 0x62];
/// Sync (2) + class (1) + id (1) + length (2).
const HEADER_LEN: usize = 6;
const CHECKSUM_LEN: usize = 2;

/// Identifies a UBX message type by its class and ID bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MessageKey {
    pub class: u8,
    pub id: u8,
}

impl MessageKey {
    pub const NAV_PVT: Self = Self::new(0x01, 0x07);
    pub const NAV_SAT: Self = Self::new(0x01, 0x35);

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
            _ => return None,
        };
        Some(name)
    }
}

/// One UBX message with a valid checksum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub key: MessageKey,
    pub payload: Vec<u8>,
}

/// Splits a byte stream into UBX frames.
///
/// Push bytes in chunks of any size, as they come from a file or a serial
/// port. Bytes outside UBX frames, such as NMEA sentences, are skipped.
#[derive(Debug, Default)]
pub struct FrameReader {
    pending: Vec<u8>,
    /// Sync patterns whose frame failed the checksum. Some are real
    /// corruption; others are `B5 62` bytes inside non-UBX data.
    pub bad_checksums: u64,
}

impl FrameReader {
    pub fn push(&mut self, bytes: &[u8], mut on_frame: impl FnMut(Frame)) {
        self.pending.extend_from_slice(bytes);
        let mut consumed = 0;
        loop {
            let rest = &self.pending[consumed..];
            let Some(sync_at) = rest.windows(2).position(|pair| pair == SYNC) else {
                // A trailing B5 can be the first half of the next sync pattern.
                let keep = usize::from(rest.last() == Some(&SYNC[0]));
                consumed = self.pending.len() - keep;
                break;
            };
            consumed += sync_at;
            let frame = &self.pending[consumed..];
            if frame.len() < HEADER_LEN {
                break;
            }
            let payload_len = usize::from(u16::from_le_bytes([frame[4], frame[5]]));
            let frame_len = HEADER_LEN + payload_len + CHECKSUM_LEN;
            if frame.len() < frame_len {
                break;
            }
            let checksum_at = HEADER_LEN + payload_len;
            if checksum(&frame[2..checksum_at]) == [frame[checksum_at], frame[checksum_at + 1]] {
                on_frame(Frame {
                    key: MessageKey::new(frame[2], frame[3]),
                    payload: frame[HEADER_LEN..checksum_at].to_vec(),
                });
                consumed += frame_len;
            } else {
                self.bad_checksums += 1;
                // The sync bytes were not a frame start; search again after them.
                consumed += 1;
            }
        }
        self.pending.drain(..consumed);
    }
}

/// The 8-bit Fletcher checksum over class, ID, length, and payload.
fn checksum(bytes: &[u8]) -> [u8; 2] {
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

    // Frames copied from the u-blox interface description, so the expected
    // checksums do not come from this code.
    const ACK_ACK_CFG_PRT: [u8; 10] = [0xB5, 0x62, 0x05, 0x01, 0x02, 0x00, 0x06, 0x00, 0x0E, 0x37];
    const MON_VER_POLL: [u8; 8] = [0xB5, 0x62, 0x0A, 0x04, 0x00, 0x00, 0x0E, 0x34];

    fn read_in_chunks(stream: &[u8], chunk: usize) -> (Vec<Frame>, u64) {
        let mut reader = FrameReader::default();
        let mut frames = Vec::new();
        for part in stream.chunks(chunk) {
            reader.push(part, |frame| frames.push(frame));
        }
        (frames, reader.bad_checksums)
    }

    #[test]
    fn splits_frames_split_across_chunks_and_skips_nmea() {
        let mut stream = b"$GNGGA,,,,,,0,00,99.99,,,,,,*56\r\n".to_vec();
        stream.extend_from_slice(&ACK_ACK_CFG_PRT);
        stream.extend_from_slice(b"\xB5"); // a lone sync byte before a real frame
        stream.extend_from_slice(&MON_VER_POLL);

        for chunk in [1, 3, 7, stream.len()] {
            let (frames, bad) = read_in_chunks(&stream, chunk);
            assert_eq!(
                frames,
                vec![
                    Frame {
                        key: MessageKey::new(0x05, 0x01),
                        payload: vec![0x06, 0x00]
                    },
                    Frame {
                        key: MessageKey::new(0x0A, 0x04),
                        payload: vec![]
                    },
                ],
                "chunk size {chunk}"
            );
            assert_eq!(bad, 0, "chunk size {chunk}");
        }
    }

    #[test]
    fn drops_a_corrupt_frame_and_keeps_the_next_one() {
        let mut corrupt = ACK_ACK_CFG_PRT;
        corrupt[7] ^= 0xFF;
        let mut stream = corrupt.to_vec();
        stream.extend_from_slice(&MON_VER_POLL);

        let (frames, bad) = read_in_chunks(&stream, 4);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].key.name(), Some("MON-VER"));
        assert_eq!(bad, 1);
    }
}
