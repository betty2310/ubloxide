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
}
