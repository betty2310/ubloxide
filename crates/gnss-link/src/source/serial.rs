//! A receiver on a USB or UART serial port.
//!
//! Owner: the connect slice, which adds baud detection.

use std::io::{self, Read as _, Write as _};

use serialport::{SerialPort, SerialPortType};

use super::{ByteSource, Chunk, READ_WAIT, now};

/// The USB vendor ID of u-blox.
pub const UBLOX_USB_VID: u16 = 0x1546;

/// One serial port of this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortInfo {
    pub name: String,
    /// The port is the USB port of a u-blox receiver.
    pub is_ublox: bool,
    /// The USB product text, such as "u-blox GNSS receiver".
    pub product: Option<String>,
}

/// The serial ports, u-blox receivers first.
pub fn list_ports() -> io::Result<Vec<PortInfo>> {
    let mut ports: Vec<PortInfo> = serialport::available_ports()?
        .into_iter()
        .map(|port| {
            let usb = match port.port_type {
                SerialPortType::UsbPort(usb) => Some(usb),
                _ => None,
            };
            PortInfo {
                name: port.port_name,
                is_ublox: usb.as_ref().is_some_and(|usb| usb.vid == UBLOX_USB_VID),
                product: usb.and_then(|usb| usb.product),
            }
        })
        .collect();
    ports.sort_by(|a, b| {
        b.is_ublox
            .cmp(&a.is_ublox)
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(ports)
}

pub struct SerialSource {
    port: Box<dyn SerialPort>,
}

impl SerialSource {
    pub fn open(port: &str, baud: u32) -> io::Result<Self> {
        let port = serialport::new(port, baud).timeout(READ_WAIT).open()?;
        Ok(Self { port })
    }
}

impl ByteSource for SerialSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<Chunk> {
        match self.port.read(buf) {
            Ok(0) => Ok(Chunk::Idle),
            Ok(len) => Ok(Chunk::Data { len, time: now() }),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(Chunk::Idle)
            }
            Err(error) => Err(error),
        }
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.port.write_all(bytes)
    }
}
