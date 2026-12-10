//! Splits a receiver byte stream into UBX, NMEA, and RTCM 3 frames.

use std::sync::Arc;

use crate::ubx::{self, MessageKey};

const RTCM_PREAMBLE: u8 = 0xD3;
/// Preamble (1) + reserved bits and length (2).
const RTCM_HEADER_LEN: usize = 3;
const RTCM_CRC_LEN: usize = 3;
/// NMEA 0183 allows 82 characters. u-blox PUBX and long GSV sentences can
/// be longer, so the reader accepts more before it gives up on a `$`.
/// PUBX,03 gives about 19 bytes for each satellite: a ZED-F9P that lists 32
/// satellites sends 605 bytes. This limit leaves room for about 100.
const NMEA_MAX_LEN: usize = 2048;
/// The longest UBX payload the reader accepts. The length field allows 64 KB,
/// and the reader holds back all later frames until a frame start has its
/// rest. A false `B5 62` with a large length would stop the views for minutes
/// at a low data rate. The largest messages of an F9 receiver, RXM-RAWX and
/// NAV-SAT with all signals, stay below 5 KB.
const UBX_MAX_PAYLOAD_LEN: usize = 8 * 1024;

/// The protocol of a frame, with the message type for UBX.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Protocol {
    Ubx(MessageKey),
    Nmea,
    Rtcm,
}

/// One complete frame with a valid checksum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub protocol: Protocol,
    /// Where the frame starts, in bytes since the start of the stream. For a
    /// file this is the file offset.
    pub offset: u64,
    /// The whole frame, with its header and checksum. Shared, so that the
    /// packet history can keep frames without a copy.
    pub bytes: Arc<[u8]>,
}

impl Frame {
    /// The UBX message type, or None for NMEA and RTCM.
    pub fn ubx_key(&self) -> Option<MessageKey> {
        match self.protocol {
            Protocol::Ubx(key) => Some(key),
            Protocol::Nmea | Protocol::Rtcm => None,
        }
    }

    /// The bytes between the header and the checksum.
    pub fn payload(&self) -> &[u8] {
        let (head, tail) = match self.protocol {
            Protocol::Ubx(_) => (ubx::HEADER_LEN, ubx::CHECKSUM_LEN),
            // `$` at the start and `*hh\r\n` at the end.
            Protocol::Nmea => (1, 5),
            Protocol::Rtcm => (RTCM_HEADER_LEN, RTCM_CRC_LEN),
        };
        &self.bytes[head..self.bytes.len() - tail]
    }

    /// A short name for lists, such as "NAV-PVT", "UBX 0x0A 0x99", "NMEA
    /// GNGGA", or "RTCM 1005".
    pub fn name(&self) -> String {
        match self.protocol {
            Protocol::Ubx(key) => match key.name() {
                Some(name) => name.to_owned(),
                None => format!("UBX 0x{:02X} 0x{:02X}", key.class, key.id),
            },
            Protocol::Nmea => {
                let payload = self.payload();
                let talker = payload.split(|&b| b == b',').next().unwrap_or_default();
                format!("NMEA {}", String::from_utf8_lossy(talker))
            }
            Protocol::Rtcm => match self.payload() {
                [a, b, ..] => format!("RTCM {}", (u16::from(*a) << 4) | (u16::from(*b) >> 4)),
                _ => "RTCM".to_owned(),
            },
        }
    }
}

/// What a [`FrameReader`] saw that was not a good frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FramerStats {
    /// Frame starts whose checksum was wrong. Some are real corruption;
    /// others are start bytes inside data that is not a frame.
    pub bad_checksums: u64,
    /// Bytes that are not part of a good frame.
    pub skipped_bytes: u64,
}

/// Splits a byte stream into frames.
///
/// Push bytes in chunks of any size, as they come from a file or a serial
/// port. The reader keeps an incomplete frame until the rest arrives.
///
/// A start byte in corrupt data can look like the start of a long frame. The
/// reader then waits for the rest of that frame before it sees that the
/// checksum is wrong, and it finds the good frames behind it only after
/// that. No frame is lost, but call [`FrameReader::finish`] at the end of a
/// stream to get the frames that still wait.
#[derive(Debug, Default)]
pub struct FrameReader {
    pending: Vec<u8>,
    /// Stream offset of `pending[0]`.
    offset: u64,
    pub stats: FramerStats,
}

