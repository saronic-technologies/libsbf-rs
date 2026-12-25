//! Writers for SBF blocks and for frames made of several blocks.
//!
//! Counts and sub-block lengths, such as `n` and `sb_length`, are written as they
//! appear in the message. Blocks are written with the revision that matches the fields
//! of the message. [`INSSupport`](crate::INSSupport) carries its own revision.

use crate::{Header, Id, Messages, BLOCK_ALIGNMENT, HEADER_LENGTH, MAX_UDP_PAYLOAD_IPV4, SYNC};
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
    /// The frame exceeds [`MAX_UDP_PAYLOAD_IPV4`].
    ExceedsMaxUdpPayload {
        /// Index in the input messages of the first block that does not fit.
        index: usize,
        /// Frame length in bytes, up to and including that block.
        length: usize,
    },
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
    let block_id = Id::new(message.block_number(), message.revision());

    // The CRC covers everything after itself.
    let mut crc = State::<XMODEM>::new();
    crc.update(&block_id.bytes.to_le_bytes());
    crc.update(&length.to_le_bytes());
    crc.update(&payload);
    let header = Header {
        crc: crc.get(),
        block_id,
        length,
    };

    let mut header_bytes = Cursor::new(Vec::new());
    header
        .write_le(&mut header_bytes)
        .map_err(WriteError::InvalidPayload)?;
    Ok([SYNC, &header_bytes.into_inner(), &payload].concat())
}

/// Write the blocks of one frame back to back, as a receiver sends them in a single
/// UDP datagram. The frame is limited to [`MAX_UDP_PAYLOAD_IPV4`] bytes.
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
    let mut frame = Vec::new();
    for (index, message) in messages.iter().enumerate() {
        let block = write_block(message)?;
        let length = frame.len() + block.len();
        if length > MAX_UDP_PAYLOAD_IPV4 {
            return Err(WriteError::ExceedsMaxUdpPayload { index, length });
        }
        frame.extend(block);
    }
    Ok(frame)
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::{write_block, write_frame, WriteError};
    use crate::{parse_datagram, reader::SbfReader, Messages, MAX_UDP_PAYLOAD_IPV4, SYNC};
    use std::fs::{self, File};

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
        let recording = fs::read("test-files/mega_test.sbf").unwrap();
        let mut rest = &recording[..];
        while !rest.is_empty() {
            assert!(rest.starts_with(SYNC));
            let length = usize::from(u16::from_le_bytes([rest[6], rest[7]]));
            let (block, tail) = rest.split_at(length);
            rest = tail;
            let message = parse_datagram(block).unwrap();
            if matches!(message, Messages::Unsupported(_)) {
                continue;
            }
            let written = write_block(&message).unwrap();
            // The block ID holds the block number and the revision.
            assert_eq!(written[4..6], block[4..6], "{}", message.type_name());
            let rewritten = parse_datagram(&written).unwrap();
            assert_eq!(format!("{rewritten:?}"), format!("{message:?}"));
        }
    }

    #[test]
    fn a_message_without_revision_1_fields_is_written_as_revision_0() {
        let messages: Vec<_> = SbfReader::new(File::open("test-files/mega_test.sbf").unwrap())
            .map(Result::unwrap)
            .filter_map(|message| match message {
                Messages::GLONav(mut m) => {
                    m.c = None;
                    m.padding.clear();
                    Some(Messages::GLONav(m))
                }
                Messages::ImuSetup(mut m) => {
                    m.vehicle_alignment = None;
                    Some(Messages::ImuSetup(m))
                }
                _ => None,
            })
            .collect();
        for block_number in [4004, 4224] {
            let message = messages
                .iter()
                .find(|message| message.block_number() == block_number)
                .unwrap();
            let block = write_block(message).unwrap();
            assert_eq!(block[4..6], block_number.to_le_bytes());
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
        let fitting = MAX_UDP_PAYLOAD_IPV4 / IMU_BLOCK.len();
        // The blocks after the first one that does not fit do not affect the error.
        let messages = vec![parse_datagram(&IMU_BLOCK).unwrap(); fitting + 2];
        let result = write_frame(&messages);
        assert!(
            matches!(result, Err(WriteError::ExceedsMaxUdpPayload { index, length })
                if index == fitting && length == (fitting + 1) * IMU_BLOCK.len())
        );
    }
}
