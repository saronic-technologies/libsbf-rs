use crate::util::binrw::{map_u2, map_u4, unmap_u2, unmap_u4};
use alloc::vec::Vec;
use binrw::binrw;

// BDSAlm Block 4119
#[binrw]
#[derive(Clone, Debug)]
pub struct BDSAlm {
    /// SIS time stamp, in 0.001 s.
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    /// SIS time stamp, in weeks.
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// ID of the BeiDou satellite of which the almanac is given in this block.
    pub prn: u8,
    /// Almanac reference week number, modulo 256. This value relates to the BeiDou system
    /// time.
    pub wn_a: u8,
    /// Almanac reference time of week, in seconds, in BeiDou system time.
    pub t_oa: u32,
    /// Square root of the semi-major axis, in m^1/2.
    pub sqrt_a: f32,
    /// Eccentricity.
    pub e: f32,
    /// Argument of perigee, in semi-circles.
    pub omega: f32,
    /// Mean anomaly at reference time, in semi-circles.
    pub m_0: f32,
    /// Longitude of ascending node of orbit plane at weekly epoch, in semi-circles.
    pub omega_0: f32,
    /// Rate of right ascension, in semi-circles per second.
    pub omegadot: f32,
    /// Correction to the inclination at reference time, in semi-circles. The reference is
    /// 0.3 semi-circles for MEO and IGSO satellites and 0 for GEO satellites.
    pub delta_i: f32,
    /// SV clock bias, in seconds.
    pub a_f0: f32,
    /// SV clock drift, in s/s.
    pub a_f1: f32,
    /// Satellite health information, as broadcast in the almanac.
    pub health: u16,
    /// Padding bytes.
    #[br(parse_with = binrw::helpers::until_eof)]
    pub padding: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::BDSAlm;
    use alloc::vec::Vec;
    use binrw::{io::Cursor, BinRead, BinWrite};

    // The first BDSAlm body in test-files/mega_test.sbf, padding included.
    const BODY: [u8; 52] = [
        8, 243, 106, 23, 63, 9, 141, 243, 0, 0, 2, 0, 69, 235, 202, 69, 0, 64, 234, 57, 174, 30,
        16, 191, 70, 226, 49, 191, 70, 128, 101, 191, 0, 0, 190, 47, 0, 136, 18, 60, 0, 0, 163,
        185, 0, 0, 128, 44, 0, 0, 0, 0,
    ];

    #[test]
    fn reads_and_writes_capture_block() {
        let alm = BDSAlm::read_le(&mut Cursor::new(&BODY)).unwrap();
        assert_eq!(alm.tow, Some(392_885_000));
        assert_eq!(alm.wnc, Some(2367));
        assert_eq!(alm.prn, 141);
        assert_eq!(alm.wn_a, 243);
        assert_eq!(alm.t_oa, 131_072);
        // C01 is a GEO satellite: a semi-major axis of about 42 164 km.
        assert!((alm.sqrt_a - 6493.409).abs() < 1e-3);
        assert!((alm.e - 4.468e-4).abs() < 1e-7);
        assert_eq!(alm.health, 0);
        assert_eq!(alm.padding, [0, 0]);

        let mut out = Vec::new();
        alm.write_le(&mut Cursor::new(&mut out)).unwrap();
        assert_eq!(out, BODY);
    }
}