enum Scan {
    Frame(usize, Protocol),
    NeedMore,
    NotAFrame { bad_checksum: bool },
}

impl FrameReader {
    /// Starts at `offset`, for a reader that begins in the middle of a file.
    pub fn at_offset(offset: u64) -> Self {
        Self {
            offset,
            ..Self::default()
        }
    }

    pub fn push(&mut self, bytes: &[u8], on_frame: impl FnMut(Frame)) {
        self.pending.extend_from_slice(bytes);
        self.scan(false, on_frame);
    }

    /// The bytes held for a frame that is not complete yet, or for a frame
    /// start that may turn out to be no frame.
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// Reads the frames behind a frame start that never got its rest. Call
    /// this when the stream ends.
    pub fn finish(&mut self, on_frame: impl FnMut(Frame)) {
        self.scan(true, on_frame);
    }

    fn scan(&mut self, at_end: bool, mut on_frame: impl FnMut(Frame)) {
        let mut at = 0;
        loop {
            let rest = &self.pending[at..];
            let is_start = |&b: &u8| b == ubx::SYNC[0] || b == b'$' || b == RTCM_PREAMBLE;
            let Some(start) = rest.iter().position(is_start) else {
                self.stats.skipped_bytes += rest.len() as u64;
                at = self.pending.len();
                break;
            };
            self.stats.skipped_bytes += start as u64;
            at += start;

            let candidate = &self.pending[at..];
            let scan = match candidate[0] {
                b'$' => scan_nmea(candidate),
                RTCM_PREAMBLE => scan_rtcm(candidate),
                _ => scan_ubx(candidate),
            };
            match scan {
                Scan::Frame(len, protocol) => {
                    on_frame(Frame {
                        protocol,
                        offset: self.offset + at as u64,
                        bytes: candidate[..len].into(),
                    });
                    at += len;
                }
                Scan::NeedMore if !at_end => break,
                Scan::NeedMore => {
                    self.stats.skipped_bytes += 1;
                    at += 1;
                }
                Scan::NotAFrame { bad_checksum } => {
                    self.stats.bad_checksums += u64::from(bad_checksum);
                    // The start byte was not a frame start; search again after it.
                    self.stats.skipped_bytes += 1;
                    at += 1;
                }
            }
        }
        self.pending.drain(..at);
        self.offset += at as u64;
    }
}

fn scan_ubx(b: &[u8]) -> Scan {
    if b.len() < 2 {
        return Scan::NeedMore;
    }
    if b[1] != ubx::SYNC[1] {
        return Scan::NotAFrame {
            bad_checksum: false,
        };
    }
    if b.len() < ubx::HEADER_LEN {
        return Scan::NeedMore;
    }
    let payload_len = usize::from(u16::from_le_bytes([b[4], b[5]]));
    if payload_len > UBX_MAX_PAYLOAD_LEN {
        return Scan::NotAFrame {
            bad_checksum: false,
        };
    }
    let checksum_at = ubx::HEADER_LEN + payload_len;
    let frame_len = checksum_at + ubx::CHECKSUM_LEN;
    if b.len() < frame_len {
        return Scan::NeedMore;
    }
    if ubx::checksum(&b[2..checksum_at]) == [b[checksum_at], b[checksum_at + 1]] {
        Scan::Frame(frame_len, Protocol::Ubx(MessageKey::new(b[2], b[3])))
    } else {
        Scan::NotAFrame { bad_checksum: true }
    }
}

