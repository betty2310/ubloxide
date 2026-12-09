//! UBX-SEC-SIG (0x27 0x09): the jamming and spoofing state.
//!
//! The layout depends on the version byte, which is payload byte 0:
//!
//! - Version 1 (F9P HPG L1L5 1.40): 12 bytes. Jamming flags at byte 4,
//!   spoofing flags at byte 8.
//! - Version 2 (F9P HPG 1.50 and 1.51, F9K LAP 1.30): flags at byte 1, then a
//!   list of center frequencies.
//!
//! The `ublox` crate reads every version as version 2. A version 1 message
//! then shows detection as off, with no error. This decoder selects the
//! layout from the version byte and keeps the raw bytes of other versions.

use super::bytes::u32_at;
use super::{Describe, Field};

/// The jamming state. Version 2 defines only the values 0 to 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JamState {
    Unknown,
    NotJammed,
    /// Jamming indicated. In version 1: the fix is still OK.
    Warning,
    /// Version 1 only: jamming indicated and no fix.
    Critical,
    /// A value the interface description does not define.
    Reserved(u8),
}

impl JamState {
    /// The 2-bit code of SEC-SIG version 1 and MON-RF `jammingState`.
    pub(crate) fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Unknown,
            1 => Self::NotJammed,
            2 => Self::Warning,
            3 => Self::Critical,
            other => Self::Reserved(other),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::NotJammed => "No jamming",
            Self::Warning => "Jamming indicated",
            Self::Critical => "Jamming, no fix",
            Self::Reserved(_) => "Reserved value",
        }
    }
}

/// The spoofing state, in both versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpoofState {
    Unknown,
    /// The detector did not trigger in this epoch. This does not prove that
    /// the receiver is not spoofed.
    NotSpoofed,
    Indicated,
    Affirmed,
    /// A value the interface description does not define.
    Reserved(u8),
}

impl SpoofState {
    fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Unknown,
            1 => Self::NotSpoofed,
            2 => Self::Indicated,
            3 => Self::Affirmed,
            other => Self::Reserved(other),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::NotSpoofed => "No spoofing",
            Self::Indicated => "Spoofing indicated",
            Self::Affirmed => "Spoofing affirmed",
            Self::Reserved(_) => "Reserved value",
        }
    }
}

/// The jamming state of the signals on one center frequency (version 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CenterFreq {
    pub khz: u32,
    pub jammed: bool,
}

/// The fields that both versions have, and the frequency list of version 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SigSecurity {
    pub jam_detection: bool,
    pub jam_state: JamState,
    pub spoof_detection: bool,
    pub spoof_state: SpoofState,
    /// Version 2 lists only the frequencies of in-use signals. Empty in
    /// version 1, which has no list.
    pub center_freqs: Vec<CenterFreq>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecSig {
    /// Version 1 or 2.
    Decoded { version: u8, security: SigSecurity },
    /// A version this decoder does not know. A view shows the raw bytes and
    /// a warning for it, never a guessed value.
    Unsupported { version: u8, raw: Vec<u8> },
}

impl SecSig {
    pub fn decode(p: &[u8]) -> Option<Self> {
        let &version = p.first()?;
        let security = match version {
            1 => decode_v1(p)?,
            2 => decode_v2(p)?,
            _ => {
                return Some(Self::Unsupported {
                    version,
                    raw: p.to_vec(),
                });
            }
        };
        Some(Self::Decoded { version, security })
    }
}

fn decode_v1(p: &[u8]) -> Option<SigSecurity> {
    if p.len() < 12 {
        return None;
    }
    let (jam, spoof) = (p[4], p[8]);
    Some(SigSecurity {
        jam_detection: jam & 0x01 != 0,
        jam_state: JamState::from_code((jam >> 1) & 0x03),
        spoof_detection: spoof & 0x01 != 0,
        spoof_state: SpoofState::from_code((spoof >> 1) & 0x07),
        center_freqs: Vec::new(),
    })
}

fn decode_v2(p: &[u8]) -> Option<SigSecurity> {
    let count = usize::from(*p.get(3)?);
    if p.len() < 4 + count * 4 {
        return None;
    }
    let flags = p[1];
    let jam_state = match (flags >> 1) & 0x03 {
        3 => JamState::Reserved(3),
        code => JamState::from_code(code),
    };
    let center_freqs = (0..count)
        .map(|n| {
            let word = u32_at(p, 4 + n * 4);
            CenterFreq {
                khz: word & 0x00FF_FFFF,
                jammed: word & (1 << 24) != 0,
            }
        })
        .collect();
    Some(SigSecurity {
        jam_detection: flags & 0x01 != 0,
        jam_state,
        spoof_detection: flags & 0x08 != 0,
        spoof_state: SpoofState::from_code((flags >> 4) & 0x07),
        center_freqs,
    })
}

