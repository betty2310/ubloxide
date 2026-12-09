//! Replays a recorded `.ubx` file at the pace of the recording.
//!
//! Owner: the replay slice.
//!
//! The source gives the receiver thread the raw bytes of one epoch when that
//! epoch is due. The thread then parses them as it parses live bytes. The
//! source keeps only the epoch index in memory, not the file.
//!
//! A seek to an earlier time starts the file again and reads without a pause
//! up to the target, so the state is the same as after a normal play to that
//! time. For a file of many hours this is slow; state checkpoints can make
//! it fast later.

use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use gnss_core::playback::{IndexBuilder, ReplayIndex};
use gnss_core::time::StreamTime;
use gnss_core::time_index::TimeIndex;

use super::{ByteSource, Chunk, READ_WAIT, Replay, ReplayCommand, ReplayStatus};

const MIN_SPEED: f64 = 0.01;

pub struct FileSource {
    file: File,
    index: ReplayIndex,
    /// The epoch to read next, and how many of its bytes are read.
    next_epoch: usize,
    read_in_epoch: u64,
    /// Added to the epoch times. It grows by one file length for each loop.
    lap_offset_ms: i64,
    looping: bool,
    playing: bool,
    speed: f64,
    /// A wall time and the stream time that is due then. None after a
    /// change of pace; the next epoch then sets it.
    anchor: Option<(Instant, StreamTime)>,
    /// Epochs before this time are read without a pause.
    catch_up_to: Option<StreamTime>,
    restart_pending: bool,
    end_reported: bool,
    position: StreamTime,
}

impl FileSource {
    pub fn open(path: &Path, speed: f64, looping: bool) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let mut builder = IndexBuilder::default();
        let mut buf = vec![0; 64 * 1024];
        loop {
            let len = file.read(&mut buf)?;
            if len == 0 {
                break;
            }
            builder.push(&buf[..len]);
        }
        let times = std::fs::read(side_file(path))
            .ok()
            .and_then(|bytes| TimeIndex::decode(&bytes));
        let index = builder.finish(times.as_ref());
        Ok(Self {
            position: index.start(),
            file,
            index,
            next_epoch: 0,
            read_in_epoch: 0,
            lap_offset_ms: 0,
            looping,
            playing: true,
            speed: speed.max(MIN_SPEED),
            anchor: None,
            catch_up_to: None,
            restart_pending: false,
            end_reported: false,
        })
    }

    /// The stream time from the first epoch of one loop to the first epoch
    /// of the next loop: the length of the file plus one usual epoch.
    fn lap_length_ms(&self) -> i64 {
        let epochs = self.index.epochs();
        // The bytes before the first NAV-PVT are an epoch with no time of
        // their own, so count the steps where the time rises.
        let steps = epochs
            .windows(2)
            .filter(|pair| pair[0].time < pair[1].time)
            .count();
        let span = self.index.end().millis() - self.index.start().millis();
        span + (span / steps.max(1) as i64).max(1)
    }
}

/// The path of a recording's time index: `rx1.ubx` has `rx1.ubx.idx`.
pub fn side_file(recording: &Path) -> std::path::PathBuf {
    let mut name = recording.as_os_str().to_owned();
    name.push(".idx");
    name.into()
}

impl ByteSource for FileSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<Chunk> {
        if std::mem::take(&mut self.restart_pending) {
            return Ok(Chunk::Restart);
        }
        if self.next_epoch >= self.index.epochs().len() {
            // A file whose epochs all have one time, such as a file with no
            // NAV-PVT, has no length to pace a loop with. It plays one time.
            if self.looping && self.index.start() < self.index.end() {
                self.lap_offset_ms += self.lap_length_ms();
                self.next_epoch = 0;
            } else {
                thread::sleep(READ_WAIT);
                let first_time = !std::mem::replace(&mut self.end_reported, true);
                return Ok(if first_time { Chunk::End } else { Chunk::Idle });
            }
        }

        let epoch = self.index.epochs()[self.next_epoch];
        let time = StreamTime(epoch.time.millis() + self.lap_offset_ms);
        let catching_up = self.catch_up_to.is_some_and(|target| epoch.time < target);
        if !catching_up {
            if self.catch_up_to.take().is_some() {
                self.anchor = None;
            }
            if !self.playing {
                thread::sleep(READ_WAIT);
                return Ok(Chunk::Idle);
            }
            let (anchor_at, anchor_time) = *self.anchor.get_or_insert((Instant::now(), time));
            let ahead =
                Duration::from_secs_f64(time.seconds_since(anchor_time).max(0.0) / self.speed);
            let wait = (anchor_at + ahead).saturating_duration_since(Instant::now());
            if !wait.is_zero() {
                thread::sleep(wait.min(READ_WAIT));
                if wait > READ_WAIT {
                    return Ok(Chunk::Idle);
                }
            }
        }

        let range = self.index.byte_range(self.next_epoch);
        let from = range.start + self.read_in_epoch;
        let len = (range.end - from).min(buf.len() as u64) as usize;
        self.file.seek(SeekFrom::Start(from))?;
        self.file.read_exact(&mut buf[..len])?;
        self.read_in_epoch += len as u64;
        if from + len as u64 == range.end {
            self.next_epoch += 1;
            self.read_in_epoch = 0;
        }
        self.position = time;
        Ok(if len == 0 {
            Chunk::Idle
        } else {
            Chunk::Data { len, time }
        })
    }

    fn replay(&mut self) -> Option<&mut dyn Replay> {
        Some(self)
    }
}

impl Replay for FileSource {
    fn control(&mut self, command: ReplayCommand) {
        // The next epoch sets a new anchor for the new pace.
        self.anchor = None;
        match command {
            ReplayCommand::Play => self.playing = true,
            ReplayCommand::Pause => self.playing = false,
            ReplayCommand::Speed(speed) => self.speed = speed.max(MIN_SPEED),
            ReplayCommand::Seek(target) => {
                // The catch-up stops at the first epoch that is not before
                // the target. Without a limit, a target after the last
                // epoch never stops it in a looping replay.
                let target = target.min(self.index.end());
                let file_time = StreamTime(self.position.millis() - self.lap_offset_ms);
                if target <= file_time || self.lap_offset_ms != 0 {
                    self.next_epoch = 0;
                    self.read_in_epoch = 0;
                    self.lap_offset_ms = 0;
                    self.restart_pending = true;
                }
                self.catch_up_to = Some(target);
                self.end_reported = false;
            }
        }
    }

    fn status(&self) -> ReplayStatus {
        ReplayStatus {
            start: self.index.start(),
            end: self.index.end(),
            position: self.position,
            playing: self.playing,
            speed: self.speed,
        }
    }
}
