//! Writes the raw bytes of one receiver to a `.ubx` file.
//!
//! Owner: the recorder slice, which adds the MON-VER and configuration
//! header and a regular `sync_data`.
//!
//! The receiver thread gives each chunk to the recorder before the framer
//! sees it. The data file has no buffer in this process: after `write`
//! returns, the bytes are with the operating system, so they survive a crash
//! of the app.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use gnss_core::time::StreamTime;
use gnss_core::time_index::{IndexEntry, MAGIC};

use crate::source::file::side_file;

/// The least time between two entries of the time index. A seek is then
/// exact to 0.1 s, and the index stays below 200 bytes per second.
const INDEX_STEP_MS: i64 = 100;

pub struct Recorder {
    path: PathBuf,
    data: File,
    index: File,
    written: u64,
    last_index_time: Option<StreamTime>,
}

impl Recorder {
    /// Creates `path` and its time index `path` + `.idx`. Fails when one of
    /// them exists, so a recording is never overwritten.
    pub fn create(path: &Path) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let create_new = |path: &Path| OpenOptions::new().write(true).create_new(true).open(path);
        let data = create_new(path)?;
        let mut index = create_new(&side_file(path))?;
        index.write_all(&MAGIC)?;
        Ok(Self {
            path: path.to_owned(),
            data,
            index,
            written: 0,
            last_index_time: None,
        })
    }

    /// Writes one chunk that arrived at `time`.
    pub fn write(&mut self, bytes: &[u8], time: StreamTime) -> io::Result<()> {
        let offset = self.written;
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
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Bytes in the `.ubx` file.
    pub fn written(&self) -> u64 {
        self.written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gnss_core::time_index::TimeIndex;

    #[test]
    fn writes_the_bytes_and_one_index_entry_per_step() {
        let dir = std::env::temp_dir().join(format!("ubloxide-recorder-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("session").join("rx1.ubx");

        let mut recorder = Recorder::create(&path).unwrap();
        recorder.write(b"abc", StreamTime(1000)).unwrap();
        recorder.write(b"de", StreamTime(1040)).unwrap(); // too soon for an index entry
        recorder.write(b"fghi", StreamTime(1100)).unwrap();
        assert_eq!(recorder.written(), 9);

        assert_eq!(fs::read(&path).unwrap(), b"abcdefghi");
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
                    offset: 5
                },
            ]
        );

        let again = Recorder::create(&path).map(|_| ()).unwrap_err();
        assert_eq!(again.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"abcdefghi");
        fs::remove_dir_all(&dir).unwrap();
    }
}
