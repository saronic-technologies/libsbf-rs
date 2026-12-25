//! Writers for SBF blocks and for frames made of several blocks.
//!
//! Make sure to call [`Messages::update_fields`] on messages containing derived fields,
//! such as `n`, `sb_length` and `sb_list`, after changing them. Blocks are written with the revision that matches the fields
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
/// let tow = Some(100_000);
/// let wnc = Some(2300);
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
    use crate::{
        parse_datagram, reader::SbfReader, AttEuler, AttitudeMode, BaselineError, Comment,
        ExtEventINSNavCart, ExtEventINSNavGeod, ExtSensorMeas, ExtSensorMeasSet, FieldError,
        INSNavCart, INSNavGeod, MeasEpochChannelType1, MeasEpochObsInfo, MeasExtra, Messages,
        RawAttitudeError, RxMessage, SatVisibility, MAX_UDP_PAYLOAD_IPV4, SYNC,
    };
    use binrw::{io::Cursor, BinRead};
    use std::{
        collections::BTreeSet,
        fs::{self, File},
    };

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

    /// Value read from zeros, for messages and sub-blocks that the recording lacks.
    fn zeroed<T>() -> T
    where
        for<'a> T: BinRead<Args<'a> = ()>,
    {
        T::read_le(&mut Cursor::new([0; 256])).unwrap()
    }

    /// Compares the `Debug` text, since `Messages` does not implement `PartialEq`.
    fn assert_survives_a_rewrite(message: &Messages) {
        let read = parse_datagram(&write_block(message).unwrap()).unwrap();
        assert_eq!(format!("{read:?}"), format!("{message:?}"));
    }

    #[test]
    fn a_constructed_message_reads_back_unchanged() {
        let message = Messages::AttEuler(AttEuler {
            tow: Some(100_000),
            wnc: Some(2300),
            nrsv: Some(8),
            error: RawAttitudeError::new(BaselineError::NoError, BaselineError::NoError, false),
            mode: AttitudeMode::HeadingPitchFloat,
            _reserved: 0,
            heading: Some(30.0),
            pitch: Some(5.0),
            roll: None,
            pitch_dot: Some(0.0),
            roll_dot: None,
            heading_dot: Some(0.0),
        });
        assert_survives_a_rewrite(&message);
    }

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
            let mut message = parse_datagram(block).unwrap();
            if matches!(message, Messages::Unsupported(_)) {
                continue;
            }
            let written = write_block(&message).unwrap();
            // The block ID holds the block number and the revision.
            assert_eq!(written[4..6], block[4..6], "{}", message.type_name());
            assert_survives_a_rewrite(&message);
            message.update_fields().unwrap();
            assert_eq!(write_block(&message).unwrap(), written);
        }
    }

    #[test]
    fn counts_and_lengths_follow_a_changed_list() {
        let mut changed = BTreeSet::new();
        for message in SbfReader::new(File::open("test-files/mega_test.sbf").unwrap()) {
            let mut message = message.unwrap();
            match &mut message {
                Messages::AuxAntPositions(m) => {
                    m.aux_ant_positions.push(zeroed());
                    m.sb_length = 0;
                }
                Messages::BaseVectorCart(m) => {
                    m.vectors.push(zeroed());
                    m.sb_length = 0;
                }
                Messages::BaseVectorGeod(m) => {
                    m.vectors.push(zeroed());
                    m.sb_length = 0;
                }
                Messages::ChannelStatus(m) => {
                    m.sat_info.push(m.sat_info[0].clone());
                    m.sat_info[0].state_info.push(zeroed());
                    m.sb1_length = 0;
                    m.sb2_length = 0;
                }
                Messages::Comment(m) => m.comment.push(b'!'),
                Messages::DiskStatus(m) => {
                    m.disks.push(zeroed());
                    m.sb_length = 0;
                }
                Messages::ExtSensorMeas(m) => {
                    m.ext_sensor_meas_set.push(zeroed());
                    m.sb_length = 0;
                }
                Messages::MeasEpoch(m) => {
                    m.channel_type1.push(MeasEpochChannelType1 {
                        rx_channel: 1,
                        type_field: 0,
                        svid: 1,
                        misc: 0,
                        code_lsb: 0,
                        doppler: None,
                        carrier_lsb: 0,
                        carrier_msb: 0,
                        cn0: None,
                        lock_time: None,
                        obs_info: MeasEpochObsInfo::empty(),
                        n2: 0,
                        channel_type2: vec![zeroed()],
                    });
                    m.sb1_length = 0;
                    m.sb2_length = 0;
                }
                Messages::MeasExtra(m) => {
                    m.channel_sub.push(zeroed());
                    m.sb_length = 0;
                }
                Messages::QualityInd(m) => m.indicators.push(zeroed()),
                Messages::ReceiverStatus(m) => {
                    m.agc_state.push(zeroed());
                    m.sb_length = 0;
                }
                Messages::RFStatus(m) => {
                    m.bands.push(zeroed());
                    m.sb_length = 0;
                }
                Messages::RxMessage(m) => m.message.push(0),
                Messages::SatVisibility(m) => {
                    m.satellites.push(zeroed());
                    m.sb_length = 0;
                }
                _ => continue,
            }
            message.update_fields().unwrap();
            assert_survives_a_rewrite(&message);
            changed.insert(message.type_name());
        }
        // Every type with a list is in the recording.
        assert_eq!(changed.len(), 14, "{changed:?}");
    }

    #[test]
    fn an_rx_message_without_a_nul_gets_one() {
        let mut m: RxMessage = zeroed();
        m.message = b"text".to_vec();
        let mut message = Messages::RxMessage(m);
        // The second update finds the NUL added by the first.
        for _ in 0..2 {
            message.update_fields().unwrap();
            assert!(matches!(&message, Messages::RxMessage(m) if m.message == b"text\0"));
        }
        assert_survives_a_rewrite(&message);
    }

    #[test]
    fn padding_follows_the_list() {
        // The messages start with far more padding than their blocks need.
        let mut messages = [
            Messages::AuxAntPositions(zeroed()),
            Messages::QualityInd(zeroed()),
            Messages::ReceiverStatus(zeroed()),
            Messages::RFStatus(zeroed()),
        ];
        for count in 1..=3 {
            for message in &mut messages {
                // Each sub-block length is one more than the sub-block needs.
                let unpadded_length = match message {
                    Messages::AuxAntPositions(m) => {
                        m.aux_ant_positions = vec![zeroed(); count];
                        m.sb_length = 53;
                        16 + 53 * count
                    }
                    Messages::QualityInd(m) => {
                        m.indicators = vec![zeroed(); count];
                        16 + 2 * count
                    }
                    Messages::ReceiverStatus(m) => {
                        m.agc_state = vec![zeroed(); count];
                        m.sb_length = 5;
                        32 + 5 * count
                    }
                    Messages::RFStatus(m) => {
                        m.bands = vec![zeroed(); count];
                        m.sb_length = 9;
                        20 + 9 * count
                    }
                    _ => unreachable!(),
                };
                message.update_fields().unwrap();
                let block = write_block(message).unwrap();
                assert_eq!(block.len(), unpadded_length.next_multiple_of(4));
                assert_survives_a_rewrite(message);
            }
        }
    }

    #[test]
    fn a_sub_block_length_with_padding_is_kept() {
        let mut m: SatVisibility = zeroed();
        m.satellites.push(zeroed());
        m.sb_length = 100;
        let mut message = Messages::SatVisibility(m);
        message.update_fields().unwrap();
        assert!(matches!(&message, Messages::SatVisibility(m) if m.sb_length == 100));
        assert_survives_a_rewrite(&message);
    }

    #[test]
    fn a_meas_extra_count_wraps_at_256() {
        let mut m: MeasExtra = zeroed();
        m.channel_sub = vec![zeroed(); 257];
        let mut message = Messages::MeasExtra(m);
        message.update_fields().unwrap();
        assert!(matches!(&message, Messages::MeasExtra(m) if m.n == 1));
        assert_survives_a_rewrite(&message);
    }

    #[test]
    fn sb_list_follows_the_optional_sub_blocks() {
        let mut ins_nav_cart: INSNavCart = zeroed();
        ins_nav_cart.att = Some(zeroed());
        ins_nav_cart.vel_cov = Some(zeroed());
        let mut ins_nav_geod: INSNavGeod = zeroed();
        ins_nav_geod.att = Some(zeroed());
        ins_nav_geod.vel_cov = Some(zeroed());
        // The bit of a sub-block that the message lacks is cleared.
        ins_nav_geod.sb_list = 1;
        let mut ext_event_cart: ExtEventINSNavCart = zeroed();
        ext_event_cart.att = Some(zeroed());
        ext_event_cart.vel_std_dev = Some(zeroed());
        let mut ext_event_geod: ExtEventINSNavGeod = zeroed();
        ext_event_geod.att = Some(zeroed());
        ext_event_geod.vel_std_dev = Some(zeroed());
        for mut message in [
            Messages::INSNavCart(ins_nav_cart),
            Messages::INSNavGeod(ins_nav_geod),
            Messages::ExtEventINSNavCart(ext_event_cart),
            Messages::ExtEventINSNavGeod(ext_event_geod),
        ] {
            message.update_fields().unwrap();
            assert_survives_a_rewrite(&message);
        }
    }

    #[test]
    fn an_sb_list_bit_without_a_field_is_an_error() {
        let mut m: ExtEventINSNavGeod = zeroed();
        m.sb_list = 0b10_0001;
        let result = Messages::ExtEventINSNavGeod(m).update_fields();
        assert!(matches!(
            result,
            Err(FieldError::UnknownSubBlocks(0b10_0000))
        ));
    }

    #[test]
    fn a_list_too_long_for_its_count_is_an_error() {
        let mut m: Comment = zeroed();
        m.comment = vec![0; 65536];
        let result = Messages::Comment(m).update_fields();
        assert!(matches!(
            result,
            Err(FieldError::Overflow {
                field: "comment_ln",
                value: 65536
            })
        ));
    }

    #[test]
    fn a_measurement_type_follows_the_measurement() {
        let mut empty: ExtSensorMeasSet = zeroed();
        empty.acc = None;
        // Reserved type, so that every set needs its type updated.
        empty.type_ = 2;
        let mut sets = vec![empty; 5];
        sets[0].acc = Some(zeroed());
        sets[1].ang_rate = Some(zeroed());
        sets[2].info = Some(zeroed());
        sets[3].vel = Some(zeroed());
        sets[4].zero_vel_flag = Some(zeroed());
        let mut m: ExtSensorMeas = zeroed();
        m.ext_sensor_meas_set = sets;
        let mut message = Messages::ExtSensorMeas(m);
        message.update_fields().unwrap();
        // The parser fills the field selected by the type, so a wrong type changes the message.
        assert_survives_a_rewrite(&message);
    }

    #[test]
    fn a_set_of_an_unrecognized_type_is_unchanged() {
        let mut set: ExtSensorMeasSet = zeroed();
        set.acc = None;
        set.type_ = 2;
        let mut m: ExtSensorMeas = zeroed();
        m.ext_sensor_meas_set.push(set);
        let mut message = Messages::ExtSensorMeas(m);
        message.update_fields().unwrap();
        assert!(
            matches!(&message, Messages::ExtSensorMeas(m) if m.ext_sensor_meas_set[0].type_ == 2)
        );
        assert_survives_a_rewrite(&message);
    }

    #[test]
    fn a_set_without_exactly_one_measurement_is_an_error() {
        let mut none: ExtSensorMeasSet = zeroed();
        none.acc = None;
        let mut several: ExtSensorMeasSet = zeroed();
        several.vel = Some(zeroed());
        for set in [none, several] {
            let mut m: ExtSensorMeas = zeroed();
            m.ext_sensor_meas_set = vec![zeroed(), set];
            let result = Messages::ExtSensorMeas(m).update_fields();
            assert!(matches!(result, Err(FieldError::InvalidMeasurementSet(1))));
        }
    }

    #[test]
    fn a_message_without_revision_1_fields_is_written_as_revision_0() {
        let messages: Vec<_> = SbfReader::new(File::open("test-files/mega_test.sbf").unwrap())
            .map(Result::unwrap)
            .filter_map(|message| match message {
                Messages::GLONav(mut m) => {
                    m.c = None;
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
            let mut message = messages
                .iter()
                .find(|message| message.block_number() == block_number)
                .unwrap()
                .clone();
            message.update_fields().unwrap();
            let block = write_block(&message).unwrap();
            assert_eq!(block[4..6], block_number.to_le_bytes());
            assert_survives_a_rewrite(&message);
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
