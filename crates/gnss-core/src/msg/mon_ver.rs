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

    /// The module, such as "ZED-F9P" or "ZED-F9K".
    pub fn module(&self) -> Option<&str> {
        self.extension("MOD")
    }

    /// The firmware, such as "HPG 1.51" on a ZED-F9P or "LAP 1.50" on a
    /// ZED-F9K.
    pub fn firmware(&self) -> Option<&str> {
        self.extension("FWVER")
    }

    /// The module and the firmware in one short line, such as "ZED-F9P HPG
    /// 1.51". Old firmware has no MOD line and a receiver in safe boot has
    /// no FWVER line, so each part falls back to what the receiver sent.
    pub fn identity(&self) -> String {
        let parts = match (self.module(), self.firmware()) {
            (Some(module), Some(firmware)) => vec![module, firmware],
            (Some(module), None) => vec![module, self.sw_version.as_str()],
            (None, Some(firmware)) => vec![firmware],
            (None, None) => vec![self.sw_version.as_str()],
        };
        parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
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

    fn payload(extensions: &[&str]) -> Vec<u8> {
        let mut payload = Vec::new();
        let fields = [("EXT CORE 1.00 (0fa0ae)", SW_LEN), ("00190000", HW_LEN)];
        let lines = extensions.iter().map(|line| (*line, EXTENSION_LEN));
        for (text, len) in fields.into_iter().chain(lines) {
            let mut field = text.as_bytes().to_vec();
            field.resize(len, 0);
            payload.extend_from_slice(&field);
        }
        payload
    }

    #[test]
    fn reads_the_module_and_firmware_from_the_extension_lines() {
        let payload = payload(&["ROM BASE 0x118B2060", "FWVER=HPG 1.51", "MOD=ZED-F9P"]);
        let ver = MonVer::decode(&payload).unwrap();
        assert_eq!(ver.hw_version, "00190000");
        assert_eq!(ver.module(), Some("ZED-F9P"));
        assert_eq!(ver.firmware(), Some("HPG 1.51"));
        assert_eq!(ver.extension("PROTVER"), None);
        assert_eq!(ver.identity(), "ZED-F9P HPG 1.51");
        assert_eq!(MonVer::decode(&payload[..39]), None);
    }

    #[test]
    fn names_a_receiver_without_a_module_or_firmware_line() {
        // "MODEL=x" must not match the key "MOD".
        let no_module = MonVer::decode(&payload(&["MODEL=x", "FWVER=LAP 1.50"])).unwrap();
        assert_eq!(no_module.module(), None);
        assert_eq!(no_module.identity(), "LAP 1.50");

        let safe_boot = MonVer::decode(&payload(&["MOD=ZED-F9P"])).unwrap();
        assert_eq!(safe_boot.identity(), "ZED-F9P EXT CORE 1.00 (0fa0ae)");

        let bare = MonVer::decode(&payload(&[])).unwrap();
        assert_eq!(bare.identity(), "EXT CORE 1.00 (0fa0ae)");
    }
}
