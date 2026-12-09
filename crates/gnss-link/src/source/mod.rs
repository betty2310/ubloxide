//! Where the bytes of one receiver come from.
//!
//! Each source has its own file and implements [`ByteSource`]. The receiver
//! thread treats all sources the same, so live data and files feed the same
//! views.

pub mod file;
pub mod serial;
pub mod tcp;

use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gnss_core::frame::FramerStats;
use gnss_core::playback::Checkpoint;
use gnss_core::state::ReceiverState;
use gnss_core::time::StreamTime;

/// How long a source waits for bytes before it returns [`Chunk::Idle`]. The
/// receiver thread reads its commands between two reads, so this is also
/// how fast it reacts to a command.
pub const READ_WAIT: Duration = Duration::from_millis(20);

/// Which source to open.
#[derive(Clone, Debug, PartialEq)]
pub enum SourceSpec {
    Serial {
        /// The port name, such as `/dev/cu.usbmodem11301` or `COM5`.
        port: String,
        baud: u32,
    },
    Tcp {
        /// Host and port, such as `192.168.1.20:2101`.
        address: String,
    },
    File {
        path: PathBuf,
        /// 1.0 plays at the recorded pace.
        speed: f64,
        /// Start again at the end. The stream clock continues, so the
        /// histories grow as they do with a live receiver.
        looping: bool,
    },
}

impl SourceSpec {
    /// A short name for a tab, such as "usbmodem11301" or "rx2.ubx".
    pub fn label(&self) -> String {
        match self {
            Self::Serial { port, .. } => {
                let name = port.rsplit(['/', '\\']).next().unwrap_or(port);
                name.trim_start_matches("cu.")
                    .trim_start_matches("tty.")
                    .to_owned()
            }
            Self::Tcp { address } => address.clone(),
            Self::File { path, .. } => path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into(),
            ),
        }
    }

    /// False for a file. A live source can be recorded and configured.
    pub fn is_live(&self) -> bool {
        !matches!(self, Self::File { .. })
    }
}

/// The result of one [`ByteSource::read`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chunk {
    /// `len` bytes are at the start of the buffer. They arrived at `time`.
    Data { len: usize, time: StreamTime },
    /// No bytes came during [`READ_WAIT`].
    Idle,
    /// A replay went back or jumped. The receiver thread takes the state of
    /// [`Replay::take_checkpoint`], or clears the state when there is none,
    /// and the bytes that follow continue from there.
    Restart,
    /// A file reached its end.
    End,
}

pub trait ByteSource: Send {
    /// Waits for bytes, but not longer than about [`READ_WAIT`].
    fn read(&mut self, buf: &mut [u8]) -> io::Result<Chunk>;

    /// Sends bytes to the receiver.
    fn write(&mut self, _bytes: &[u8]) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this source cannot send to a receiver",
        ))
    }

    /// The replay controls, for a source that plays a file.
    fn replay(&mut self) -> Option<&mut dyn Replay> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReplayCommand {
    Play,
    Pause,
    /// Go to this time. The state then shows the stream as it was there.
    Seek(StreamTime),
    Speed(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReplayStatus {
    pub start: StreamTime,
    pub end: StreamTime,
    pub position: StreamTime,
    pub playing: bool,
    pub speed: f64,
}

pub trait Replay {
    fn control(&mut self, command: ReplayCommand);
    fn status(&self) -> ReplayStatus;

    /// Called after the frames of each [`Chunk::Data`] went into the state,
    /// when the framer holds no bytes. The replay can keep a copy as a
    /// checkpoint; a copy is cheap.
    fn offer_state(&mut self, _state: &ReceiverState, _framer: FramerStats) {}

    /// Called after [`Chunk::Restart`]: the checkpoint the bytes that follow
    /// continue from. None starts from an empty state.
    fn take_checkpoint(&mut self) -> Option<Checkpoint> {
        None
    }
}

pub fn open(spec: &SourceSpec) -> io::Result<Box<dyn ByteSource>> {
    Ok(match spec {
        SourceSpec::Serial { port, baud } => Box::new(serial::SerialSource::open(port, *baud)?),
        SourceSpec::Tcp { address } => Box::new(tcp::TcpSource::connect(address)?),
        SourceSpec::File {
            path,
            speed,
            looping,
        } => Box::new(file::FileSource::open(path, *speed, *looping)?),
    })
}

/// The computer's UTC time. Live sources stamp their bytes with it.
pub fn now() -> StreamTime {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    StreamTime(since_epoch.as_millis() as i64)
}
