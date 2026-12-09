//! UBX-MON-RF (0x0a 0x38): AGC, noise, jamming indicator, and antenna state of each RF band.
//!
//! Firmware that sends SEC-SIG version 2 always reports `jammingState` 0
//! here; SEC-SIG then holds the jamming state.

use super::bytes::u16_at;
use super::sec_sig::JamState;
use super::{Describe, Field};

/// The full AGC count, which is 100 % of the maximum gain.
const AGC_FULL: u16 = 8191;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntStatus {
    Init,
    DontKnow,
    Ok,
    Short,
    Open,
    Reserved(u8),
}

impl AntStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Init => "Init",
            Self::DontKnow => "Unknown",
            Self::Ok => "OK",
            Self::Short => "Short circuit",
            Self::Open => "Open circuit",
            Self::Reserved(_) => "Reserved value",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntPower {
    Off,
    On,
    DontKnow,
    Reserved(u8),
}

impl AntPower {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::On => "On",
            Self::DontKnow => "Unknown",
            Self::Reserved(_) => "Reserved value",
        }
    }
}

/// One RF band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RfBlock {
    /// 0 is L1. 1 is L2 or L5, as the product is configured.
    pub block_id: u8,
    pub jam_state: JamState,
    pub ant_status: AntStatus,
    pub ant_power: AntPower,
    pub noise_per_ms: u16,
    /// 0 to 8191, where 8191 is the maximum gain.
    pub agc_cnt: u16,
    /// 0 is no CW jamming, 255 is strong CW jamming.
    pub cw_suppression: u8,
}

impl RfBlock {
    pub fn band(&self) -> &'static str {
        match self.block_id {
            0 => "L1",
            1 => "L2/L5",
            _ => "Other",
        }
    }

    /// The AGC as a percentage of the maximum gain.
    pub fn agc_percent(&self) -> f32 {
        f32::from(self.agc_cnt) * 100.0 / f32::from(AGC_FULL)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonRf {
    pub blocks: Vec<RfBlock>,
}

impl MonRf {
    pub fn decode(p: &[u8]) -> Option<Self> {
        const HEADER: usize = 4;
        const BLOCK: usize = 24;
        let count = usize::from(*p.get(1)?);
        if p.len() < HEADER + count * BLOCK {
            return None;
        }
        let blocks = p[HEADER..HEADER + count * BLOCK]
            .as_chunks::<BLOCK>()
            .0
            .iter()
            .map(|b| RfBlock {
                block_id: b[0],
                jam_state: JamState::from_code(b[1] & 0x03),
                ant_status: match b[2] {
                    0 => AntStatus::Init,
                    1 => AntStatus::DontKnow,
                    2 => AntStatus::Ok,
                    3 => AntStatus::Short,
                    4 => AntStatus::Open,
                    other => AntStatus::Reserved(other),
                },
                ant_power: match b[3] {
                    0 => AntPower::Off,
                    1 => AntPower::On,
                    2 => AntPower::DontKnow,
                    other => AntPower::Reserved(other),
                },
                noise_per_ms: u16_at(b, 12),
                agc_cnt: u16_at(b, 14),
                cw_suppression: b[16],
            })
            .collect();
        Some(Self { blocks })
    }
}

impl Describe for MonRf {
    fn fields(&self) -> Vec<Field> {
        let mut fields = vec![Field::new("nBlocks", self.blocks.len())];
        for block in &self.blocks {
            fields.push(Field::new(
                "block",
                format!(
                    "{}: AGC {:.1} %, noise {}, CW {}, jamming {}, antenna {}, power {}",
                    block.band(),
                    block.agc_percent(),
                    block.noise_per_ms,
                    block.cw_suppression,
                    block.jam_state.label(),
                    block.ant_status.label(),
                    block.ant_power.label(),
                ),
            ));
        }
        fields
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The MON-RF of rx1 in run1 (ZED-F9P HPG 1.51), checked by hand against
    // the HPG 1.51 interface description, 3.14.9.
    const RX1: &str = "000200000000010200000000000000005400be020910fffbff000000\
                       0100010200000000000000002f001d0405f87d1c7b000000";

    fn bytes(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn reads_each_rf_block() {
        let rf = MonRf::decode(&bytes(RX1)).unwrap();
        assert_eq!(
            rf.blocks,
            vec![
                RfBlock {
                    block_id: 0,
                    jam_state: JamState::Unknown,
                    ant_status: AntStatus::DontKnow,
                    ant_power: AntPower::DontKnow,
                    noise_per_ms: 84,
                    agc_cnt: 702,
                    cw_suppression: 9,
                },
                RfBlock {
                    block_id: 1,
                    jam_state: JamState::Unknown,
                    ant_status: AntStatus::DontKnow,
                    ant_power: AntPower::DontKnow,
                    noise_per_ms: 47,
                    agc_cnt: 1053,
                    cw_suppression: 5,
                },
            ]
        );
        assert_eq!(rf.blocks[1].band(), "L2/L5");
        assert!((rf.blocks[0].agc_percent() - 8.57).abs() < 0.01);
    }

    #[test]
    fn reads_the_flags_and_rejects_a_short_block() {
        let mut p = vec![0, 1, 0, 0, 1, 0b1111_1110, 4, 1];
        p.resize(28, 0);
        let block = MonRf::decode(&p).unwrap().blocks[0];
        assert_eq!(block.jam_state, JamState::Warning);
        assert_eq!(block.ant_status, AntStatus::Open);
        assert_eq!(block.ant_power, AntPower::On);
        assert_eq!(MonRf::decode(&p[..27]), None);
    }
}
