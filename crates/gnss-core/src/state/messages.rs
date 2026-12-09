//! Every message type seen, with its count, its rate, and its last frame.
//! Owner: the message monitor slice.
//!
//! The receiver thread calls [`MessageStore::apply`] for each frame, so it
//! does not allocate for a type it already knows. The UI reads
//! [`MessageStore::rows`] for the rates.

use std::borrow::Cow;
use std::sync::Arc;

use super::FrameCx;
use crate::frame::{Frame, Protocol};
use crate::msg;
use crate::time::StreamTime;
use crate::ubx::MessageKey;

/// The rate of a type counts its messages in this many whole seconds of
/// stream time before the current second. A type that stops goes to 0 Hz
/// after this time.
pub const RATE_WINDOW_SECONDS: i64 = 5;

/// One bucket for each second of the window, and one for the current second.
const BUCKETS: usize = RATE_WINDOW_SECONDS as usize + 1;

/// NMEA addresses are 5 to 7 characters, such as "GNGGA" or "PUBX,00". Two
/// longer addresses that start the same share one entry.
const NMEA_KEY_LEN: usize = 12;

/// A name for a field, from a table or made from its number.
pub type FieldName = Cow<'static, str>;

/// What identifies a type without an allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TypeKey {
    Ubx(MessageKey),
    Nmea([u8; NMEA_KEY_LEN]),
    /// The RTCM message number, or `u16::MAX` for a frame too short to
    /// hold one.
    Rtcm(u16),
}

impl TypeKey {
    fn of(frame: &Frame) -> Self {
        match frame.protocol {
            Protocol::Ubx(key) => Self::Ubx(key),
            Protocol::Nmea => {
                let address = nmea_address(frame.payload());
                let mut key = [0; NMEA_KEY_LEN];
                let len = address.len().min(NMEA_KEY_LEN);
                key[..len].copy_from_slice(&address[..len]);
                Self::Nmea(key)
            }
            Protocol::Rtcm => Self::Rtcm(match frame.payload() {
                [a, b, ..] => (u16::from(*a) << 4) | (u16::from(*b) >> 4),
                _ => u16::MAX,
            }),
        }
    }
}

/// The name of a frame's type in the message monitor: [`Frame::name`],
/// except that each u-blox PUBX message has its own name, such as
/// "NMEA PUBX,00". The receiver sends PUBX 00, 03, and 04 when all messages
/// are on, and they need their own rates.
pub fn type_name(frame: &Frame) -> String {
    match frame.protocol {
        Protocol::Nmea => format!(
            "NMEA {}",
            String::from_utf8_lossy(nmea_address(frame.payload()))
        ),
        Protocol::Ubx(_) | Protocol::Rtcm => frame.name(),
    }
}

/// The first field of a sentence, with the message ID for PUBX.
fn nmea_address(payload: &[u8]) -> &[u8] {
    let mut fields = payload.split(|&b| b == b',');
    let first = fields.next().unwrap_or_default();
    match (first, fields.next()) {
        (b"PUBX", Some(id)) => &payload[..first.len() + 1 + id.len()],
        _ => first,
    }
}

/// Counts of messages in each second, for the rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RateBuckets {
    /// The second of the newest message. `counts` holds this second and the
    /// seconds before it, each at the index `second % BUCKETS`.
    newest_second: i64,
    counts: [u32; BUCKETS],
}

impl RateBuckets {
    fn starting(second: i64) -> Self {
        let mut buckets = Self {
            newest_second: second,
            counts: [0; BUCKETS],
        };
        buckets.counts[bucket(second)] = 1;
        buckets
    }

    fn add(&mut self, second: i64) {
        // The stream clock does not go back, but a bad time must not
        // corrupt the counts: count it in the newest second.
        let second = second.max(self.newest_second);
        let gap = second - self.newest_second;
        if gap >= BUCKETS as i64 {
            self.counts = [0; BUCKETS];
        } else {
            for skipped in self.newest_second + 1..=second {
                self.counts[bucket(skipped)] = 0;
            }
        }
        self.newest_second = second;
        self.counts[bucket(second)] += 1;
    }

    fn count_in(&self, second: i64) -> u32 {
        let oldest = self.newest_second - BUCKETS as i64 + 1;
        let kept = (oldest..=self.newest_second).contains(&second);
        if kept { self.counts[bucket(second)] } else { 0 }
    }
}

fn bucket(second: i64) -> usize {
    second.rem_euclid(BUCKETS as i64) as usize
}

