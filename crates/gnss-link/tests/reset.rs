//! A cold start against a test receiver on TCP. The test receiver answers
//! NAV-STATUS polls with the time since it started. A hardware reset with
//! CFG-RST drops the link and starts that time again from 0, as a ZED-F9P
//! on USB does.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gnss_core::frame::FrameReader;
use gnss_core::ubx::{self, MessageKey};
use gnss_link::task::{TaskReport, TaskState};
use gnss_link::tasks::reset::{Reset, ResetKind};
use gnss_link::{Command, ReceiverConfig, ReceiverHandle, SourceSpec};

struct TestReceiver {
    started: Instant,
    /// The receiver ran this long before the test.
    uptime_before: Duration,
    obeys_reset: bool,
    /// The payload of each CFG-RST.
    resets: Vec<Vec<u8>>,
}

impl TestReceiver {
    fn new(obeys_reset: bool) -> Self {
        Self {
            started: Instant::now(),
            uptime_before: Duration::from_secs(3600),
            obeys_reset,
            resets: Vec::new(),
        }
    }

    /// Returns true when the receiver restarts, which drops the link.
    fn answer(&mut self, key: MessageKey, payload: &[u8], out: &mut Vec<u8>) -> bool {
        if key == MessageKey::NAV_STATUS {
            let msss = (self.uptime_before + self.started.elapsed()).as_millis() as u32;
            let mut status = vec![0; 16];
            status[12..16].copy_from_slice(&msss.to_le_bytes());
            out.extend(ubx::encode(MessageKey::NAV_STATUS, &status));
        } else if key == MessageKey::new(0x06, 0x04) {
            self.resets.push(payload.to_vec());
            if self.obeys_reset && payload[2] == 0x00 {
                self.started = Instant::now();
                self.uptime_before = Duration::ZERO;
                return true;
            }
        }
        false
    }
}

/// Serves the receiver, one link after the other: a restart drops the link,
/// and the receiver takes the next one.
fn serve(receiver: Arc<Mutex<TestReceiver>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(20)))
                .unwrap();
            let mut reader = FrameReader::default();
            let mut buf = [0; 4096];
            let mut restarted = false;
            while !restarted {
                let len = match stream.read(&mut buf) {
                    Ok(0) => return,
                    Ok(len) => len,
                    Err(_) => 0,
                };
                let mut out = Vec::new();
                reader.push(&buf[..len], |frame| {
                    if let Some(key) = frame.ubx_key() {
                        let mut receiver = receiver.lock().unwrap();
                        restarted |= receiver.answer(key, frame.payload(), &mut out);
                    }
                });
                if stream.write_all(&out).is_err() {
                    return;
                }
            }
        }
    });
    address
}

/// Runs `kind` against the receiver and returns how its task ended.
fn reset(receiver: &Arc<Mutex<TestReceiver>>, kind: ResetKind) -> TaskReport {
    let address = serve(receiver.clone());
    let handle = ReceiverHandle::spawn(ReceiverConfig::new(SourceSpec::Tcp { address }), || {});
    handle.send(Command::Run(Box::new(Reset::new(kind))));
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let report = handle.snapshot().link.task.clone();
        if let Some(report) = report.filter(|report| report.state != TaskState::Running) {
            return report;
        }
        assert!(Instant::now() < deadline, "the reset did not end");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_cold_start_clears_all_navigation_data_and_ends_when_the_receiver_is_back() {
    let receiver = Arc::new(Mutex::new(TestReceiver::new(true)));
    let report = reset(&receiver, ResetKind::Cold);
    assert_eq!((report.name, report.state), ("Cold start", TaskState::Done));
    // navBbrMask 0xFFFF (all navigation data), resetMode 0 (hardware reset).
    assert_eq!(
        receiver.lock().unwrap().resets,
        [vec![0xFF, 0xFF, 0x00, 0x00]]
    );
}

#[test]
fn a_reset_fails_when_the_receiver_keeps_running() {
    // The receiver answers NAV-STATUS, but its msss keeps counting, as when
    // the port does not take UBX input.
    let receiver = Arc::new(Mutex::new(TestReceiver::new(false)));
    let report = reset(&receiver, ResetKind::Warm);
    assert_eq!(report.name, "Warm start");
    assert!(
        matches!(&report.state, TaskState::Failed(why) if why.contains("did not restart")),
        "{report:?}"
    );
    assert_eq!(
        receiver.lock().unwrap().resets,
        [vec![0x01, 0x00, 0x00, 0x00]]
    );
}
