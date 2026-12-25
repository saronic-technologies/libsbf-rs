use crate::util::{
    binrw::{map_u2, map_u4, unmap_u2, unmap_u4},
    fields::{list_length, FieldError},
};
use alloc::vec::Vec;
use binrw::binrw;

// Comment Block 5936
#[binrw]
#[derive(Clone, Debug)]
pub struct Comment {
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    /// Length of `comment` in bytes. The string is not NUL-terminated.
    pub comment_ln: u16,
    #[br(count = usize::from(comment_ln))]
    pub comment: Vec<u8>,
}

impl Comment {
    /// Set `comment_ln` to the length of `comment` in bytes.
    pub(crate) fn update_fields(&mut self) -> Result<(), FieldError> {
        self.comment_ln = list_length("comment_ln", &self.comment)?;
        Ok(())
    }
}