fn second_of(time: StreamTime) -> i64 {
    time.millis().div_euclid(1000)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageStats {
    /// The [`type_name`], such as "NAV-PVT" or "NMEA GNGGA".
    pub name: Arc<str>,
    pub count: u64,
    pub first_seen: StreamTime,
    pub last_seen: StreamTime,
    /// The newest frame of this type. [`decoded_fields`] lists its fields.
    pub last: Frame,
    key: TypeKey,
    buckets: RateBuckets,
}

impl MessageStats {
    fn first(key: TypeKey, cx: &FrameCx) -> Self {
        Self {
            name: type_name(cx.frame).into(),
            count: 1,
            first_seen: cx.time,
            last_seen: cx.time,
            last: cx.frame.clone(),
            key,
            buckets: RateBuckets::starting(second_of(cx.time)),
        }
    }

    fn add(&mut self, cx: &FrameCx) {
        self.count += 1;
        self.last_seen = cx.time;
        self.last = cx.frame.clone();
        self.buckets.add(second_of(cx.time));
    }

    /// Messages per second at `now`, over the whole seconds of the last
    /// [`RATE_WINDOW_SECONDS`]. The second of the first message is not
    /// counted, because the type was not there for all of it. Before one
    /// whole second has passed, the rate comes from the count and the time
    /// between the first and the last message.
    pub fn rate_hz(&self, now: StreamTime) -> f64 {
        let now_second = second_of(now);
        let from = (now_second - RATE_WINDOW_SECONDS).max(second_of(self.first_seen) + 1);
        let to = now_second - 1;
        if to < from {
            let span = self.last_seen.seconds_since(self.first_seen);
            return if self.count > 1 && span > 0.0 {
                (self.count - 1) as f64 / span
            } else {
                0.0
            };
        }
        let sum: u32 = (from..=to)
            .map(|second| self.buckets.count_in(second))
            .sum();
        f64::from(sum) / (to - from + 1) as f64
    }
}

/// One line of the message monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct MessageRow {
    pub name: Arc<str>,
    pub count: u64,
    /// See [`MessageStats::rate_hz`].
    pub rate_hz: f64,
    /// Seconds since the newest message of this type, on the stream clock.
    pub age_s: f64,
    /// Bytes in the newest frame, with its header and checksum.
    pub len: usize,
}

#[derive(Clone, Debug, Default)]
pub struct MessageStore {
    /// Sorted by name. A receiver sends about 100 types with all messages
    /// on, so a search through the list is faster than a hash.
    types: Vec<MessageStats>,
    /// The time of the newest frame of any type.
    now: StreamTime,
}

impl MessageStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        self.now = self.now.max(cx.time);
        let key = TypeKey::of(cx.frame);
        match self.types.iter_mut().find(|stats| stats.key == key) {
            Some(stats) => stats.add(cx),
            None => {
                let stats = MessageStats::first(key, cx);
                let at = self.types.partition_point(|other| other.name < stats.name);
                self.types.insert(at, stats);
            }
        }
    }

    /// The time of the newest frame. Rates and ages are at this time.
    pub fn now(&self) -> StreamTime {
        self.now
    }

    pub fn get(&self, name: &str) -> Option<&MessageStats> {
        self.types.iter().find(|stats| &*stats.name == name)
    }

    /// Sorted by name.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &MessageStats)> {
        self.types.iter().map(|stats| (&*stats.name, stats))
    }

    /// The rate and age of each type at [`MessageStore::now`], sorted by
    /// name.
    pub fn rows(&self) -> Vec<MessageRow> {
        self.types.iter().map(|stats| self.row_of(stats)).collect()
    }

    pub fn row(&self, name: &str) -> Option<MessageRow> {
        self.get(name).map(|stats| self.row_of(stats))
    }

    fn row_of(&self, stats: &MessageStats) -> MessageRow {
        MessageRow {
            name: stats.name.clone(),
            count: stats.count,
            rate_hz: stats.rate_hz(self.now),
            age_s: self.now.seconds_since(stats.last_seen),
            len: stats.last.bytes.len(),
        }
    }
}

/// What a decoder found in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decoded {
    Fields(Vec<(FieldName, String)>),
    /// A UBX type with no decoder yet, or an RTCM message.
    NoDecoder,
    /// The UBX decoder rejected the payload, such as one that is too short.
    Malformed,
}

