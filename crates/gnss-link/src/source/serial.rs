//! A receiver on a USB or UART serial port: the list of ports, the baud rate
//! detection, and the source.
//!
//! Owner: the connect slice.

use std::io::{self, Write as _};
use std::time::{Duration, Instant};

use gnss_core::frame::{FrameReader, Protocol};
use gnss_core::msg::{self, Message, MonVer};
use gnss_core::ubx::{self, MessageKey};
use serialport::{ClearBuffer, SerialPort, SerialPortType};

use super::{ByteSource, Chunk, READ_WAIT, now};

/// The USB vendor ID of u-blox.
pub const UBLOX_USB_VID: u16 = 0x1546;

/// The rates that [`detect_baud`] tries, in this order: 38400 is the
/// default of UART1 and UART2 on a ZED-F9P and a ZED-F9K, then the rates
/// that users set most.
pub const BAUD_RATES: [u32; 7] = [38_400, 115_200, 9_600, 230_400, 460_800, 921_600, 57_600];

/// The most time [`detect_baud`] listens at one rate. A receiver answers a
/// poll in less than 100 ms, and sends its NMEA sentences once per second.
const LISTEN_AT_ONE_RATE: Duration = Duration::from_millis(1100);

/// When to poll MON-VER a second time at a rate that has good frames.
const REPOLL_AFTER: Duration = Duration::from_millis(400);

/// At a wrong rate the bytes are noise. This many bytes without one good
/// frame end the try of that rate early. At 38400 baud it is less than
/// 0.1 s of data, so a burst of NMEA sentences at the right rate always has
/// a whole frame in it.
const NOISE_BYTES: usize = 256;

/// What kind of port this is. It also tells which receiver port is at the
/// other end of the cable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortKind {
    /// The USB port of a u-blox receiver. It ignores the baud rate.
    UbloxUsb,
    /// A USB-to-UART adapter, such as FTDI, CP210x, or CH340. The receiver
    /// is on one of its UARTs, at a baud rate that must match.
    UsbSerial,
    /// A serial port of the computer, Bluetooth, or a port of unknown kind.
    Other,
}

impl PortKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::UbloxUsb => "u-blox USB",
            Self::UsbSerial => "USB serial adapter",
            Self::Other => "Serial port",
        }
    }
}

/// One serial port of this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortInfo {
    pub name: String,
    pub kind: PortKind,
    /// The USB product text, such as "u-blox GNSS receiver" or "FT232R USB
    /// UART".
    pub product: Option<String>,
}

impl PortInfo {
    pub fn is_ublox(&self) -> bool {
        self.kind == PortKind::UbloxUsb
    }
}

/// The serial ports, u-blox receivers first.
pub fn list_ports() -> io::Result<Vec<PortInfo>> {
    let ports = serialport::available_ports()?
        .into_iter()
        .map(|port| {
            let (kind, product) = match port.port_type {
                SerialPortType::UsbPort(usb) if usb.vid == UBLOX_USB_VID => {
                    (PortKind::UbloxUsb, usb.product)
                }
                SerialPortType::UsbPort(usb) => (PortKind::UsbSerial, usb.product),
                _ => (PortKind::Other, None),
            };
            PortInfo {
                name: port.port_name,
                kind,
                product,
            }
        })
        .collect();
    Ok(sorted_without_dial_in(ports))
}

/// macOS lists each port twice: `/dev/cu.*` to call out and `/dev/tty.*`
/// to wait for a call. Opening both would split the bytes of one receiver
/// between two tabs, so only the `cu` port stays.
fn sorted_without_dial_in(mut ports: Vec<PortInfo>) -> Vec<PortInfo> {
    let callout: Vec<String> = ports
        .iter()
        .filter_map(|port| port.name.strip_prefix("/dev/cu.").map(str::to_owned))
        .collect();
    ports.retain(|port| {
        port.name
            .strip_prefix("/dev/tty.")
            .is_none_or(|name| !callout.iter().any(|c| c == name))
    });
    ports.sort_by(|a, b| {
        b.is_ublox()
            .cmp(&a.is_ublox())
            .then_with(|| a.name.cmp(&b.name))
    });
    ports
}

/// The kind of one port, from the list. None when the list does not have
/// it, such as a typed path or a port that is gone. macOS has each port as
/// `/dev/cu.*` and `/dev/tty.*`, and the list keeps only the `cu` name.
pub fn port_kind(name: &str) -> Option<PortKind> {
    let callout = name.replacen("/dev/tty.", "/dev/cu.", 1);
    list_ports()
        .ok()?
        .into_iter()
        .find(|port| port.name == name || port.name == callout)
        .map(|port| port.kind)
}

