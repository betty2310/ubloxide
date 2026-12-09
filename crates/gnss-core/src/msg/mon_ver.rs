//! UBX-MON-VER (0x0A 0x04): the receiver's software and hardware version.

use super::bytes::text;
use super::{Describe, Field};

const SW_LEN: usize = 30;
const HW_LEN: usize = 10;
const EXTENSION_LEN: usize = 30;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonVer {
    pub sw_version: String,
    pub hw_version: String,
    /// Lines such as "FWVER=HPG 1.51", "PROTVER=27.50", and "MOD=ZED-F9P".
    pub extensions: Vec<String>,
}

impl MonVer {
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < SW_LEN + HW_LEN {
            return None;
        }
        Some(Self {
            sw_version: text(&p[..SW_LEN]),
            hw_version: text(&p[SW_LEN..SW_LEN + HW_LEN]),
            extensions: p[SW_LEN + HW_LEN..]
                .as_chunks::<EXTENSION_LEN>()
                .0
                .iter()
                .map(|line| text(line))
                .collect(),
        })
    }

    /// The value of an extension line, such as "ZED-F9P" for "MOD".
    pub fn extension(&self, key: &str) -> Option<&str> {
        self.extensions
            .iter()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
    }
}

impl Describe for MonVer {
    fn fields(&self) -> Vec<Field> {
        let mut fields = vec![
            Field::new("swVersion", &self.sw_version),
            Field::new("hwVersion", &self.hw_version),
        ];
        fields.extend(
            self.extensions
                .iter()
                .map(|line| Field::new("extension", line)),
        );
        fields
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_module_and_firmware_from_the_extension_lines() {
        let mut payload = Vec::new();
        for (text, len) in [
            ("EXT CORE 1.00 (0fa0ae)", SW_LEN),
            ("00190000", HW_LEN),
            ("ROM BASE 0x118B2060", EXTENSION_LEN),
            ("FWVER=HPG 1.51", EXTENSION_LEN),
            ("MOD=ZED-F9P", EXTENSION_LEN),
        ] {
            let mut field = text.as_bytes().to_vec();
            field.resize(len, 0);
            payload.extend_from_slice(&field);
        }

        let ver = MonVer::decode(&payload).unwrap();
        assert_eq!(ver.hw_version, "00190000");
        assert_eq!(ver.extension("MOD"), Some("ZED-F9P"));
        assert_eq!(ver.extension("FWVER"), Some("HPG 1.51"));
        assert_eq!(ver.extension("PROTVER"), None);
        assert_eq!(MonVer::decode(&payload[..39]), None);
    }
}