/// The fields of one frame: the UBX decoder's fields, or the NMEA sentence
/// split into fields named as in the u-blox interface description.
pub fn decoded_fields(frame: &Frame) -> Decoded {
    match frame.protocol {
        Protocol::Nmea => Decoded::Fields(nmea_fields(frame.payload())),
        Protocol::Rtcm => Decoded::NoDecoder,
        Protocol::Ubx(_) => match msg::decode(frame) {
            msg::Message::Undecoded => Decoded::NoDecoder,
            msg::Message::Malformed => Decoded::Malformed,
            message => {
                let fields = message.fields();
                if fields.is_empty() {
                    return Decoded::NoDecoder;
                }
                let fields = fields
                    .into_iter()
                    .map(|field| (Cow::Borrowed(field.name), field.value))
                    .collect();
                Decoded::Fields(fields)
            }
        },
    }
}

fn nmea_fields(payload: &[u8]) -> Vec<(FieldName, String)> {
    let text = String::from_utf8_lossy(payload);
    let mut parts = text.split(',');
    let address = parts.next().unwrap_or_default();
    let values: Vec<&str> = parts.collect();
    values
        .iter()
        .enumerate()
        .map(|(ix, value)| {
            let name = match nmea_field_name(address, &values, ix) {
                Some(name) => Cow::Borrowed(name),
                None => Cow::Owned(format!("field {}", ix + 1)),
            };
            (name, (*value).to_owned())
        })
        .collect()
}

