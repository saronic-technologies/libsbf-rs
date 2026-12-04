use super::common::GalMessageType;
use crate::util::binrw::{map_u1_enum, map_u2, map_u4, unmap_u1_enum, unmap_u2, unmap_u4};
use alloc::vec::Vec;
use binrw::binrw;

// GALAlm Block 4003
#[binrw]
#[derive(Clone, Debug)]
pub struct GALAlm {
    /// SIS time stamp, in 0.001 s.
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    /// SIS time stamp, in weeks.
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// ID of the Galileo satellite from which the almanac was received, in the SBF range
    /// starting at 71 for E01.
    pub svid: u8,
    /// Navigation message the almanac was decoded from.
    #[br(map = map_u1_enum)]
    #[bw(map = unmap_u1_enum)]
    pub source: GalMessageType,
    /// Eccentricity.
    pub e: f32,
    /// Almanac reference time of week, in seconds.
    pub t_oa: u32,
    /// Correction to the inclination at reference time, relative to the nominal 56 degrees,
    /// in semi-circles.
    pub delta_i: f32,
    /// Rate of right ascension, in semi-circles per second.
    pub omegadot: f32,
    /// Difference between the square root of the semi-major axis and its nominal value
    /// (sqrt(29 600 km)), in m^1/2. Galileo broadcasts the almanac semi-major axis as this
    /// difference.
    pub delta_sqrt_a: f32,
    /// Longitude of ascending node of orbit plane at weekly epoch, in semi-circles.
    pub omega_0: f32,
    /// Argument of perigee, in semi-circles.
    pub omega: f32,
    /// Mean anomaly at reference time, in semi-circles.
    pub m_0: f32,
    /// SV clock drift, in s/s.
    pub a_f1: f32,
    /// SV clock bias, in seconds.
    pub a_f0: f32,
    /// Almanac reference week number, modulo 4.
    pub wn_a: u8,
    /// ID of the Galileo satellite of which the almanac is given in this block, in the SBF
    /// range starting at 71 for E01.
    pub svid_a: u8,
    /// Health bit field of the satellite the almanac describes, as broadcast in the
    /// almanac.
    pub health: u16,
    /// 4-bit issue of data of the almanac.
    pub ioda: u8,
    /// Padding bytes.
    #[br(parse_with = binrw::helpers::until_eof)]
    pub padding: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::GALAlm;
    use crate::GalMessageType;
    use alloc::vec::Vec;
    use binrw::{io::Cursor, BinRead, BinWrite};

    // The first GALAlm body in test-files/mega_test.sbf, padding included.
    const BODY: [u8; 56] = [
        184, 53, 105, 23, 63, 9, 85, 2, 0, 0, 112, 57, 120, 250, 5, 0, 0, 0, 136, 187, 0, 0, 0,
        177, 0, 0, 0, 61, 0, 0, 156, 188, 0, 184, 72, 62, 0, 232, 81, 191, 0, 0, 128, 44, 0, 0,
        104, 57, 3, 72, 9, 0, 13, 176, 228, 63,
    ];

    #[test]
    fn reads_and_writes_capture_block() {
        let alm = GALAlm::read_le(&mut Cursor::new(&BODY)).unwrap();
        assert_eq!(alm.tow, Some(392_771_000));
        assert_eq!(alm.wnc, Some(2367));
        assert_eq!(alm.svid, 85);
        assert!(matches!(alm.source, GalMessageType::INav));
        assert_eq!(alm.t_oa, 391_800);
        assert!((alm.e - 2.289e-4).abs() < 1e-7);
        assert!((alm.delta_sqrt_a - 0.03125).abs() < 1e-6);
        assert_eq!(alm.wn_a, 3);
        assert_eq!(alm.svid_a, 72);
        assert_eq!(alm.health, 9);
        assert_eq!(alm.ioda, 13);
        assert_eq!(alm.padding, [176, 228, 63]);

        let mut out = Vec::new();
        alm.write_le(&mut Cursor::new(&mut out)).unwrap();
        assert_eq!(out, BODY);
    }
}
