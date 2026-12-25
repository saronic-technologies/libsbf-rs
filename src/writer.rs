//! Writers for SBF blocks and for frames made of several blocks.
//!
//! Counts and sub-block lengths, such as `n` and `sb_length`, are written as they
//! appear in the message. The parser does not keep the block revision, so blocks are
//! written as revision 0.

use crate::{Header, Id, Messages, BLOCK_ALIGNMENT, HEADER_LENGTH, MAX_UDP_PAYLOAD, SYNC};
use alloc::vec::Vec;
use binrw::{io::Cursor, BinWrite};
use crc16::{State, XMODEM};

/// Error type for [`write_block`] and [`write_frame`].
#[derive(Debug)]
pub enum WriteError {
    /// [`Messages::Unsupported`] has no payload to write. Holds the block number.
    Unsupported(u16),
    /// Failed to serialize the message payload.
    InvalidPayload(binrw::Error),
    /// Block length in bytes that does not fit the length field.
    BlockTooLong(usize),
    /// Frame length in bytes that exceeds [`MAX_UDP_PAYLOAD`].
    ExceedsMaxUdpPayload(usize),
}

/// Write one complete SBF block: sync, CRC, block ID, length and payload, padded
/// with zeros to a multiple of 4 bytes.
pub fn write_block(message: &Messages) -> Result<Vec<u8>, WriteError> {
    if let Messages::Unsupported(block_number) = message {
        return Err(WriteError::Unsupported(*block_number));
    }
    let mut payload = message.write_body().map_err(WriteError::InvalidPayload)?;
    payload.resize(payload.len().next_multiple_of(BLOCK_ALIGNMENT), 0);

    let block_length = HEADER_LENGTH + payload.len();
    let length = u16::try_from(block_length).map_err(|_| WriteError::BlockTooLong(block_length))?;
    let bytes = message.block_number();

    // The CRC covers everything after itself.
    let mut crc = State::<XMODEM>::new();
    crc.update(&bytes.to_le_bytes());
    crc.update(&length.to_le_bytes());
    crc.update(&payload);
    let header = Header {
        crc: crc.get(),
        block_id: Id { bytes },
        length,
    };

    let mut header_bytes = Cursor::new(Vec::new());
    header
        .write_le(&mut header_bytes)
        .map_err(WriteError::InvalidPayload)?;
    Ok([SYNC, &header_bytes.into_inner(), &payload].concat())
}

/// Write the blocks of one frame back to back, as a receiver sends them in a single
/// UDP datagram.
///
/// [`SbfReader`](crate::reader::SbfReader) and
/// [`SbfParser`](crate::parser::SbfParser) read every block of the frame.
/// [`parse_datagram`](crate::parse_datagram) reads only the first.
///
/// # Example
///
/// ```
/// use libsbf::{write_frame, EndOfMeas, EndOfPVT, Messages};
///
/// let (tow, wnc) = (Some(100_000), Some(2300));
/// let frame = write_frame(&[
///     Messages::EndOfMeas(EndOfMeas { tow, wnc, padding: vec![] }),
///     Messages::EndOfPVT(EndOfPVT { tow, wnc, padding: vec![] }),
/// ])
/// .unwrap();
/// ```
pub fn write_frame(messages: &[Messages]) -> Result<Vec<u8>, WriteError> {
    let frame = messages
        .iter()
        .map(write_block)
        .collect::<Result<Vec<_>, _>>()?
        .concat();
    if frame.len() > MAX_UDP_PAYLOAD {
        return Err(WriteError::ExceedsMaxUdpPayload(frame.len()));
    }
    Ok(frame)
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::{write_block, write_frame, WriteError};
    use crate::{parse_datagram, reader::SbfReader, Messages, MAX_UDP_PAYLOAD};
    use std::fs::File;

    /// First two-set `ExtSensorMeas` block in `test-files/mega_test.sbf`.
    #[rustfmt::skip]
    const IMU_BLOCK: [u8; 72] = [
        0x24, 0x40, 0xf2, 0xd4, 0xd2, 0x0f, 0x48, 0x00, // sync, crc, id 4050, length 72
        0xaa, 0xbd, 0x1b, 0x1d, 0x52, 0x09, 0x02, 0x1c, // tow, wnc, n 2, sb_length 28
        0x20, 0x0a, 0x00, 0x01, // acceleration
        0x8b, 0x6c, 0xe7, 0xfb, 0x39, 0xfa, 0xd0, 0x3f, // 0.2653 m/s^2
        0x08, 0xac, 0x1c, 0x5a, 0x28, 0x46, 0xc0, 0x3f, // 0.1271 m/s^2
        0x5c, 0x8f, 0xc2, 0x95, 0x09, 0x91, 0x23, 0x40, // 9.7833 m/s^2
        0x20, 0x0a, 0x01, 0x01, // angular rate
        0xc6, 0xcc, 0xcc, 0xcc, 0x38, 0xb0, 0xfd, 0xbf, // -1.8555 deg/s
        0xf8, 0xff, 0xff, 0xff, 0x6b, 0x22, 0xfe, 0x3f, // 1.8834 deg/s
        0x96, 0x99, 0x99, 0x99, 0x15, 0x43, 0xe1, 0x3f, // 0.5394 deg/s
    ];

    #[test]
    fn a_recorded_block_is_reproduced_exactly() {
        let message = parse_datagram(&IMU_BLOCK).unwrap();
        assert_eq!(write_block(&message).unwrap(), IMU_BLOCK);
    }

    #[test]
    fn every_recorded_message_survives_a_rewrite() {
        for message in SbfReader::new(File::open("test-files/mega_test.sbf").unwrap()) {
            let message = message.unwrap();
            if matches!(message, Messages::Unsupported(_)) {
                continue;
            }
            let rewritten = parse_datagram(&write_block(&message).unwrap()).unwrap();
            assert_eq!(format!("{rewritten:?}"), format!("{message:?}"));
        }
    }

    #[test]
    fn a_frame_reads_back_as_its_blocks_in_order() {
        let messages: Vec<_> = SbfReader::new(File::open("test-files/mega_test.sbf").unwrap())
            .map(Result::unwrap)
            .filter(|message| !matches!(message, Messages::Unsupported(_)))
            .take(5)
            .collect();
        let frame = write_frame(&messages).unwrap();
        let read: Vec<_> = SbfReader::new(&frame[..]).map(Result::unwrap).collect();
        assert_eq!(format!("{read:?}"), format!("{messages:?}"));
    }

    #[test]
    fn an_unsupported_message_is_an_error() {
        let result = write_block(&Messages::Unsupported(1));
        assert!(matches!(result, Err(WriteError::Unsupported(1))));
    }

    #[test]
    fn a_frame_larger_than_a_datagram_is_an_error() {
        let count = MAX_UDP_PAYLOAD / IMU_BLOCK.len() + 1;
        let messages = vec![parse_datagram(&IMU_BLOCK).unwrap(); count];
        let result = write_frame(&messages);
        assert!(
            matches!(result, Err(WriteError::ExceedsMaxUdpPayload(n)) if n == count * IMU_BLOCK.len())
        );
    }
}
