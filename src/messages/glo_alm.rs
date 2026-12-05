use crate::util::{
    binrw::{map_u2, map_u4, unmap_u2, unmap_u4},
    signal::glonass_frequency_number,
};
use alloc::vec::Vec;
use binrw::binrw;

// GLOAlm Block 4005
#[binrw]
#[derive(Clone, Debug)]
pub struct GLOAlm {
    /// SIS time stamp, in 0.001 s.
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    /// SIS time stamp, in weeks.
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// ID of the GLONASS satellite of which the almanac is given in this block, the slot
    /// number plus 37.
    pub svid: u8,
    /// Frequency number of the GLONASS satellite of which the almanac is given in this
    /// block, with an offset of 8. For example, a value of 1 corresponds to frequency
    /// number -7.
    pub freq_nr: u8,
    /// Eccentricity at t_ln.
    pub epsilon: f32,
    /// Almanac reference time of week in GPS time frame, in seconds.
    pub t_oa: u32,
    /// Correction to the mean value of the inclination at t_ln, in semi-circles.
    pub delta_i: f32,
    /// Longitude of the first ascending node, in semi-circles.
    pub lambda: f32,
    /// Time of the first ascending node passage, in seconds.
    pub t_ln: f32,
    /// Argument of perigee at t_ln, in semi-circles.
    pub omega: f32,
    /// Correction to the mean value of the draconian period at t_ln, in s/orbital period.
    pub delta_t: f32,
    /// Rate of change of the draconian period, in s/orbital period².
    pub d_delta_t: f32,
    /// Coarse value of the satellite time correction at t_ln, in seconds.
    pub tau: f32,
    /// Almanac reference week number in GPS time frame, modulo 256.
    pub wn_a: u8,
    /// General health flag, 1 if the satellite is healthy.
    pub c: u8,
    /// Calendar day number within the four-year period.
    pub n: u16,
    /// 2-bit GLONASS-M satellite identifier, 01 for GLONASS-M and 00 otherwise.
    pub m: u8,
    /// Four-year interval number, starting from 1996. Only provided by GLONASS-M
    /// satellites.
    pub n_4: u8,
    /// Padding bytes.
    #[br(parse_with = binrw::helpers::until_eof)]
    pub padding: Vec<u8>,
}

impl GLOAlm {
    /// Frequency number of the satellite, from -7 to 6 for satellites launched after 2005 and
    /// up to 13 before that (supported in firmware prior to 1.5.x).
    pub fn frequency_number(&self) -> i8 {
        glonass_frequency_number(self.freq_nr)
    }
}

#[cfg(test)]
mod tests {
    use super::GLOAlm;
    use alloc::vec::Vec;
    use binrw::{io::Cursor, BinRead, BinWrite};

    // The first GLOAlm body in test-files/mega_test.sbf, padding included.
    const BODY: [u8; 52] = [
        96, 254, 67, 23, 63, 9, 38, 9, 0, 128, 251, 57, 128, 244, 3, 0, 0, 52, 35, 60, 160, 214,
        103, 191, 192, 126, 72, 70, 0, 96, 153, 189, 152, 3, 38, 197, 0, 0, 168, 58, 0, 0, 4, 185,
        63, 1, 251, 1, 1, 8, 64, 49,
    ];

    #[test]
    fn reads_and_writes_capture_block() {
        let alm = GLOAlm::read_le(&mut Cursor::new(&BODY)).unwrap();
        assert_eq!(alm.tow, Some(390_332_000));
        assert_eq!(alm.wnc, Some(2367));
        assert_eq!(alm.svid, 38);
        assert_eq!(alm.frequency_number(), 1);
        assert_eq!(alm.t_oa, 259_200);
        assert!((alm.epsilon - 4.797e-4).abs() < 1e-7);
        assert!((alm.t_ln - 12_831.69).abs() < 1e-2);
        assert!((alm.delta_t + 2656.2246).abs() < 1e-3);
        assert_eq!(alm.wn_a, 63);
        assert_eq!(alm.c, 1);
        assert_eq!(alm.n, 507);
        assert_eq!(alm.m, 1);
        assert_eq!(alm.n_4, 8);
        assert_eq!(alm.padding, [64, 49]);

        let mut out = Vec::new();
        alm.write_le(&mut Cursor::new(&mut out)).unwrap();
        assert_eq!(out, BODY);
    }
}
