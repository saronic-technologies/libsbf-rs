//! Values of the fields that describe the rest of a message, such as `n` and `sb_length`.

use crate::BLOCK_ALIGNMENT;
use alloc::vec::Vec;
use binrw::{io::Cursor, BinWrite};

/// Error type for [`Messages::update_fields`](crate::Messages::update_fields).
#[derive(Debug)]
pub enum FieldError {
    /// A count or length does not fit the field that holds it.
    Overflow {
        /// Name of the field.
        field: &'static str,
        /// Count or length that does not fit.
        value: usize,
    },
    /// An [`ExtSensorMeasSet`](crate::ExtSensorMeasSet) holds several measurements, or lacks
    /// the one announced by its type. Holds the index of the set.
    InvalidMeasurementSet(usize),
    /// Failed to serialize a sub-block to measure its length.
    InvalidSubBlock(binrw::Error),
    /// Bits of `sb_list` that announce sub-blocks which the message does not hold.
    UnknownSubBlocks(u16),
}

/// The number of entries or bytes in a list, as the integer type of the field that holds it.
pub(crate) fn list_length<N: TryFrom<usize>, T>(
    field: &'static str,
    list: &[T],
) -> Result<N, FieldError> {
    N::try_from(list.len()).map_err(|_| FieldError::Overflow {
        field,
        value: list.len(),
    })
}

/// The number of padding bytes that align a block after a list of `list_length` bytes, given
/// that the fields before the list are aligned.
pub(crate) fn padding_length(list_length: usize) -> usize {
    list_length.next_multiple_of(BLOCK_ALIGNMENT) - list_length
}

/// The smallest sub-block length that is at least `current` and fits every sub-block. A
/// larger `current` is kept, since it pads the sub-blocks to the length used by a later
/// revision.
pub(crate) fn sub_block_length<T>(
    field: &'static str,
    current: u8,
    sub_blocks: impl IntoIterator<Item = T>,
) -> Result<u8, FieldError>
where
    for<'a> T: BinWrite<Args<'a> = ()>,
{
    sub_blocks
        .into_iter()
        .try_fold(current, |length, sub_block| {
            let mut cursor = Cursor::new(Vec::new());
            sub_block
                .write_le(&mut cursor)
                .map_err(FieldError::InvalidSubBlock)?;
            let value = cursor.into_inner().len();
            let needed = u8::try_from(value).map_err(|_| FieldError::Overflow { field, value })?;
            Ok(length.max(needed))
        })
}

/// The `sb_list` with one bit for each optional sub-block, starting at bit 0. Any other bit
/// set in `current` is an error, since the message does not hold the sub-block it announces.
pub(crate) fn sub_block_list<const N: usize>(
    current: u16,
    present: [bool; N],
) -> Result<u16, FieldError> {
    let unknown = current >> N << N;
    if unknown != 0 {
        return Err(FieldError::UnknownSubBlocks(unknown));
    }
    Ok(present
        .into_iter()
        .enumerate()
        .fold(0, |list, (bit, present)| list | (u16::from(present) << bit)))
}
