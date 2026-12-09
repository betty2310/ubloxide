//! Decoders for the NAV messages the first views use.
//!
//! Field offsets follow the u-blox F9 interface description. Each decoder
//! returns None when the payload is shorter than the fields it reads.

/// The GNSS fix type from NAV-PVT `fixType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FixType {
    #[default]
    NoFix,
    DeadReckoning,
    Fix2D,
    Fix3D,
    GnssDeadReckoning,
    TimeOnly,
}

impl FixType {
    fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Self::DeadReckoning,
            2 => Self::Fix2D,
            3 => Self::Fix3D,
            4 => Self::GnssDeadReckoning,
            5 => Self::TimeOnly,
            _ => Self::NoFix,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NoFix => "No fix",
            Self::DeadReckoning => "DR only",
            Self::Fix2D => "2D",
            Self::Fix3D => "3D",
            Self::GnssDeadReckoning => "GNSS + DR",
            Self::TimeOnly => "Time only",
        }
    }
}

/// The RTK state from NAV-PVT `flags.carrSoln`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarrierSolution {
    #[default]
    None,
    Float,
    Fixed,
}

/// Position, velocity, and time from UBX-NAV-PVT (0x01 0x07).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavPvt {
    pub itow_ms: u32,
    /// UTC date and time as year, month, day, hour, minute, second.
    pub utc: (u16, u8, u8, u8, u8, u8),
    pub fix_type: FixType,
    pub gnss_fix_ok: bool,
    pub carrier: CarrierSolution,
    pub num_sv: u8,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub height_msl_m: f64,
    pub h_acc_m: f64,
    pub v_acc_m: f64,
    pub ground_speed_mps: f64,
}

impl NavPvt {
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < 92 {
            return None;
        }
        let flags = p[21];
        Some(Self {
            itow_ms: u32_at(p, 0),
            utc: (
                u16::from_le_bytes([p[4], p[5]]),
                p[6],
                p[7],
                p[8],
                p[9],
                p[10],
            ),
            fix_type: FixType::from_byte(p[20]),
            gnss_fix_ok: flags & 0x01 != 0,
            carrier: match (flags >> 6) & 0x03 {
                1 => CarrierSolution::Float,
                2 => CarrierSolution::Fixed,
                _ => CarrierSolution::None,
            },
            num_sv: p[23],
            lon_deg: f64::from(i32_at(p, 24)) * 1e-7,
            lat_deg: f64::from(i32_at(p, 28)) * 1e-7,
            height_msl_m: f64::from(i32_at(p, 36)) * 1e-3,
            h_acc_m: f64::from(u32_at(p, 40)) * 1e-3,
            v_acc_m: f64::from(u32_at(p, 44)) * 1e-3,
            ground_speed_mps: f64::from(i32_at(p, 60)) * 1e-3,
        })
    }
}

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
    fn from_id(id: u8) -> Self {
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

/// One satellite from UBX-NAV-SAT (0x01 0x35).
#[derive(Clone, Debug, PartialEq)]
pub struct SatInfo {
    pub gnss: Gnss,
    pub sv_id: u8,
    pub cno_dbhz: u8,
    /// None when the receiver does not know the elevation yet.
    pub elevation_deg: Option<i8>,
    pub azimuth_deg: i16,
    /// The receiver uses this satellite in its navigation solution.
    pub used: bool,
}

impl SatInfo {
    /// A short name such as "G12".
    pub fn label(&self) -> String {
        format!("{}{}", self.gnss.prefix(), self.sv_id)
    }

    /// Decodes the satellite list of a NAV-SAT payload.
    pub fn decode_nav_sat(p: &[u8]) -> Option<Vec<Self>> {
        const HEADER: usize = 8;
        const BLOCK: usize = 12;
        let count = usize::from(*p.get(5)?);
        if p.len() < HEADER + count * BLOCK {
            return None;
        }
        let sats = p[HEADER..HEADER + count * BLOCK]
            .as_chunks::<BLOCK>()
            .0
            .iter()
            .map(|b| {
                let elevation = b[3] as i8;
                Self {
                    gnss: Gnss::from_id(b[0]),
                    sv_id: b[1],
                    cno_dbhz: b[2],
                    elevation_deg: (-90..=90).contains(&elevation).then_some(elevation),
                    azimuth_deg: i16::from_le_bytes([b[4], b[5]]),
                    used: u32_at(b, 8) & (1 << 3) != 0,
                }
            })
            .collect();
        Some(sats)
    }
}

fn u32_at(p: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]])
}

fn i32_at(p: &[u8], at: usize) -> i32 {
    u32_at(p, at) as i32
}