/// `$` + printable text + `*hh\r\n`, where `hh` is the XOR of the text.
fn scan_nmea(b: &[u8]) -> Scan {
    for (ix, &byte) in b.iter().enumerate().skip(1) {
        if byte == b'\n' {
            let line = &b[..=ix];
            let star_at = line.len().wrapping_sub(5);
            if line.len() < 6 || line[ix - 1] != b'\r' || line[star_at] != b'*' {
                return Scan::NotAFrame {
                    bad_checksum: false,
                };
            }
            let expected = std::str::from_utf8(&line[star_at + 1..star_at + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok());
            let actual = line[1..star_at].iter().fold(0u8, |sum, &c| sum ^ c);
            return if expected == Some(actual) {
                Scan::Frame(line.len(), Protocol::Nmea)
            } else {
                Scan::NotAFrame { bad_checksum: true }
            };
        }
        let printable = (0x20..=0x7E).contains(&byte) || byte == b'\r';
        if !printable || ix >= NMEA_MAX_LEN {
            return Scan::NotAFrame {
                bad_checksum: false,
            };
        }
    }
    Scan::NeedMore
}

/// `D3` + 6 zero bits + 10-bit length + message + CRC-24Q.
fn scan_rtcm(b: &[u8]) -> Scan {
    if b.len() < RTCM_HEADER_LEN {
        return Scan::NeedMore;
    }
    if b[1] & 0xFC != 0 {
        return Scan::NotAFrame {
            bad_checksum: false,
        };
    }
    let message_len = (usize::from(b[1] & 0x03) << 8) | usize::from(b[2]);
    let crc_at = RTCM_HEADER_LEN + message_len;
    let frame_len = crc_at + RTCM_CRC_LEN;
    if b.len() < frame_len {
        return Scan::NeedMore;
    }
    let crc = crc24q(&b[..crc_at]).to_be_bytes();
    if crc[1..] == b[crc_at..frame_len] {
        Scan::Frame(frame_len, Protocol::Rtcm)
    } else {
        Scan::NotAFrame { bad_checksum: true }
    }
}

fn crc24q(bytes: &[u8]) -> u32 {
    const POLY: u32 = 0x0186_4CFB;
    let mut crc = 0u32;
    for &byte in bytes {
        crc ^= u32::from(byte) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if crc & 0x0100_0000 != 0 {
                crc ^= POLY;
            }
        }
    }
    crc & 0x00FF_FFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    // Frames copied from the u-blox interface description and the RTCM
    // 10403 standard, so the expected checksums do not come from this code.
    const ACK_ACK_CFG_PRT: [u8; 10] = [0xB5, 0x62, 0x05, 0x01, 0x02, 0x00, 0x06, 0x00, 0x0E, 0x37];
    const MON_VER_POLL: [u8; 8] = [0xB5, 0x62, 0x0A, 0x04, 0x00, 0x00, 0x0E, 0x34];
    const GGA_NO_FIX: &[u8] = b"$GNGGA,,,,,,0,00,99.99,,,,,,*56\r\n";
    const RTCM_1005: [u8; 25] = [
        0xD3, 0x00, 0x13, 0x3E, 0xD7, 0xD3, 0x02, 0x02, 0x98, 0x0E, 0xDE, 0xEF, 0x34, 0xB4, 0xBD,
        0x62, 0xAC, 0x09, 0x41, 0x98, 0x6F, 0x33, 0x36, 0x0B, 0x98,
    ];

    fn read_in_chunks(stream: &[u8], chunk: usize) -> (Vec<Frame>, FramerStats) {
        let mut reader = FrameReader::default();
        let mut frames = Vec::new();
        for part in stream.chunks(chunk) {
            reader.push(part, |frame| frames.push(frame));
        }
        reader.finish(|frame| frames.push(frame));
        (frames, reader.stats)
    }

    #[test]
    fn splits_the_three_protocols_at_any_chunk_size() {
        let mut stream = GGA_NO_FIX.to_vec();
        stream.extend_from_slice(&ACK_ACK_CFG_PRT);
        stream.extend_from_slice(b"\xB5"); // a lone sync byte before a real frame
        stream.extend_from_slice(&MON_VER_POLL);
        stream.extend_from_slice(&RTCM_1005);

        for chunk in [1, 3, 7, stream.len()] {
            let (frames, stats) = read_in_chunks(&stream, chunk);
            let seen: Vec<_> = frames.iter().map(|f| (f.name(), f.offset)).collect();
            assert_eq!(
                seen,
                [
                    ("NMEA GNGGA".to_owned(), 0),
                    ("ACK-ACK".to_owned(), 33),
                    ("MON-VER".to_owned(), 44),
                    ("RTCM 1005".to_owned(), 52),
                ],
                "chunk size {chunk}"
            );
            assert_eq!(frames[1].payload(), [0x06, 0x00]);
            assert_eq!(frames[0].payload(), b"GNGGA,,,,,,0,00,99.99,,,,,,");
            assert_eq!(frames[3].payload().len(), 19);
            assert_eq!(
                stats,
                FramerStats {
                    bad_checksums: 0,
                    skipped_bytes: 1
                },
                "chunk size {chunk}"
            );
        }
    }

    #[test]
    fn drops_a_corrupt_frame_and_keeps_the_next_one() {
        let mut corrupt = ACK_ACK_CFG_PRT;
        corrupt[7] ^= 0xFF;
        let mut stream = corrupt.to_vec();
        stream.extend_from_slice(&MON_VER_POLL);

        let (frames, stats) = read_in_chunks(&stream, 4);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].ubx_key(), Some(MessageKey::MON_VER));
        assert_eq!(frames[0].offset, 10);
        assert_eq!(
            stats,
            FramerStats {
                bad_checksums: 1,
                skipped_bytes: 10
            }
        );
    }

    #[test]
    fn a_false_start_with_a_huge_length_does_not_hold_back_the_next_frame() {
        // Sync bytes and a NAV-PVT header that asks for 65535 payload bytes.
        let mut stream = vec![0xB5, 0x62, 0x01, 0x07, 0xFF, 0xFF];
        stream.extend_from_slice(&MON_VER_POLL);

        // No `finish`: a live stream has no end.
        let mut reader = FrameReader::default();
        let mut frames = Vec::new();
        reader.push(&stream, |frame| frames.push(frame));
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].ubx_key(), Some(MessageKey::MON_VER));
        assert_eq!(frames[0].offset, 6);
        assert_eq!(
            reader.stats,
            FramerStats {
                bad_checksums: 0,
                skipped_bytes: 6
            }
        );
    }

    #[test]
    fn reads_a_pubx_03_with_many_satellites() {
        // A ZED-F9P (HPG 1.51) sent this layout with 32 satellites, 605 bytes.
        let mut text = "PUBX,03,32".to_owned();
        for sv in 1..=32 {
            text.push_str(&format!(",{sv},U,181,29,37,064"));
        }
        let checksum = text.bytes().fold(0u8, |sum, c| sum ^ c);
        let mut stream = format!("${text}*{checksum:02X}\r\n").into_bytes();
        assert!(stream.len() > 600, "{} bytes", stream.len());
        stream.extend_from_slice(&MON_VER_POLL);

        let (frames, stats) = read_in_chunks(&stream, 64);
        let names: Vec<_> = frames.iter().map(Frame::name).collect();
        assert_eq!(names, ["NMEA PUBX", "MON-VER"]);
        assert_eq!(frames[0].payload(), text.as_bytes());
        assert_eq!(stats, FramerStats::default());
    }

    #[test]
    fn rejects_text_and_rtcm_with_a_wrong_checksum() {
        let mut stream = b"$GNGGA,,,,,,0,00,99.99,,,,,,*57\r\n".to_vec();
        let mut rtcm = RTCM_1005;
        rtcm[10] ^= 0x01;
        stream.extend_from_slice(&rtcm);
        stream.extend_from_slice(&MON_VER_POLL);

        // The corrupt RTCM frame has a second D3 byte, which looks like the
        // start of a 514-byte frame. MON-VER waits behind it.
        let mut reader = FrameReader::default();
        let mut frames = Vec::new();
        reader.push(&stream, |frame| frames.push(frame));
        assert_eq!(frames, []);
        reader.finish(|frame| frames.push(frame));
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].ubx_key(), Some(MessageKey::MON_VER));
        assert_eq!(frames[0].offset, 58);
        assert_eq!(
            reader.stats,
            FramerStats {
                bad_checksums: 2,
                skipped_bytes: 58
            }
        );
    }
}
