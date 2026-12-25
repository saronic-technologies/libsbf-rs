use crate::util::binrw::{map_u2, map_u4, unmap_u2, unmap_u4};
use alloc::vec::Vec;
use binrw::binrw;

// INSSupport Block 4077
// NOTE: The exact structure of this message is not documented in the SBF reference.
// The documentation states that the reference C implementation should be used to
// parse these messages. For now, we store the raw bytes.
#[binrw]
#[derive(Clone, Debug)]
pub struct INSSupport {
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// Block revision from 0 to 7, which identifies the layout of `raw_data`. It is part of
    /// the block ID rather than the payload, so reading the payload alone leaves it at 0.
    /// Only the low 3 bits are used.
    #[brw(ignore)]
    pub revision: u8,
    /// Bytes after the time fields, up to the end of the block. The SBF reference does not
    /// document their layout.
    #[br(parse_with = binrw::helpers::until_eof)]
    pub raw_data: Vec<u8>,
}
