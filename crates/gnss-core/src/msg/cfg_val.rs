//! UBX-CFG-VALGET (0x06 0x8B) and UBX-CFG-VALSET (0x06 0x8A): read and set
//! configuration items.
//!
//! The receiver sends only the VALGET answer. This file also builds the
//! payloads of the VALGET poll and of VALSET. In both directions the items
//! are key IDs (U4) each followed by its value, with no padding. Bits 28 to
//! 30 of a key ID give the size of its value.

use super::bytes::{u16_at, u32_at};
use super::{Describe, Field};
use crate::cfg_keys;

/// The most keys in one VALGET poll, VALGET answer, or VALSET.
pub const MAX_ITEMS: usize = 64;

/// A configuration layer that VALGET reads from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Ram = 0,
    Bbr = 1,
    Flash = 2,
    Default = 7,
}

/// One configuration item. The value is in the low bytes of `value`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CfgItem {
    pub key: u32,
    pub value: u64,
}

/// The length of the value of `key` in bytes, or None for a size code that
/// the interface description does not define.
pub fn value_len(key: u32) -> Option<usize> {
    match (key >> 28) & 0x7 {
        // Size 1 is one bit, stored in one byte.
        1 | 2 => Some(1),
        3 => Some(2),
        4 => Some(4),
        5 => Some(8),
        _ => None,
    }
}

/// The receiver's answer to a VALGET poll (message version 1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CfgValGet {
    pub layer: u8,
    /// How many items the receiver skipped, as asked in the poll.
    pub position: u16,
    pub items: Vec<CfgItem>,
}

impl CfgValGet {
    const VERSION: u8 = 0x01;

    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < 4 || p[0] != Self::VERSION {
            return None;
        }
        let mut items = Vec::new();
        let mut at = 4;
        while at < p.len() {
            let key = u32_at(p.get(at..at + 4)?, 0);
            let len = value_len(key)?;
            let value = p.get(at + 4..at + 4 + len)?;
            let mut bytes = [0; 8];
            bytes[..len].copy_from_slice(value);
            items.push(CfgItem {
                key,
                value: u64::from_le_bytes(bytes),
            });
            at += 4 + len;
        }
        Some(Self {
            layer: p[1],
            position: u16_at(p, 2),
            items,
        })
    }

    /// The payload of a VALGET poll for `keys` in `layer`. A key can be a
    /// wild card such as [`cfg_keys::MSGOUT_ALL`]; then the answer skips
    /// `position` items, so that more than 64 items can be read in steps.
    pub fn poll(layer: Layer, position: u16, keys: &[u32]) -> Vec<u8> {
        assert!(keys.len() <= MAX_ITEMS, "a VALGET poll has at most 64 keys");
        let mut payload = vec![0x00, layer as u8];
        payload.extend_from_slice(&position.to_le_bytes());
        for key in keys {
            payload.extend_from_slice(&key.to_le_bytes());
        }
        payload
    }
}

/// The step of a VALSET transaction. The receiver applies the items of a
/// transaction together when it gets [`Transaction::Apply`], or none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transaction {
    /// No transaction: the receiver applies the items at once.
    None = 0,
    Start = 1,
    Continue = 2,
    Apply = 3,
}

/// The VALSET layer bit of the RAM layer. The receiver forgets a RAM value
/// at the next power cycle.
pub const LAYER_RAM: u8 = 0x01;

/// The payload of a VALSET (message version 1) that sets `items` in the
/// layers of `layers`, such as [`LAYER_RAM`].
pub fn valset(layers: u8, transaction: Transaction, items: &[CfgItem]) -> Vec<u8> {
    assert!(items.len() <= MAX_ITEMS, "a VALSET has at most 64 items");
    let mut payload = vec![0x01, layers, transaction as u8, 0x00];
    for item in items {
        let len = value_len(item.key).expect("a VALSET key has a defined size");
        payload.extend_from_slice(&item.key.to_le_bytes());
        payload.extend_from_slice(&item.value.to_le_bytes()[..len]);
    }
    payload
}

impl Describe for CfgValGet {
    fn fields(&self) -> Vec<Field> {
        let layer = match self.layer {
            0 => "RAM",
            1 => "BBR",
            2 => "Flash",
            7 => "Default",
            _ => "unknown",
        };
        let mut fields = vec![
            Field::new("layer", format!("{} ({layer})", self.layer)),
            Field::new("position", self.position),
            Field::new("items", self.items.len()),
        ];
        fields.extend(self.items.iter().map(|item| {
            let name =
                cfg_keys::key_name(item.key).unwrap_or_else(|| format!("0x{:08x}", item.key));
            Field::new("cfgData", format!("{name} = {}", item.value))
        }));
        fields
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_items_of_each_size_and_rejects_a_cut_item() {
        // Keys of size 1 bit, 1, 2, 4, and 8 bytes, as in the configuration
        // data example of the interface description.
        let mut p = vec![0x01, 0x00, 0x40, 0x00];
        p.extend_from_slice(&[0x01, 0x00, 0x11, 0x10, 0x01]); // 0x10110001 = 1
        p.extend_from_slice(&[0x09, 0x00, 0x91, 0x20, 0x05]); // 0x20910009 = 5
        p.extend_from_slice(&[0x01, 0x00, 0x21, 0x30, 0xE8, 0x03]); // 0x30210001 = 1000
        p.extend_from_slice(&[0x01, 0x00, 0x52, 0x40, 0x00, 0xC2, 0x01, 0x00]); // 0x40520001 = 115200
        p.extend_from_slice(&[0x01, 0x00, 0x00, 0x50, 1, 2, 3, 4, 5, 6, 7, 8]);
        let answer = CfgValGet::decode(&p).unwrap();
        assert_eq!((answer.layer, answer.position), (0, 64));
        assert_eq!(
            answer.items,
            [
                CfgItem {
                    key: 0x1011_0001,
                    value: 1
                },
                CfgItem {
                    key: 0x2091_0009,
                    value: 5
                },
                CfgItem {
                    key: 0x3021_0001,
                    value: 1000
                },
                CfgItem {
                    key: 0x4052_0001,
                    value: 115_200
                },
                CfgItem {
                    key: 0x5000_0001,
                    value: 0x0807_0605_0403_0201
                },
            ]
        );
        assert!(
            answer
                .fields()
                .iter()
                .any(|f| f.value == "CFG-MSGOUT-UBX_NAV_PVT_USB = 5"),
            "{:?}",
            answer.fields()
        );

        // The last value is one byte short.
        assert_eq!(CfgValGet::decode(&p[..p.len() - 1]), None);
        // A poll (version 0) is not an answer.
        assert_eq!(
            CfgValGet::decode(&CfgValGet::poll(Layer::Ram, 0, &[1])),
            None
        );
    }

    #[test]
    fn builds_the_poll_and_set_payloads_byte_for_byte() {
        assert_eq!(
            CfgValGet::poll(Layer::Ram, 64, &[cfg_keys::MSGOUT_ALL]),
            [0x00, 0x00, 0x40, 0x00, 0xFF, 0xFF, 0x91, 0x00]
        );
        let items = [
            CfgItem {
                key: 0x2091_0009,
                value: 1,
            },
            CfgItem {
                key: 0x3021_0001,
                value: 1000,
            },
        ];
        assert_eq!(
            valset(LAYER_RAM, Transaction::Apply, &items),
            [
                0x01, 0x01, 0x03, 0x00, 0x09, 0x00, 0x91, 0x20, 0x01, 0x01, 0x00, 0x21, 0x30, 0xE8,
                0x03,
            ]
        );
    }
}