/// The name of the field at `ix` after the address.
fn nmea_field_name(address: &str, values: &[&str], ix: usize) -> Option<&'static str> {
    // Standard sentences have a 2-letter talker and a 3-letter formatter.
    let formatter = if address.starts_with('P') {
        address
    } else {
        address.get(2..).unwrap_or_default()
    };
    let table: &[&str] = match formatter {
        "GGA" => &[
            "time",
            "lat",
            "NS",
            "lon",
            "EW",
            "quality",
            "numSV",
            "HDOP",
            "alt",
            "altUnit",
            "sep",
            "sepUnit",
            "diffAge",
            "diffStation",
        ],
        "RMC" => &[
            "time",
            "status",
            "lat",
            "NS",
            "lon",
            "EW",
            "spd",
            "cog",
            "date",
            "mv",
            "mvEW",
            "posMode",
            "navStatus",
        ],
        "GSA" => &[
            "opMode", "navMode", "svid", "svid", "svid", "svid", "svid", "svid", "svid", "svid",
            "svid", "svid", "svid", "svid", "PDOP", "HDOP", "VDOP", "systemId",
        ],
        "GLL" => &["lat", "NS", "lon", "EW", "time", "status", "posMode"],
        "VTG" => &[
            "cogt", "cogtUnit", "cogm", "cogmUnit", "sogn", "sognUnit", "sogk", "sogkUnit",
            "posMode",
        ],
        "GST" => &[
            "time", "rangeRms", "stdMajor", "stdMinor", "orient", "stdLat", "stdLong", "stdAlt",
        ],
        "ZDA" => &["time", "day", "month", "year", "ltzh", "ltzn"],
        "GNS" => &[
            "time",
            "lat",
            "NS",
            "lon",
            "EW",
            "posMode",
            "numSV",
            "HDOP",
            "alt",
            "sep",
            "diffAge",
            "diffStation",
            "navStatus",
        ],
        "GRS" => &[
            "time", "mode", "residual", "residual", "residual", "residual", "residual", "residual",
            "residual", "residual", "residual", "residual", "residual", "residual", "systemId",
            "signalId",
        ],
        "GBS" => &[
            "time", "errLat", "errLon", "errAlt", "svid", "prob", "bias", "stddev", "systemId",
            "signalId",
        ],
        "DTM" => &[
            "datum", "subDatum", "lat", "NS", "lon", "EW", "alt", "refDatum",
        ],
        "VLW" => &[
            "twd", "twdUnit", "wd", "wdUnit", "tgd", "tgdUnit", "gd", "gdUnit",
        ],
        "THS" => &["headt", "mi"],
        "TXT" => &["numMsg", "msgNum", "msgType", "text"],
        "PUBX" => match values.first().copied() {
            Some("00") => &[
                "msgId", "time", "lat", "NS", "long", "EW", "altRef", "navStat", "hAcc", "vAcc",
                "SOG", "COG", "vVel", "diffAge", "HDOP", "VDOP", "TDOP", "numSvs", "reserved",
                "DR",
            ],
            Some("04") => &[
                "msgId", "time", "date", "utcTow", "utcWk", "leapSec", "clkBias", "clkDrift",
                "tpGran",
            ],
            Some("03") => {
                // msgId, n, then 6 fields for each satellite.
                return Some(match ix {
                    0 => "msgId",
                    1 => "n",
                    _ => ["sv", "s", "az", "el", "cno", "lck"][(ix - 2) % 6],
                });
            }
            _ => &["msgId"],
        },
        "GSV" => {
            // numMsg, msgNum, numSV, then 4 fields for each of up to 4
            // satellites, then signalId.
            let has_signal_id = values.len() > 3 && (values.len() - 3) % 4 == 1;
            return Some(match ix {
                0 => "numMsg",
                1 => "msgNum",
                2 => "numSV",
                _ if has_signal_id && ix + 1 == values.len() => "signalId",
                _ => ["svid", "elv", "az", "cno"][(ix - 3) % 4],
            });
        }
        _ => &[],
    };
    table.get(ix).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::FrameReader;
    use crate::state::FrameCx;
    use crate::ubx;

    fn frames(bytes: &[u8]) -> Vec<Frame> {
        let mut reader = FrameReader::default();
        let mut frames = Vec::new();
        reader.push(bytes, |frame| frames.push(frame));
        frames
    }

    fn nmea(sentence: &str) -> Frame {
        let checksum = sentence.bytes().fold(0u8, |sum, b| sum ^ b);
        let line = format!("${sentence}*{checksum:02X}\r\n");
        frames(line.as_bytes()).remove(0)
    }

    fn ubx_frame(key: MessageKey, payload: &[u8]) -> Frame {
        frames(&ubx::encode(key, payload)).remove(0)
    }

    fn apply(store: &mut MessageStore, frame: &Frame, ms: i64) {
        let msg = msg::decode(frame);
        store.apply(&FrameCx {
            time: StreamTime::from_millis(ms),
            frame,
            msg: &msg,
        });
    }

    #[test]
    fn rates_follow_the_last_whole_seconds_and_drop_to_zero_when_a_type_stops() {
        let pvt = ubx_frame(MessageKey::NAV_PVT, &[]);
        let gga = nmea("GNGGA,,,,,,0,00,99.99,,,,,,");
        let mut store = MessageStore::default();
        // NAV-PVT at 5 Hz from 10.3 s to 20.5 s; GGA at 1 Hz until 14.3 s.
        for tick in 0..52 {
            let ms = 10_300 + tick * 200;
            apply(&mut store, &pvt, ms);
            if tick % 5 == 0 && ms < 15_000 {
                apply(&mut store, &gga, ms);
            }
        }
        assert_eq!(store.now(), StreamTime::from_millis(20_500));

        let pvt_row = store.row("NAV-PVT").unwrap();
        assert_eq!(pvt_row.count, 52);
        assert_eq!(pvt_row.rate_hz, 5.0);
        let gga_row = store.row("NMEA GNGGA").unwrap();
        assert_eq!(gga_row.count, 5);
        assert_eq!(gga_row.rate_hz, 0.0, "second 14 left the window");
        assert!((gga_row.age_s - 6.2).abs() < 1e-9, "{}", gga_row.age_s);

        // In the middle of the run, GGA was at 1 Hz. The first, partial
        // second (10) does not count.
        let mut early = MessageStore::default();
        for tick in 0..20 {
            let ms = 10_300 + tick * 200;
            apply(&mut early, &pvt, ms);
            if tick % 5 == 0 {
                apply(&mut early, &gga, ms);
            }
        }
        assert_eq!(early.row("NMEA GNGGA").unwrap().rate_hz, 1.0);
        assert_eq!(early.row("NAV-PVT").unwrap().rate_hz, 5.0);
    }

    #[test]
    fn a_new_type_gets_a_rate_from_its_first_messages_before_a_whole_second() {
        let pvt = ubx_frame(MessageKey::NAV_PVT, &[]);
        let mut store = MessageStore::default();
        apply(&mut store, &pvt, 10_100);
        assert_eq!(store.row("NAV-PVT").unwrap().rate_hz, 0.0);
        apply(&mut store, &pvt, 10_350);
        apply(&mut store, &pvt, 10_600);
        assert_eq!(store.row("NAV-PVT").unwrap().rate_hz, 4.0);
    }

    #[test]
    fn keeps_types_sorted_by_name_and_splits_pubx_by_message_id() {
        let mut store = MessageStore::default();
        let pubx_00 = nmea(
            "PUBX,00,081350.00,4717.113210,N,00833.915187,E,546.589,G3,2.1,2.0,0.007,77.52,0.007,,0.92,1.19,0.77,9,0,0",
        );
        let pubx_04 = nmea("PUBX,04,073731.00,091202,113851.00,1196,15D,1930035,-2660.664,43,");
        let frames = [
            ubx_frame(MessageKey::NAV_SAT, &[]),
            pubx_04.clone(),
            ubx_frame(MessageKey::ACK_ACK, &[0x06, 0x8A]),
            pubx_00.clone(),
            pubx_04,
            ubx_frame(MessageKey::new(0x0A, 0x99), &[1, 2]),
        ];
        for (ix, frame) in frames.iter().enumerate() {
            apply(&mut store, frame, ix as i64 * 100);
        }
        let names: Vec<_> = store
            .iter()
            .map(|(name, stats)| (name, stats.count))
            .collect();
        assert_eq!(
            names,
            [
                ("ACK-ACK", 1),
                ("NAV-SAT", 1),
                ("NMEA PUBX,00", 1),
                ("NMEA PUBX,04", 2),
                ("UBX 0x0A 0x99", 1),
            ]
        );
        assert_eq!(type_name(&pubx_00), "NMEA PUBX,00");
    }

    #[test]
    fn names_the_fields_of_nmea_sentences() {
        let Decoded::Fields(fields) = decoded_fields(&nmea(
            "GPGGA,092725.00,4717.11399,N,00833.91590,E,1,08,1.01,499.6,M,48.0,M,,",
        )) else {
            panic!("GGA has fields");
        };
        let shown: Vec<_> = fields
            .iter()
            .map(|(n, v)| (n.as_ref(), v.as_str()))
            .collect();
        assert_eq!(shown[0], ("time", "092725.00"));
        assert_eq!(shown[5], ("quality", "1"));
        assert_eq!(shown[8], ("alt", "499.6"));
        assert_eq!(shown[13], ("diffStation", ""));
        assert_eq!(shown.len(), 14);

        // 2 satellites and a signal ID.
        let Decoded::Fields(fields) =
            decoded_fields(&nmea("GPGSV,3,3,10,23,38,230,44,29,71,156,47,1"))
        else {
            panic!("GSV has fields");
        };
        let names: Vec<_> = fields.iter().map(|(n, _)| n.as_ref()).collect();
        assert_eq!(
            names,
            [
                "numMsg", "msgNum", "numSV", "svid", "elv", "az", "cno", "svid", "elv", "az",
                "cno", "signalId"
            ]
        );

        let Decoded::Fields(fields) = decoded_fields(&nmea("GNXYZ,1,2")) else {
            panic!("an unknown sentence has numbered fields");
        };
        assert_eq!(
            fields[1],
            (Cow::Owned("field 2".to_owned()), "2".to_owned())
        );
    }

    #[test]
    fn run1_has_its_1_hz_types_at_1_hz_and_its_configuration_dump_at_0_hz() {
        use crate::playback::ReplayIndex;
        const RX1: &[u8] = include_bytes!("../../../../testdata/run1/rx1_usbmodem11301.ubx");

        let index = ReplayIndex::scan(RX1, None);
        let mut reader = FrameReader::default();
        let mut store = MessageStore::default();
        // 200 epochs: well past the start, before the end.
        for ix in 0..200 {
            let range = index.byte_range(ix);
            let time = index.epochs()[ix].time;
            reader.push(&RX1[range.start as usize..range.end as usize], |frame| {
                apply(&mut store, &frame, time.millis());
            });
        }
        // A scan of the whole file with a separate script found 52 types.
        // The configuration dump at the start sends each one.
        assert_eq!(store.iter().len(), 52);
        for name in ["NAV-PVT", "NAV-SAT", "NAV-SIG", "NAV-CLOCK", "RXM-RAWX"] {
            assert_eq!(store.row(name).unwrap().rate_hz, 1.0, "{name}");
        }
        for name in ["MON-RF", "NAV-DOP", "SEC-SIG"] {
            assert_eq!(store.row(name).map(|row| row.rate_hz), Some(0.0), "{name}");
        }
    }

    #[test]
    fn tells_a_missing_decoder_from_a_rejected_payload() {
        let unknown = ubx_frame(MessageKey::new(0x0A, 0x99), &[1, 2]);
        assert_eq!(decoded_fields(&unknown), Decoded::NoDecoder);
        let short_ack = ubx_frame(MessageKey::ACK_ACK, &[0x06]);
        assert_eq!(decoded_fields(&short_ack), Decoded::Malformed);
        let ack = ubx_frame(MessageKey::ACK_ACK, &[0x06, 0x8A]);
        let Decoded::Fields(fields) = decoded_fields(&ack) else {
            panic!("ACK-ACK has a decoder");
        };
        assert_eq!(fields[1].1, "0x8A (CFG-VALSET)");
    }
}