/// "No jamming", or "Off" when the detector is off.
fn detector_text(enabled: bool, label: &str) -> String {
    if enabled {
        label.to_owned()
    } else {
        format!("Off ({label})")
    }
}

impl Describe for SecSig {
    fn fields(&self) -> Vec<Field> {
        match self {
            Self::Decoded { version, security } => {
                let mut fields = vec![
                    Field::new("version", version),
                    Field::new(
                        "jamState",
                        detector_text(security.jam_detection, security.jam_state.label()),
                    ),
                    Field::new(
                        "spfState",
                        detector_text(security.spoof_detection, security.spoof_state.label()),
                    ),
                ];
                if *version == 2 {
                    fields.push(Field::new("jamNumCentFreqs", security.center_freqs.len()));
                }
                fields.extend(security.center_freqs.iter().map(|freq| {
                    let jammed = if freq.jammed { "jammed" } else { "not jammed" };
                    Field::new("centFreq", format!("{} kHz, {jammed}", freq.khz))
                }));
                fields
            }
            Self::Unsupported { version, .. } => {
                vec![Field::new("version", format!("{version} (no decoder)"))]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(p: &[u8]) -> (u8, SigSecurity) {
        match SecSig::decode(p) {
            Some(SecSig::Decoded { version, security }) => (version, security),
            other => panic!("not decoded: {other:?}"),
        }
    }

    // HPG L1L5 1.40 interface description, 3.18.1.
    #[test]
    fn version_1_reads_the_flags_at_bytes_4_and_8() {
        // jamFlags: enabled, jammingState 3 (critical). spfFlags: enabled,
        // spoofingState 2 (indicated) in bits 3..1. Byte 1 is reserved and
        // set to all ones, so a version 2 reading would give other states.
        let p = [1, 0xFF, 0, 0, 0b111, 0, 0, 0, 0b0101, 0, 0, 0];
        let (version, security) = decoded(&p);
        assert_eq!(version, 1);
        assert_eq!(
            security,
            SigSecurity {
                jam_detection: true,
                jam_state: JamState::Critical,
                spoof_detection: true,
                spoof_state: SpoofState::Indicated,
                center_freqs: vec![],
            }
        );

        // The detectors off, jamming warning, spoofing affirmed (3 in bits 3..1).
        let p = [1, 0, 0, 0, 0b100, 0, 0, 0, 0b0110, 0, 0, 0];
        let (_, security) = decoded(&p);
        assert!(!security.jam_detection && !security.spoof_detection);
        assert_eq!(security.jam_state, JamState::Warning);
        assert_eq!(security.spoof_state, SpoofState::Affirmed);

        assert_eq!(SecSig::decode(&p[..11]), None);
    }

    // HPG 1.51 and LAP 1.30 interface descriptions, 3.18.2 and 3.18.1.
    #[test]
    fn version_2_reads_the_flags_at_byte_1_and_the_frequency_list() {
        // jamDetEnabled, jamState 2, spfDetEnabled, spfState 3 in bits 6..4.
        let flags = 0b0011_1101;
        let l1 = 1_575_420u32 | 1 << 24;
        let l5 = 1_176_450u32;
        let mut p = vec![2, flags, 0, 2];
        p.extend(l1.to_le_bytes());
        p.extend(l5.to_le_bytes());
        let (version, security) = decoded(&p);
        assert_eq!(version, 2);
        assert_eq!(
            security,
            SigSecurity {
                jam_detection: true,
                jam_state: JamState::Warning,
                spoof_detection: true,
                spoof_state: SpoofState::Affirmed,
                center_freqs: vec![
                    CenterFreq {
                        khz: 1_575_420,
                        jammed: true
                    },
                    CenterFreq {
                        khz: 1_176_450,
                        jammed: false
                    },
                ],
            }
        );

        // Version 2 does not define jamState 3.
        let (_, security) = decoded(&[2, 0b0000_0111, 0, 0]);
        assert_eq!(security.jam_state, JamState::Reserved(3));

        // The list is shorter than jamNumCentFreqs says.
        assert_eq!(SecSig::decode(&p[..11]), None);
    }

    #[test]
    fn keeps_the_raw_bytes_of_an_unknown_version() {
        let p = [3, 0x5B, 0, 0, 1, 2];
        assert_eq!(
            SecSig::decode(&p),
            Some(SecSig::Unsupported {
                version: 3,
                raw: p.to_vec()
            })
        );
        assert_eq!(SecSig::decode(&[]), None);
    }
}
