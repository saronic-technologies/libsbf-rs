use crate::util::binrw::{map_u2, map_u4, unmap_u2, unmap_u4};
use alloc::vec::Vec;
use binrw::binrw;

// GEOAlm Block 5897
#[binrw]
#[derive(Clone, Debug)]
pub struct GEOAlm {
    /// SIS time stamp, in 0.001 s.
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    /// SIS time stamp, in weeks.
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// ID of the SBAS satellite from which the almanac (message type 17) was received.
    pub prn: u8,
    /// Reserved for future use, to be ignored by decoding software.
    _reserved0: u8,
    /// Data ID of the almanac message.
    pub data_id: u8,
    /// Reserved for future use, to be ignored by decoding software.
    _reserved1: u8,
    /// Health and status bits of the satellite the almanac describes.
    pub health: u16,
    /// Time of applicability t0 of the almanac, in seconds.
    pub t_0: u32,
    /// x-component of satellite position in ECEF, in meters.
    pub xg: f64,
    /// y-component of satellite position in ECEF, in meters.
    pub yg: f64,
    /// z-component of satellite position in ECEF, in meters.
    pub zg: f64,
    /// x-component of satellite velocity in ECEF, in m/s.
    pub xgd: f64,
    /// y-component of satellite velocity in ECEF, in m/s.
    pub ygd: f64,
    /// z-component of satellite velocity in ECEF, in m/s.
    pub zgd: f64,
    /// Padding bytes.
    #[br(parse_with = binrw::helpers::until_eof)]
    pub padding: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::GEOAlm;
    use alloc::vec::Vec;
    use binrw::{io::Cursor, BinRead, BinWrite};

    // The first GEOAlm body in test-files/mega_test.sbf.
    const BODY: [u8; 64] = [
        24, 144, 129, 23, 63, 9, 121, 0, 0, 0, 17, 0, 0, 234, 89, 85, 0, 0, 0, 0, 163, 7, 132, 65,
        0, 0, 0, 0, 100, 7, 76, 193, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];

    #[test]
    fn reads_and_writes_capture_block() {
        let alm = GEOAlm::read_le(&mut Cursor::new(&BODY)).unwrap();
        assert_eq!(alm.tow, Some(394_367_000));
        assert_eq!(alm.wnc, Some(2367));
        assert_eq!(alm.prn, 121);
        assert_eq!(alm.data_id, 0);
        assert_eq!(alm.health, 17);
        assert_eq!(alm.t_0, 1_431_955_968);
        assert_eq!(alm.xg, 42_005_600.0);
        assert_eq!(alm.yg, -3_673_800.0);
        assert_eq!(alm.zg, 0.0);
        assert!(alm.padding.is_empty());

        let mut out = Vec::new();
        alm.write_le(&mut Cursor::new(&mut out)).unwrap();
        assert_eq!(out, BODY);
    }
}