/// True when the port is there. A port goes away while its receiver
/// restarts or is unplugged, and comes back when the receiver enumerates on
/// USB again.
pub fn is_present(port: &str) -> bool {
    if cfg!(windows) {
        // A COM name is not a file. The list has each port that is there.
        port_kind(port).is_some()
    } else {
        // Also true for a path that the list does not have, such as a link
        // in /dev/serial/by-id, and false when the link goes away.
        std::path::Path::new(port).exists()
    }
}

/// The result of [`detect_baud`].
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub baud: u32,
    /// The answer to the MON-VER poll. None when the port sends good frames
    /// but no answer came, such as a UART with UBX input off.
    pub version: Option<MonVer>,
}

/// Finds the baud rate of a receiver on `port`. At each rate it polls
/// MON-VER and listens. The first rate with good frames wins. This takes
/// about 0.1 s when the first rate is right, and about 1 s for each rate
/// where the receiver is silent.
pub fn detect_baud(port: &str, rates: &[u32]) -> io::Result<Probe> {
    let first = rates.first().copied().unwrap_or(BAUD_RATES[0]);
    let mut serial = open_port(port, first)?;
    for &baud in rates {
        serial.set_baud_rate(baud)?;
        if let Some(probe) = listen(serial.as_mut(), baud)? {
            return Ok(probe);
        }
    }
    let tried: Vec<String> = rates.iter().map(u32::to_string).collect();
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!(
            "No receiver answered on {port} at {} baud.",
            tried.join(", ")
        ),
    ))
}

/// Polls MON-VER at the rate the port is set to, and listens.
fn listen(serial: &mut dyn SerialPort, baud: u32) -> io::Result<Option<Probe>> {
    // Bytes that came at the rate before are noise at this one.
    serial.clear(ClearBuffer::All)?;
    let poll = ubx::encode(MessageKey::MON_VER, &[]);
    serial.write_all(&poll)?;
    let start = Instant::now();
    let mut polled_again = false;
    let mut reader = FrameReader::default();
    let (mut bytes, mut frames, mut ubx_frames) = (0, 0, 0);
    let mut version = None;
    let mut buf = [0; 1024];
    while start.elapsed() < LISTEN_AT_ONE_RATE {
        let len = match read_port(serial, &mut buf)? {
            Chunk::Data { len, .. } => len,
            _ => continue,
        };
        bytes += len;
        reader.push(&buf[..len], |frame| {
            frames += 1;
            if let Protocol::Ubx(_) = frame.protocol {
                ubx_frames += 1;
            }
            if let Message::MonVer(answer) = msg::decode(&frame) {
                version = Some(answer);
            }
        });
        if version.is_some() {
            break;
        }
        if frames == 0 && bytes >= NOISE_BYTES {
            return Ok(None);
        }
        // Good frames but no answer yet: the first poll can be lost in the
        // noise right after the rate changed.
        if frames > 0 && !polled_again && start.elapsed() > REPOLL_AFTER {
            serial.write_all(&poll)?;
            polled_again = true;
        }
    }
    // One NMEA frame in noise can pass its checksum by chance. Two cannot.
    let found = version.is_some() || ubx_frames > 0 || frames >= 2;
    Ok(found.then_some(Probe { baud, version }))
}

/// Reads what came. Shared by the source and [`detect_baud`].
fn read_port(serial: &mut dyn SerialPort, buf: &mut [u8]) -> io::Result<Chunk> {
    match serial.read(buf) {
        // serialport reports a timeout as an error on every system, so 0
        // bytes is the end of the stream: the port is gone. Taking it for
        // a quiet port would spin this loop and show the tab as live.
        Ok(0) => Err(port_closed()),
        Ok(len) => Ok(Chunk::Data { len, time: now() }),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
            ) =>
        {
            Ok(Chunk::Idle)
        }
        // A hang-up on Linux and macOS.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Err(port_closed()),
        Err(error) => Err(error),
    }
}

/// Opens a port. On Linux, a user outside the dialout group gets
/// "Permission denied", so the error says how to fix that.
fn open_port(port: &str, baud: u32) -> io::Result<Box<dyn SerialPort>> {
    let opened = serialport::new(port, baud).timeout(READ_WAIT).open();
    opened.map_err(|error| {
        let error = io::Error::from(error);
        if cfg!(target_os = "linux") && error.kind() == io::ErrorKind::PermissionDenied {
            let hint = "Add yourself to the dialout group (sudo usermod -aG dialout $USER), then log in again.";
            return io::Error::new(error.kind(), format!("{error} on {port}. {hint}"));
        }
        error
    })
}

fn port_closed() -> io::Error {
    io::Error::new(
        io::ErrorKind::UnexpectedEof,
        "The serial port closed. Was the receiver unplugged?",
    )
}

pub struct SerialSource {
    port: Box<dyn SerialPort>,
}

impl SerialSource {
    pub fn open(port: &str, baud: u32) -> io::Result<Self> {
        Ok(Self {
            port: open_port(port, baud)?,
        })
    }
}

