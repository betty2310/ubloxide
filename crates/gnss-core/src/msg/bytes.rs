//! Little-endian field readers for the decoders. The caller checks the
//! payload length first.

// The full set is here from the start, so that two slices do not add the
// same reader at the same time.
#![allow(dead_code)]

pub(crate) fn u16_at(p: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([p[at], p[at + 1]])
}

pub(crate) fn i16_at(p: &[u8], at: usize) -> i16 {
    u16_at(p, at) as i16
}

pub(crate) fn u32_at(p: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]])
}

pub(crate) fn i32_at(p: &[u8], at: usize) -> i32 {
    u32_at(p, at) as i32
}

/// A fixed-size text field that ends at the first NUL byte.
pub(crate) fn text(p: &[u8]) -> String {
    let end = p.iter().position(|&b| b == 0).unwrap_or(p.len());
    String::from_utf8_lossy(&p[..end]).trim().to_owned()
}
