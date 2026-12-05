use crate::util::binrw::{map_u2, map_u4, unmap_u2, unmap_u4};
use alloc::vec::Vec;
use binrw::binrw;

// GPSAlm Block 5892
#[binrw]
#[derive(Clone, Debug)]
pub struct GPSAlm {
    /// SIS time stamp, in 0.001 s.
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    /// SIS time stamp, in weeks.
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// ID of the GPS satellite of which the almanac is given in this block.
    pub prn: u8,
    /// Reserved for future use, to be ignored by decoding software.
    _reserved: u8,
    /// Eccentricity.
    pub e: f32,
    /// Almanac reference time of week, in seconds.
    pub t_oa: u32,
    /// Correction to the inclination at reference time, relative to 0.3 semi-circles, in
    /// semi-circles.
    pub delta_i: f32,
    /// Rate of right ascension, in semi-circles per second.
    pub omegadot: f32,
    /// Square root of the semi-major axis, in m^1/2.
    pub sqrt_a: f32,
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
    /// Almanac reference week number, modulo 256.
    pub wn_a: u8,
    /// 4-bit anti-spoofing flag and satellite configuration, from page 25 of subframe 4.
    pub config: u8,
    /// 8-bit health word from the almanac page of this satellite.
    pub health8: u8,
    /// 6-bit health word from page 25 of subframe 4 or 5.
    pub health6: u8,
    /// Padding bytes.
    #[br(parse_with = binrw::helpers::until_eof)]
    pub padding: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::GPSAlm;
    use alloc::vec::Vec;
    use binrw::{io::Cursor, BinRead, BinWrite};

    // The first GPSAlm body in test-files/mega_test.sbf.
    const BODY: [u8; 52] = [
        96, 212, 74, 23, 63, 9, 1, 0, 0, 224, 12, 58, 0, 176, 7, 0, 0, 144, 175, 59, 0, 0, 48, 177,
        101, 13, 161, 69, 120, 71, 34, 63, 160, 238, 125, 61, 234, 100, 14, 191, 0, 0, 64, 45, 0,
        128, 141, 57, 63, 12, 0, 0,
    ];

    #[test]
    fn reads_and_writes_capture_block() {
        let alm = GPSAlm::read_le(&mut Cursor::new(&BODY)).unwrap();
        assert_eq!(alm.tow, Some(390_780_000));
        assert_eq!(alm.wnc, Some(2367));
        assert_eq!(alm.prn, 1);
        assert_eq!(alm.t_oa, 503_808);
        assert!((alm.e - 5.374e-4).abs() < 1e-7);
        assert!((alm.sqrt_a - 5153.674).abs() < 1e-3);
        assert_eq!(alm.wn_a, 63);
        assert_eq!(alm.config, 12);
        assert_eq!(alm.health8, 0);
        assert_eq!(alm.health6, 0);
        assert!(alm.padding.is_empty());

        let mut out = Vec::new();
        alm.write_le(&mut Cursor::new(&mut out)).unwrap();
        assert_eq!(out, BODY);
    }
}