impl ByteSource for SerialSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<Chunk> {
        read_port(self.port.as_mut(), buf)
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.port.write_all(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(name: &str, kind: PortKind) -> PortInfo {
        PortInfo {
            name: name.to_owned(),
            kind,
            product: None,
        }
    }

    #[test]
    fn lists_u_blox_first_and_each_macos_port_once() {
        let ports = sorted_without_dial_in(vec![
            port("/dev/tty.Bluetooth-Incoming-Port", PortKind::Other),
            port("/dev/tty.usbmodem11301", PortKind::UbloxUsb),
            port("/dev/cu.usbserial-A1", PortKind::UsbSerial),
            port("/dev/cu.usbmodem11301", PortKind::UbloxUsb),
            port("/dev/tty.usbserial-A1", PortKind::UsbSerial),
        ]);
        let names: Vec<&str> = ports.iter().map(|port| port.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "/dev/cu.usbmodem11301",
                "/dev/cu.usbserial-A1",
                // No cu twin, so it stays.
                "/dev/tty.Bluetooth-Incoming-Port",
            ]
        );
    }

    /// A receiver on a pseudo terminal. It answers MON-VER and sends NMEA
    /// only while the other side of the terminal is set to `baud`, and noise
    /// at any other rate, as a real UART does.
    ///
    /// Linux only: on macOS, serialport sets each rate with the IOSSIOSPEED
    /// ioctl, which a USB or UART driver accepts but a pseudo terminal
    /// refuses with ENOTTY.
    #[cfg(target_os = "linux")]
    mod uart {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::thread;

        use std::io::Read as _;

        use serialport::TTYPort;

        use super::super::*;

        pub struct TestUart {
            pub path: String,
            stop: Arc<AtomicBool>,
            thread: Option<thread::JoinHandle<()>>,
        }

        impl TestUart {
            /// `baud: None` is a port with nothing on it.
            pub fn start(baud: Option<u32>) -> Self {
                let (mut master, slave) = TTYPort::pair().expect("a pseudo terminal");
                let path = slave.name().expect("the terminal has a name");
                master.set_timeout(Duration::from_millis(5)).unwrap();
                let stop = Arc::new(AtomicBool::new(false));
                let stopped = stop.clone();
                let thread = thread::spawn(move || {
                    let mut reader = FrameReader::default();
                    let mut buf = [0; 256];
                    let mut next_nmea = Instant::now();
                    while !stopped.load(Ordering::Relaxed) {
                        // The terminal settings belong to the terminal, so
                        // this handle sees the rate the probe sets.
                        let mut polled = false;
                        if let Ok(len) = master.read(&mut buf) {
                            reader.push(&buf[..len], |frame| {
                                polled |= frame.ubx_key() == Some(MessageKey::MON_VER);
                            });
                        }
                        let matches = baud.is_some() && slave.baud_rate().ok() == baud;
                        let out = if baud.is_none() {
                            Vec::new()
                        } else if !matches {
                            vec![0x55; 64]
                        } else if polled {
                            mon_ver()
                        } else if Instant::now() >= next_nmea {
                            next_nmea = Instant::now() + Duration::from_secs(1);
                            b"$GNGLL,,,,,,V,N*7A\r\n$GNGLL,,,,,,V,N*7A\r\n".to_vec()
                        } else {
                            Vec::new()
                        };
                        let _ = master.write_all(&out);
                    }
                    drop(slave);
                });
                Self {
                    path,
                    stop,
                    thread: Some(thread),
                }
            }
        }

        impl Drop for TestUart {
            fn drop(&mut self) {
                self.stop.store(true, Ordering::Relaxed);
                if let Some(thread) = self.thread.take() {
                    let _ = thread.join();
                }
            }
        }

        fn mon_ver() -> Vec<u8> {
            let mut payload = Vec::new();
            for (text, len) in [
                ("EXT CORE 1.00 (0fa0ae)", 30),
                ("00190000", 10),
                ("FWVER=HPG 1.51", 30),
                ("MOD=ZED-F9P", 30),
            ] {
                let mut field = text.as_bytes().to_vec();
                field.resize(len, 0);
                payload.extend_from_slice(&field);
            }
            ubx::encode(MessageKey::MON_VER, &payload)
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn finds_the_rate_where_the_receiver_answers() {
        let uart = uart::TestUart::start(Some(230_400));
        let started = Instant::now();
        let probe = detect_baud(&uart.path, &BAUD_RATES).unwrap();
        assert_eq!(probe.baud, 230_400);
        let version = probe.version.expect("the receiver answered MON-VER");
        assert_eq!(version.identity(), "ZED-F9P HPG 1.51");
        // Three wrong rates of noise end early; a full second at each
        // would take more than 3 s.
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn says_which_rates_it_tried_when_nothing_answers() {
        let uart = uart::TestUart::start(None);
        let error = detect_baud(&uart.path, &[38_400, 9_600]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(error.to_string().contains("38400, 9600 baud"), "{error}");
    }
}
