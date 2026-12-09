//! The output keys of the CFG-MSGOUT configuration group, and which product
//! has each one.
//!
//! No Rust crate has the u-blox key database. This table comes from the
//! CFG-MSGOUT tables of three interface descriptions: F9 HPG 1.32
//! (UBX-22008968) and HPG 1.51 (UBXDOC-963802114-13124) for the ZED-F9P, and
//! F9 LAP 1.30 (UBX-22005157) for the ZED-F9K. Each key ID was checked
//! against the key database of pyubx2. To add a firmware, extract its
//! CFG-MSGOUT table the same way and add the rows.
//!
//! Each message has five keys, one for each port, in the order I2C, UART1,
//! UART2, USB, SPI. The table keeps only the I2C key; [`Port`] gives the
//! others.

/// The CFG-VALGET wild card for all items of the CFG-MSGOUT group: the group
/// in bits 16 to 27, and 0xFFFF in the item part.
pub const MSGOUT_ALL: u32 = 0x0091_FFFF;

/// A port of the receiver. Each output message has one rate key per port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Port {
    I2c,
    Uart1,
    Uart2,
    Usb,
    Spi,
}

impl Port {
    pub const ALL: [Self; 5] = [Self::I2c, Self::Uart1, Self::Uart2, Self::Usb, Self::Spi];

    /// The part of a key name, such as "USB".
    pub fn name(self) -> &'static str {
        match self {
            Self::I2c => "I2C",
            Self::Uart1 => "UART1",
            Self::Uart2 => "UART2",
            Self::Usb => "USB",
            Self::Spi => "SPI",
        }
    }

    /// The distance of this port's key from the I2C key.
    fn offset(self) -> u32 {
        self as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Ubx,
    /// Standard NMEA sentences and the u-blox PUBX sentences.
    Nmea,
    Rtcm,
}

/// A receiver that has a key profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    /// ZED-F9P, HPG firmware.
    F9p,
    /// ZED-F9K, LAP firmware.
    F9k,
}

impl Product {
    /// The product of a MON-VER module name, such as "ZED-F9P".
    pub fn from_module(module: &str) -> Option<Self> {
        if module.contains("F9P") {
            Some(Self::F9p)
        } else if module.contains("F9K") {
            Some(Self::F9k)
        } else {
            None
        }
    }

    fn bit(self) -> u8 {
        match self {
            Self::F9p => F9P,
            Self::F9k => F9K,
        }
    }
}

/// One output message of the CFG-MSGOUT group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MsgOut {
    /// The key name without "CFG-MSGOUT-" and the port, such as "UBX_NAV_PVT".
    pub name: &'static str,
    i2c_key: u32,
    products: u8,
}

impl MsgOut {
    /// The rate key of this message on `port`.
    pub fn key(&self, port: Port) -> u32 {
        self.i2c_key + port.offset()
    }

    pub fn protocol(&self) -> Protocol {
        if self.name.starts_with("UBX_") {
            Protocol::Ubx
        } else if self.name.starts_with("RTCM_") {
            Protocol::Rtcm
        } else {
            Protocol::Nmea
        }
    }

    /// True when the interface description of `product` lists this message.
    pub fn is_in(&self, product: Product) -> bool {
        self.products & product.bit() != 0
    }
}

/// The messages that the interface descriptions of `product` list.
pub fn profile(product: Product) -> impl Iterator<Item = &'static MsgOut> {
    MSGOUT.iter().filter(move |msg| msg.is_in(product))
}

/// The message and the port of a CFG-MSGOUT key.
pub fn find_msgout(key: u32) -> Option<(&'static MsgOut, Port)> {
    MSGOUT.iter().find_map(|msg| {
        let port = Port::ALL.into_iter().find(|&port| msg.key(port) == key)?;
        Some((msg, port))
    })
}

/// The full key name, such as "CFG-MSGOUT-UBX_NAV_PVT_USB".
pub fn key_name(key: u32) -> Option<String> {
    let (msg, port) = find_msgout(key)?;
    Some(format!("CFG-MSGOUT-{}_{}", msg.name, port.name()))
}

const F9P: u8 = 1;
const F9K: u8 = 2;
const BOTH: u8 = F9P | F9K;

