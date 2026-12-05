use crate::util::{
    binrw::{map_u2, map_u4, unmap_u2, unmap_u4},
    signal::glonass_frequency_number,
};
use alloc::vec::Vec;
use binrw::binrw;

// GLOTime Block 4036
#[binrw]
#[derive(Clone, Debug)]
pub struct GLOTime {
    /// SIS time stamp, in 0.001 s.
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    /// SIS time stamp, in weeks.
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// ID of the GLONASS satellite from which the time parameters were received, the slot
    /// number plus 37.
    pub svid: u8,
    /// Frequency number of the GLONASS satellite from which the time parameters were
    /// received, with an offset of 8. For example, a value of 1 corresponds to frequency
    /// number -7.
    pub freq_nr: u8,
    /// Four-year interval number, starting from 1996.
    pub n_4: u8,
    /// Notification of a leap second at the end of the current quarter.
    pub kp: u8,
    /// Calendar day number within the four-year period.
    pub n: u16,
    /// Fractional part of the offset between GPS time and GLONASS time, in seconds.
    pub tau_gps: f32,
    /// Correction of GLONASS time to UTC(SU), in seconds.
    pub tau_c: f64,
    /// Difference between UT1 and UTC at the start of the current day, in seconds.
    pub b1: f32,
    /// Daily change of the difference between UT1 and UTC, in seconds per mean solar day.
    pub b2: f32,
    /// Padding bytes.
    #[br(parse_with = binrw::helpers::until_eof)]
    pub padding: Vec<u8>,
}

impl GLOTime {
    /// Frequency number of the satellite, from -7 to 6 for satellites launched after 2005 and
    /// up to 13 before that (supported in firmware prior to 1.5.x).
    pub fn frequency_number(&self) -> i8 {
        glonass_frequency_number(self.freq_nr)
    }
}

#[cfg(test)]
mod tests {
    use super::GLOTime;
    use alloc::vec::Vec;
    use binrw::{io::Cursor, BinRead, BinWrite};

    // The GLOTime body in test-files/mega_test.sbf.
    const BODY: [u8; 32] = [
        224, 69, 129, 23, 63, 9, 54, 12, 8, 0, 251, 1, 0, 0, 0, 49, 0, 0, 0, 0, 0, 0, 16, 190, 0,
        0, 240, 60, 0, 0, 32, 186,
    ];

    #[test]
    fn reads_and_writes_capture_block() {
        let time = GLOTime::read_le(&mut Cursor::new(&BODY)).unwrap();
        assert_eq!(time.tow, Some(394_348_000));
        assert_eq!(time.wnc, Some(2367));
        assert_eq!(time.svid, 54);
        assert_eq!(time.frequency_number(), 4);
        assert_eq!(time.n_4, 8);
        assert_eq!(time.kp, 0);
        assert_eq!(time.n, 507);
        assert!(time.tau_gps.abs() < 1e-6);
        assert!(time.tau_c.abs() < 1e-6);
        assert!((time.b1 - 0.029_296_875).abs() < 1e-9);
        assert!(time.padding.is_empty());

        let mut out = Vec::new();
        time.write_le(&mut Cursor::new(&mut out)).unwrap();
        assert_eq!(out, BODY);
    }
}
