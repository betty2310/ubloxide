//! UBX-MON-TXBUF (0x0A 0x08): how full the receiver's transmit buffers are.
//!
//! When a port cannot carry all the output messages, its buffer fills and
//! the receiver drops messages, so the recording has gaps. The F9 interface
//! description calls this message deprecated in favour of MON-COMMS, but
//! the HPG firmware still sends it.

use super::bytes::u16_at;
use super::{Describe, Field};

const LEN: usize = 28;
/// The bits of `errors` that say a port reached its buffer limit.
const LIMIT_BITS: u8 = 0x3F;
const MEM_BIT: u8 = 0x40;
const ALLOC_BIT: u8 = 0x80;

/// The receiver ports in the order of the arrays, by the port numbers of
/// the interface description.
pub const PORT_NAMES: [&str; 6] = ["I2C", "UART1", "UART2", "USB", "SPI", "Port 5"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonTxBuf {
    /// Bytes that wait in the transmit buffer of each port.
    pub pending: [u16; 6],
    /// The most use of each port's buffer in the last monitor period, in %.
    pub usage: [u8; 6],
    /// The most use of each port's buffer since start-up, in %.
    pub peak_usage: [u8; 6],
    /// The most use of the whole buffer in the last monitor period, in %.
    pub total_usage: u8,
    /// The most use of the whole buffer since start-up, in %.
    pub total_peak_usage: u8,
    /// The raw error bits: 0 to 5 are the limit of each port, 6 is a memory
    /// allocation error, and 7 is "TX buffer full".
    pub errors: u8,
}

impl MonTxBuf {
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < LEN {
            return None;
        }
        Some(Self {
            pending: std::array::from_fn(|port| u16_at(p, 2 * port)),
            usage: p[12..18].try_into().ok()?,
            peak_usage: p[18..24].try_into().ok()?,
            total_usage: p[24],
            total_peak_usage: p[25],
            errors: p[26],
        })
    }

    /// The ports that reached their buffer limit.
    pub fn ports_at_limit(&self) -> impl Iterator<Item = &'static str> + '_ {
        (0..6)
            .filter(|port| self.errors & LIMIT_BITS & (1 << port) != 0)
            .map(|port| PORT_NAMES[port])
    }

    pub fn memory_error(&self) -> bool {
        self.errors & MEM_BIT != 0
    }

    /// The transmit buffer was full, so the receiver dropped output.
    pub fn buffer_full(&self) -> bool {
        self.errors & ALLOC_BIT != 0
    }

    /// True when any error bit is set: data was or is being lost.
    pub fn overflow(&self) -> bool {
        self.errors != 0
    }
}

impl Describe for MonTxBuf {
    fn fields(&self) -> Vec<Field> {
        let mut fields: Vec<Field> = PORT_NAMES
            .iter()
            .enumerate()
            .map(|(port, name)| {
                Field::new(
                    "port",
                    format!(
                        "{name}: {} B pending, {} % used, {} % peak",
                        self.pending[port], self.usage[port], self.peak_usage[port]
                    ),
                )
            })
            .collect();
        fields.extend([
            Field::new("tUsage", format!("{} %", self.total_usage)),
            Field::new("tPeakusage", format!("{} %", self.total_peak_usage)),
            Field::new("errors", format!("0x{:02X}", self.errors)),
        ]);
        fields
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_buffer_use_and_the_error_bits() {
        // The payload of the MON-TXBUF frame at offset 2558 of
        // testdata/run1/rx1_usbmodem11301.ubx, copied from a hex dump. Its
        // pending counts are 0, so two are set here to test the byte order.
        let p = [
            0x10, 0x01, 0, 0, 0, 0, 0x2C, 0x01, 0, 0, 0, 0, // pending: 272 on I2C, 300 on USB
            0x00, 0x04, 0x00, 0x4B, 0x00, 0x00, // usage
            0x00, 0x07, 0x00, 0x4B, 0x00, 0x00, // peak usage
            0x4B, 0x4B, 0x00, 0x00,
        ];
        let buf = MonTxBuf::decode(&p).unwrap();
        assert_eq!(buf.pending, [272, 0, 0, 300, 0, 0]);
        assert_eq!(buf.usage, [0, 4, 0, 75, 0, 0]);
        assert_eq!(buf.peak_usage, [0, 7, 0, 75, 0, 0]);
        assert_eq!((buf.total_usage, buf.total_peak_usage), (75, 75));
        assert!(!buf.overflow());
        assert_eq!(MonTxBuf::decode(&p[..27]), None);

        // USB (bit 3) at its limit and the buffer full (bit 7).
        let mut full = p;
        full[26] = 0x88;
        let full = MonTxBuf::decode(&full).unwrap();
        assert!(full.overflow() && full.buffer_full() && !full.memory_error());
        assert_eq!(full.ports_at_limit().collect::<Vec<_>>(), ["USB"]);
    }
}