const fn row(name: &'static str, i2c_key: u32, products: u8) -> MsgOut {
    MsgOut {
        name,
        i2c_key,
        products,
    }
}

/// Sorted by key ID.
pub static MSGOUT: &[MsgOut] = &[
    // 126 messages.
    row("UBX_NAV_PVT", 0x20910006, BOTH),
    row("UBX_NAV_ORB", 0x20910010, BOTH),
    row("UBX_NAV_SAT", 0x20910015, BOTH),
    row("UBX_NAV_STATUS", 0x2091001a, BOTH),
    row("UBX_NAV_ATT", 0x2091001f, F9K),
    row("UBX_NAV_POSECEF", 0x20910024, BOTH),
    row("UBX_NAV_POSLLH", 0x20910029, BOTH),
    row("UBX_NAV_HPPOSECEF", 0x2091002e, BOTH),
    row("UBX_NAV_HPPOSLLH", 0x20910033, BOTH),
    row("UBX_NAV_DOP", 0x20910038, BOTH),
    row("UBX_NAV_VELECEF", 0x2091003d, BOTH),
    row("UBX_NAV_VELNED", 0x20910042, BOTH),
    row("UBX_NAV_TIMEGPS", 0x20910047, BOTH),
    row("UBX_NAV_TIMEGLO", 0x2091004c, BOTH),
    row("UBX_NAV_TIMEBDS", 0x20910051, BOTH),
    row("UBX_NAV_TIMEGAL", 0x20910056, BOTH),
    row("UBX_NAV_TIMEUTC", 0x2091005b, BOTH),
    row("UBX_NAV_TIMELS", 0x20910060, BOTH),
    row("UBX_NAV_CLOCK", 0x20910065, BOTH),
    row("UBX_NAV_SBAS", 0x2091006a, BOTH),
    row("UBX_NAV_ODO", 0x2091007e, F9P),
    row("UBX_NAV_COV", 0x20910083, BOTH),
    row("UBX_NAV_SVIN", 0x20910088, F9P),
    row("UBX_NAV_RELPOSNED", 0x2091008d, BOTH),
    row("UBX_TIM_VRFY", 0x20910092, BOTH),
    row("UBX_NAV_GEOFENCE", 0x209100a1, F9P),
    row("NMEA_ID_DTM", 0x209100a6, BOTH),
    row("NMEA_ID_RMC", 0x209100ab, BOTH),
    row("NMEA_ID_VTG", 0x209100b0, BOTH),
    row("NMEA_ID_GNS", 0x209100b5, BOTH),
    row("NMEA_ID_GGA", 0x209100ba, BOTH),
    row("NMEA_ID_GSA", 0x209100bf, BOTH),
    row("NMEA_ID_GSV", 0x209100c4, BOTH),
    row("NMEA_ID_GLL", 0x209100c9, BOTH),
    row("NMEA_ID_GRS", 0x209100ce, BOTH),
    row("NMEA_ID_GST", 0x209100d3, BOTH),
    row("NMEA_ID_ZDA", 0x209100d8, BOTH),
    row("NMEA_ID_GBS", 0x209100dd, BOTH),
    row("NMEA_ID_THS", 0x209100e2, F9K),
    row("NMEA_ID_VLW", 0x209100e7, F9P),
    row("PUBX_ID_POLYP", 0x209100ec, BOTH),
    row("PUBX_ID_POLYS", 0x209100f1, BOTH),
    row("PUBX_ID_POLYT", 0x209100f6, BOTH),
    row("UBX_ESF_STATUS", 0x20910105, F9K),
    row("UBX_ESF_ALG", 0x2091010f, F9K),
    row("UBX_ESF_INS", 0x20910114, F9K),
    row("UBX_NAV_EOE", 0x2091015f, BOTH),
    row("UBX_TIM_TM2", 0x20910178, BOTH),
    row("UBX_TIM_TP", 0x2091017d, BOTH),
    row("UBX_MON_RXR", 0x20910187, BOTH),
    row("UBX_MON_MSGPP", 0x20910196, BOTH),
    row("UBX_MON_TXBUF", 0x2091019b, BOTH),
    row("UBX_MON_RXBUF", 0x209101a0, BOTH),
    row("UBX_MON_IO", 0x209101a5, BOTH),
    row("UBX_MON_HW", 0x209101b4, BOTH),
    row("UBX_MON_HW2", 0x209101b9, BOTH),
    row("UBX_RXM_MEASX", 0x20910204, BOTH),
    row("UBX_RXM_SFRBX", 0x20910231, BOTH),
    row("UBX_LOG_INFO", 0x20910259, F9P),
    row("UBX_RXM_RLM", 0x2091025e, BOTH),
    row("UBX_RXM_RTCM", 0x20910268, BOTH),
    row("UBX_ESF_MEAS", 0x20910277, F9K),
    row("UBX_ESF_RAW", 0x2091029f, F9K),
    row("UBX_RXM_RAWX", 0x209102a4, BOTH),
    row("RTCM_3X_TYPE1005", 0x209102bd, F9P),
    row("RTCM_3X_TYPE1077", 0x209102cc, F9P),
    row("RTCM_3X_TYPE1087", 0x209102d1, F9P),
    row("RTCM_3X_TYPE1127", 0x209102d6, F9P),
    row("RTCM_3X_TYPE4072_0", 0x209102fe, F9P),
    row("RTCM_3X_TYPE1230", 0x20910303, F9P),
    row("UBX_NAV_EELL", 0x20910313, F9K),
    row("RTCM_3X_TYPE1097", 0x20910318, F9P),
    row("UBX_NAV_SLAS", 0x20910336, F9P),
    row("UBX_NAV_SIG", 0x20910345, BOTH),
    row("UBX_MON_COMMS", 0x2091034f, BOTH),
    row("UBX_MON_HW3", 0x20910354, BOTH),
    row("UBX_MON_RF", 0x20910359, BOTH),
    row("RTCM_3X_TYPE1074", 0x2091035e, F9P),
    row("RTCM_3X_TYPE1084", 0x20910363, F9P),
    row("RTCM_3X_TYPE1094", 0x20910368, F9P),
    row("RTCM_3X_TYPE1124", 0x2091036d, F9P),
    row("RTCM_3X_TYPE4072_1", 0x20910381, F9P),
    row("UBX_NAV_TIMEQZSS", 0x20910386, BOTH),
    row("UBX_MON_SPAN", 0x2091038b, BOTH),
    row("UBX_NAV_TIMETRUSTED", 0x209103a8, F9P),
    row("NMEA_ID_RLM", 0x20910400, BOTH),
    row("UBX_NAV_PL", 0x20910415, BOTH),
    row("UBX_NAV2_CLOCK", 0x20910430, BOTH),
    row("UBX_NAV2_COV", 0x20910435, BOTH),
    row("UBX_NAV2_DOP", 0x20910465, BOTH),
    row("UBX_NAV2_EELL", 0x20910470, F9K),
    row("UBX_NAV2_ODO", 0x20910475, F9P),
    row("UBX_NAV2_POSECEF", 0x20910480, BOTH),
    row("UBX_NAV2_POSLLH", 0x20910485, BOTH),
    row("UBX_NAV2_PVT", 0x20910490, BOTH),
    row("UBX_NAV2_SAT", 0x20910495, BOTH),
    row("UBX_NAV2_SBAS", 0x20910500, BOTH),
    row("UBX_NAV2_SIG", 0x20910505, BOTH),
    row("UBX_NAV2_SLAS", 0x20910510, F9P),
    row("UBX_NAV2_STATUS", 0x20910515, BOTH),
    row("UBX_NAV2_SVIN", 0x20910520, F9P),
    row("UBX_NAV2_TIMEBDS", 0x20910525, BOTH),
    row("UBX_NAV2_TIMEGAL", 0x20910530, BOTH),
    row("UBX_NAV2_TIMEGLO", 0x20910535, BOTH),
    row("UBX_NAV2_TIMEGPS", 0x20910540, BOTH),
    row("UBX_NAV2_TIMELS", 0x20910545, BOTH),
    row("UBX_NAV2_TIMEUTC", 0x20910550, BOTH),
    row("UBX_NAV2_VELECEF", 0x20910555, BOTH),
    row("UBX_NAV2_VELNED", 0x20910560, BOTH),
    row("UBX_NAV2_EOE", 0x20910565, BOTH),
    row("UBX_NAV2_TIMEQZSS", 0x20910575, F9P),
    row("UBX_RXM_SPARTN", 0x20910605, BOTH),
    row("UBX_NAV_PVAT", 0x2091062a, F9K),
    row("UBX_NAV2_PVAT", 0x2091062f, F9K),
    row("UBX_SEC_SIG", 0x20910634, BOTH),
    row("NMEA_NAV2_ID_RMC", 0x20910652, BOTH),
    row("NMEA_NAV2_ID_VTG", 0x20910657, BOTH),
    row("NMEA_NAV2_ID_GNS", 0x2091065c, BOTH),
    row("NMEA_NAV2_ID_GGA", 0x20910661, BOTH),
    row("NMEA_NAV2_ID_GSA", 0x20910666, BOTH),
    row("NMEA_NAV2_ID_GLL", 0x20910670, BOTH),
    row("NMEA_NAV2_ID_ZDA", 0x2091067f, BOTH),
    row("UBX_SEC_SIGLOG", 0x20910689, BOTH),
    row("UBX_MON_SYS", 0x2091069d, BOTH),
    row("UBX_RXM_COR", 0x209106b6, BOTH),
    row("UBX_SEC_OSNMA", 0x209106ca, F9P),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_each_port_the_key_of_the_interface_description() {
        // Key IDs copied from the interface descriptions.
        let expected = [
            ("CFG-MSGOUT-UBX_NAV_PVT_I2C", 0x2091_0006),
            ("CFG-MSGOUT-UBX_NAV_PVT_SPI", 0x2091_000a),
            ("CFG-MSGOUT-UBX_NAV_PVT_USB", 0x2091_0009),
            ("CFG-MSGOUT-UBX_RXM_RAWX_USB", 0x2091_02a7),
            ("CFG-MSGOUT-NMEA_ID_GGA_USB", 0x2091_00bd),
            ("CFG-MSGOUT-UBX_ESF_RAW_UART1", 0x2091_02a0),
            ("CFG-MSGOUT-UBX_SEC_SIG_USB", 0x2091_0637),
        ];
        for (name, key) in expected {
            assert_eq!(key_name(key).as_deref(), Some(name));
        }
        assert_eq!(key_name(0x2091_0005), None);
        assert!(
            MSGOUT
                .windows(2)
                .all(|pair| pair[0].key(Port::Spi) < pair[1].key(Port::I2c))
        );
    }

    #[test]
    fn the_profiles_differ_where_the_firmware_differs() {
        let names = |product| profile(product).map(|msg| msg.name).collect::<Vec<_>>();
        let (f9p, f9k) = (names(Product::F9p), names(Product::F9k));
        assert_eq!((f9p.len(), f9k.len()), (115, 102));
        for both in [
            "UBX_RXM_RAWX",
            "UBX_RXM_SFRBX",
            "UBX_SEC_SIG",
            "UBX_MON_SPAN",
            "NMEA_ID_GGA",
        ] {
            assert!(f9p.contains(&both) && f9k.contains(&both), "{both}");
        }
        // RTCM output and survey-in are base station features of the F9P.
        assert!(f9p.contains(&"RTCM_3X_TYPE1005") && !f9k.contains(&"RTCM_3X_TYPE1005"));
        assert!(f9p.contains(&"UBX_NAV_SVIN") && !f9k.contains(&"UBX_NAV_SVIN"));
        // Sensor fusion is in the F9K only.
        assert!(f9k.contains(&"UBX_ESF_INS") && !f9p.contains(&"UBX_ESF_INS"));
        assert!(f9k.contains(&"UBX_NAV_ATT") && !f9p.contains(&"UBX_NAV_ATT"));

        assert_eq!(Product::from_module("ZED-F9P"), Some(Product::F9p));
        assert_eq!(Product::from_module("ZED-F9K"), Some(Product::F9k));
        assert_eq!(Product::from_module("ZED-F9R"), None);
        let (msg, _) = find_msgout(0x2091_00ef).unwrap();
        assert_eq!(
            (msg.name, msg.protocol()),
            ("PUBX_ID_POLYP", Protocol::Nmea)
        );
    }
}
