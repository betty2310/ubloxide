//! Writes the raw bytes of one receiver to a `.ubx` file.
//!
//! Owner: the recorder slice.
//!
//! The file starts with a header: the receiver's newest MON-VER and its
//! configuration, as the UBX frames the receiver sent (see
//! `gnss_core::state::health::RecordingHeader`). A replay and u-center read
//! them as normal messages, so the file stays plain UBX.
//!
//! The receiver thread gives each chunk to the recorder before the framer
//! sees it. The data file has no buffer in this process: after `write`
//! returns, the bytes are with the operating system, so they survive a crash
//! of the app. Each [`SYNC_INTERVAL`] and at the end, the recorder asks the
//! operating system to put them on the disk, so they also survive a power
//! cut, such as an empty laptop battery in the field.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gnss_core::time::StreamTime;
use gnss_core::time_index::{IndexEntry, MAGIC};

use crate::source::file::side_file;

/// The least time between two entries of the time index. A seek is then
/// exact to 0.1 s, and the index stays below 200 bytes per second.
const INDEX_STEP_MS: i64 = 100;

/// How often the files go to the disk. A power cut loses at most this much.
pub const SYNC_INTERVAL: Duration = Duration::from_secs(1);

pub struct Recorder {
    path: PathBuf,
    data: File,
    index: File,
    written: u64,
    last_index_time: Option<StreamTime>,
    last_sync: Instant,
}

impl Recorder {
    /// Creates `path` and its time index `path` + `.idx`, and writes the
    /// `header` frames first. Fails when one of the files exists, so a
    /// recording is never overwritten.
    pub fn create<'a>(path: &Path, header: impl IntoIterator<Item = &'a [u8]>) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let create_new = |path: &Path| OpenOptions::new().write(true).create_new(true).open(path);
        let mut data = create_new(path)?;
        let mut index = create_new(&side_file(path))?;
        index.write_all(&MAGIC)?;
        let mut header_len = 0;
        for frame in header {
            data.write_all(frame)?;
            header_len += frame.len() as u64;
        }
        let mut recorder = Self {
            path: path.to_owned(),
            data,
            index,
            written: header_len,
            last_index_time: None,
            last_sync: Instant::now(),
        };
        recorder.sync()?;
        Ok(recorder)
    }

    /// Writes one chunk that arrived at `time`.
    pub fn write(&mut self, bytes: &[u8], time: StreamTime) -> io::Result<()> {
        // The first index entry also covers the header, so every byte of
        // the file has a time.
        let offset = if self.last_index_time.is_none() {
            0
        } else {
            self.written
        };
        self.data.write_all(bytes)?;
        self.written += bytes.len() as u64;

        let due = self
            .last_index_time
            .is_none_or(|last| time.millis() - last.millis() >= INDEX_STEP_MS);
        if due {
            self.index
                .write_all(&IndexEntry { time, offset }.encode())?;
            self.last_index_time = Some(time);
        }
        if self.last_sync.elapsed() >= SYNC_INTERVAL {
            self.sync()?;
        }
        Ok(())
    }

    /// Puts the bytes written so far on the disk.
    fn sync(&mut self) -> io::Result<()> {
        self.data.sync_data()?;
        self.index.sync_data()?;
        self.last_sync = Instant::now();
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Bytes in the `.ubx` file, with the header.
    pub fn written(&self) -> u64 {
        self.written
    }
}

impl Drop for Recorder {
    /// A stop or a closed tab puts the last bytes on the disk.
    fn drop(&mut self) {
        let _ = self.sync();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gnss_core::time_index::TimeIndex;

    #[test]
    fn writes_the_header_then_the_bytes_and_one_index_entry_per_step() {
        let dir = std::env::temp_dir().join(format!("ubloxide-recorder-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("session").join("rx1.ubx");

        let header: [&[u8]; 2] = [b"VER", b"CFG"];
        let mut recorder = Recorder::create(&path, header).unwrap();
        recorder.write(b"abc", StreamTime(1000)).unwrap();
        recorder.write(b"de", StreamTime(1040)).unwrap(); // too soon for an index entry
        recorder.write(b"fghi", StreamTime(1100)).unwrap();
        assert_eq!(recorder.written(), 15);
        drop(recorder);

        assert_eq!(fs::read(&path).unwrap(), b"VERCFGabcdefghi");
        let index = TimeIndex::decode(&fs::read(dir.join("session").join("rx1.ubx.idx")).unwrap());
        assert_eq!(
            index.unwrap().entries(),
            [
                IndexEntry {
                    time: StreamTime(1000),
                    offset: 0
                },
                IndexEntry {
                    time: StreamTime(1100),
                    offset: 11
                },
            ]
        );

        let again = Recorder::create(&path, []).map(|_| ()).unwrap_err();
        assert_eq!(again.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"VERCFGabcdefghi");
        fs::remove_dir_all(&dir).unwrap();
    }
}
