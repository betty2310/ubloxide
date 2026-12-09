//! The constellation ID that NAV-SAT, NAV-SIG, and other messages share.

/// A GNSS constellation, from the u-blox `gnssId` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Gnss {
    Gps,
    Sbas,
    Galileo,
    BeiDou,
    Qzss,
    Glonass,
    NavIc,
    Other(u8),
}

impl Gnss {
    pub fn from_id(id: u8) -> Self {
        match id {
            0 => Self::Gps,
            1 => Self::Sbas,
            2 => Self::Galileo,
            3 => Self::BeiDou,
            5 => Self::Qzss,
            6 => Self::Glonass,
            7 => Self::NavIc,
            other => Self::Other(other),
        }
    }

    /// The one-letter prefix used in RINEX and u-center, such as G for GPS.
    pub fn prefix(self) -> char {
        match self {
            Self::Gps => 'G',
            Self::Sbas => 'S',
            Self::Galileo => 'E',
            Self::BeiDou => 'C',
            Self::Qzss => 'J',
            Self::Glonass => 'R',
            Self::NavIc => 'I',
            Self::Other(_) => '?',
        }
    }

    /// The name of the signal with this u-blox `sigId`, such as "L2 CM" for
    /// GPS 4. None for a `sigId` that the F9 interface descriptions do not
    /// list.
    pub fn signal_name(self, sig_id: u8) -> Option<&'static str> {
        let name = match (self, sig_id) {
            (Self::Gps | Self::Sbas | Self::Qzss, 0) => "L1C/A",
            (Self::Gps, 3) => "L2 CL",
            (Self::Gps, 4) => "L2 CM",
            (Self::Gps, 6) => "L5 I",
            (Self::Gps, 7) => "L5 Q",
            (Self::Galileo, 0) => "E1 C",
            (Self::Galileo, 1) => "E1 B",
            (Self::Galileo, 3) => "E5a I",
            (Self::Galileo, 4) => "E5a Q",
            (Self::Galileo, 5) => "E5b I",
            (Self::Galileo, 6) => "E5b Q",
            (Self::Galileo, 8) => "E6 B",
            (Self::Galileo, 9) => "E6 C",
            (Self::Galileo, 10) => "E6 A",
            (Self::BeiDou, 0) => "B1I D1",
            (Self::BeiDou, 1) => "B1I D2",
            (Self::BeiDou, 2) => "B2I D1",
            (Self::BeiDou, 3) => "B2I D2",
            (Self::BeiDou, 4) => "B3I D1",
            (Self::BeiDou, 5) => "B1 Cp",
            (Self::BeiDou, 6) => "B1 Cd",
            (Self::BeiDou, 7) => "B2 ap",
            (Self::BeiDou, 8) => "B2 ad",
            (Self::BeiDou, 10) => "B3I D2",
            (Self::Qzss, 1) => "L1S",
            (Self::Qzss, 4) => "L2 CM",
            (Self::Qzss, 5) => "L2 CL",
            (Self::Qzss, 8) => "L5 I",
            (Self::Qzss, 9) => "L5 Q",
            (Self::Glonass, 0) => "L1 OF",
            (Self::Glonass, 2) => "L2 OF",
            (Self::NavIc, 0) => "L5 A",
            _ => return None,
        };
        Some(name)
    }
}
