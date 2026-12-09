//! The side file of a recording: which computer time each part of the
//! `.ubx` file arrived at.
//!
//! The recorder writes `<name>.ubx.idx` next to `<name>.ubx`. Replay uses it
//! to seek, to play at the recorded pace, and to line up files from several
//! receivers. The `.ubx` file stays plain, so u-center can open it.
//!
//! Format: the 8 bytes `UBXIDX1\n`, then one 16-byte entry for each chunk
//! the recorder wrote: the time as Unix milliseconds (i64, little-endian)
//! and the file offset of the chunk's first byte (u64, little-endian).

use crate::time::StreamTime;

pub const MAGIC: [u8; 8] = *b"UBXIDX1\n";
pub const ENTRY_LEN: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexEntry {
    pub time: StreamTime,
    pub offset: u64,
}

impl IndexEntry {
    pub fn encode(self) -> [u8; ENTRY_LEN] {
        let mut bytes = [0; ENTRY_LEN];
        bytes[..8].copy_from_slice(&self.time.millis().to_le_bytes());
        bytes[8..].copy_from_slice(&self.offset.to_le_bytes());
        bytes
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimeIndex {
    /// In file order, so the offsets rise.
    entries: Vec<IndexEntry>,
}

impl TimeIndex {
    /// Reads a side file. Returns None when the bytes do not start with
    /// [`MAGIC`]. A half-written last entry, from a crash, is ignored.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let entries = bytes
            .strip_prefix(&MAGIC)?
            .as_chunks::<ENTRY_LEN>()
            .0
            .iter()
            .map(|entry| {
                let (time, offset) = entry.split_at(8);
                IndexEntry {
                    time: StreamTime(i64::from_le_bytes(time.try_into().unwrap())),
                    offset: u64::from_le_bytes(offset.try_into().unwrap()),
                }
            })
            .collect();
        Some(Self { entries })
    }

    pub fn entries(&self) -> &[IndexEntry] {
        &self.entries
    }

    /// When the byte at `offset` arrived: the time of the chunk that holds it.
    pub fn time_at(&self, offset: u64) -> Option<StreamTime> {
        let after = self.entries.partition_point(|entry| entry.offset <= offset);
        Some(self.entries.get(after.checked_sub(1)?)?.time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_chunk_that_holds_an_offset_and_ignores_a_cut_entry() {
        let written = [
            IndexEntry {
                time: StreamTime(1_796_000_000_000),
                offset: 0,
            },
            IndexEntry {
                time: StreamTime(1_796_000_000_100),
                offset: 512,
            },
            IndexEntry {
                time: StreamTime(1_796_000_001_000),
                offset: 900,
            },
        ];
        let mut file = MAGIC.to_vec();
        written
            .iter()
            .for_each(|entry| file.extend_from_slice(&entry.encode()));
        file.extend_from_slice(&[0xAA; 7]); // the app stopped in the middle of an entry

        let index = TimeIndex::decode(&file).unwrap();
        assert_eq!(index.entries(), written);
        assert_eq!(index.time_at(0), Some(written[0].time));
        assert_eq!(index.time_at(511), Some(written[0].time));
        assert_eq!(index.time_at(512), Some(written[1].time));
        assert_eq!(index.time_at(1_000_000), Some(written[2].time));

        assert_eq!(TimeIndex::decode(b"not an index"), None);
        assert_eq!(TimeIndex::default().time_at(0), None);
    }
}
