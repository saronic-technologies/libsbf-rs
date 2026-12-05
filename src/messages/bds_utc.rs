use crate::util::binrw::{map_u2, map_u4, unmap_u2, unmap_u4};
use alloc::vec::Vec;
use binrw::binrw;

// BDSUtc Block 4121
#[binrw]
#[derive(Clone, Debug)]
pub struct BDSUtc {
    /// SIS time stamp, in 0.001 s.
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    /// SIS time stamp, in weeks.
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// ID of the BeiDou satellite from which the BDT-UTC parameters were received.
    pub prn: u8,
    /// Reserved for future use, to be ignored by decoding software.
    _reserved: u8,
    /// First order term of the BDT-UTC polynomial, in s/s.
    pub a_1: f32,
    /// Constant term of the BDT-UTC polynomial, in seconds.
    pub a_0: f64,
    /// Leap second delta before the event, in seconds.
    pub del_t_ls: i8,
    /// Week number of the leap second event, modulo 256. This value relates to the BeiDou
    /// system time.
    pub wn_lsf: u8,
    /// Day number of the leap second event within the week.
    pub dn: u8,
    /// Leap second delta after the event, in seconds.
    pub del_t_lsf: i8,
    /// Padding bytes.
    #[br(parse_with = binrw::helpers::until_eof)]
    pub padding: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::BDSUtc;
    use alloc::vec::Vec;
    use binrw::{io::Cursor, BinRead, BinWrite};

    // The BDSUtc body in test-files/mega_test.sbf.
    const BODY: [u8; 24] = [
        128, 103, 126, 23, 63, 9, 145, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 190, 4, 61, 6, 4,
    ];

    #[test]
    fn reads_and_writes_capture_block() {
        let utc = BDSUtc::read_le(&mut Cursor::new(&BODY)).unwrap();
        assert_eq!(utc.tow, Some(394_160_000));
        assert_eq!(utc.wnc, Some(2367));
        assert_eq!(utc.prn, 145);
        assert!(utc.a_0.abs() < 1e-6);
        // BeiDou time has been 4 s ahead of UTC since 2017.
        assert_eq!(utc.del_t_ls, 4);
        assert_eq!(utc.wn_lsf, 61);
        assert_eq!(utc.dn, 6);
        assert_eq!(utc.del_t_lsf, 4);
        assert!(utc.padding.is_empty());

        let mut out = Vec::new();
        utc.write_le(&mut Cursor::new(&mut out)).unwrap();
        assert_eq!(out, BODY);
    }
}
