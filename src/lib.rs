//! A no_std parser for the SBF (Septentrio Binary Format) using the
//! [sans-io](https://sans-io.readthedocs.io/) philosophy.
//!
//! ## `std` BufReader Iterator
//! There is also a `std` API that exposes an `SbfReader` that uses a
//! BufReader. The `SbfReader` implements an `Iterator` that will give
//! you `libsbf::Messages`. To enable this do `cargo add libsbf -F std`

#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;

use alloc::vec::Vec;
use binrw::{binrw, io::Cursor, BinRead, BinResult, BinWrite};

pub mod messages;
pub mod parser;
pub mod writer;

#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub mod reader;

mod util;

#[cfg(all(test, feature = "std"))]
mod mega_test;

// Re-export all message types at crate level
pub use messages::{
    AGCState, AlertFlags, AmbiguityType, ArpOffset, AttCovEuler, AttEuler, AttitudeMode,
    AuxAntPositionSub, AuxAntPositions, BDSIon, BDSNav, BaseStation, BaseStationSource, BaseType,
    BaseVectorCart, BaseVectorGeod, BaselineError, ChannelSatInfo, ChannelStateInfo, ChannelStatus,
    Commands, Comment, ConnectionPort, Datum, DiffCorrIn, DiffCorrMode, DiffCorrSource,
    DiffCorrType, DiskData, DiskStatus, DiskStatusFlags, EndOfAtt, EndOfMeas, EndOfPVT,
    EventPolarity, EventSource, ExtError, ExtEvent, ExtEventINSNavCart, ExtEventINSNavCartAtt,
    ExtEventINSNavCartAttStdDev, ExtEventINSNavCartPosStdDev, ExtEventINSNavCartVel,
    ExtEventINSNavCartVelStdDev, ExtEventINSNavGeod, ExtEventINSNavGeodAtt,
    ExtEventINSNavGeodAttStdDev, ExtEventINSNavGeodPosStdDev, ExtEventINSNavGeodVel,
    ExtEventINSNavGeodVelStdDev, ExtSensorInfo, ExtSensorMeas, ExtSensorMeasAcceleration,
    ExtSensorMeasAngularRate, ExtSensorMeasInfo, ExtSensorMeasObsInfo, ExtSensorMeasSet,
    ExtSensorMeasSetType, ExtSensorMeasVelocity, ExtSensorMeasZeroVelocityFlag, ExtSensorModel,
    ExtSensorStatus, GALGstGps, GALIon, GALIonStormFlags, GALNav, GALNavHealthOssol, GALUtc,
    GEONav, GEORawL1, GLONav, GPSCNav, GPSCNavFlags, GPSIon, GPSNav, GPSUtc, GalMessageType,
    GalSignalHealth, HeightType, INSCouplingMode, INSError, INSInfoFlags, INSNavCart,
    INSNavCartAtt, INSNavCartAttCov, INSNavCartAttStdDev, INSNavCartPosCov, INSNavCartPosStdDev,
    INSNavCartVel, INSNavCartVelCov, INSNavCartVelStdDev, INSNavGeod, INSNavGeodAtt,
    INSNavGeodAttCov, INSNavGeodAttStdDev, INSNavGeodPosCov, INSNavGeodPosStdDev, INSNavGeodVel,
    INSNavGeodVelCov, INSNavGeodVelStdDev, INSSolutionLocation, INSSupport, ImuSetup,
    ImuVehicleAlignment, Meas3Doppler, Meas3Ranges, MeasEpoch, MeasEpochChannelType1,
    MeasEpochChannelType2, MeasEpochCommonFlags, MeasEpochObsInfo, MeasExtra, MeasExtraChannelSub,
    NavCart, PVTCartesian, PVTGeodetic, PosCart, PosCovCartesian, PosCovGeodetic, PosLocal,
    PppInfo, PppSeedType, PpsTimeScale, PvtError, PvtMisc, PvtMode, PvtModeFlags, PvtStatus,
    QZSNav, QualityInd, QualityIndicator, QualityIndicatorType, RFBand, RFBandMode, RFStatus,
    RFStatusFlags, RTCMDatum, RaimIntegrity, RawAlertFlag, RawAttitudeError, RawGnssMode,
    RawInsInfo, RawPvtMode, RawRtcmDatumQuality, RawWaCorrInfo, ReceiverSetup, ReceiverStatus,
    ReceiverTime, RiseSet, RtcmDatumQuality, RxError, RxMessage, RxState, SatInfo, SatVisibility,
    SignalHealth, TimeSystem, TrackingStatus, VectorInfoCart, VectorInfoGeod, VelCovCartesian,
    VelCovGeodetic, VelSensorSetup, WACorrFlags, XPPSOffset, DOP,
};

// Re-export datagram parser
pub use parser::{parse_datagram, DatagramError, MAX_UDP_PAYLOAD_IPV4, MAX_UDP_PAYLOAD_IPV6};

// Re-export the error type of `Messages::update_fields`
pub use util::fields::FieldError;

// Re-export block and frame writers
pub use writer::{write_block, write_frame, WriteError};

/// Bytes that start every block.
const SYNC: &[u8] = b"$@";

/// Size in bytes of the sync, CRC, block ID and length, which the length field includes.
const HEADER_LENGTH: usize = 8;

/// Block lengths are a multiple of this many bytes.
const BLOCK_ALIGNMENT: usize = 4;

#[binrw]
#[derive(Debug)]
struct Id {
    pub bytes: u16,
}

impl Id {
    fn new(block_number: u16, revision: u8) -> Self {
        Self {
            bytes: block_number | (u16::from(revision) << 13),
        }
    }

    fn message_type(&self) -> MessageKind {
        MessageKind::from(self.block_number())
    }

    fn block_number(&self) -> u16 {
        self.bytes & 0x1FFF
    }

    fn revision(&self) -> u8 {
        (self.bytes >> 13) as u8
    }
}

#[binrw]
#[derive(Debug)]
struct Header {
    pub crc: u16,
    pub block_id: Id,
    // NOTE: By definition the length includes the sync, crc, and id fields and the
    // actual lenth of a block is `length - 8`.
    pub length: u16,
}

macro_rules! define_messages {
    ($($variant:ident => $code:literal,)+) => {
        /// Typed enum that can be used to determine the type of message
        /// received.
        #[derive(Debug)]
        enum MessageKind {
            $( $variant, )+
            Unsupported,
        }

        impl From<u16> for MessageKind {
            fn from(block_number: u16) -> Self {
                match block_number {
                    $( $code => MessageKind::$variant, )+
                    _ => MessageKind::Unsupported,
                }
            }
        }

        /// Detailed enum that holds the associated payload.
        #[derive(Clone, Debug)]
        pub enum Messages {
            $( $variant($variant), )+
            Unsupported(u16),
        }

        impl Messages {
            pub fn type_name(&self) -> &'static str {
                match self {
                    $( Messages::$variant(_) => stringify!($variant), )+
                    Messages::Unsupported(_) => "Unsupported",
                }
            }

            pub fn tow(&self) -> Option<u32> {
                match self {
                    $( Messages::$variant(m) => m.tow, )+
                    Messages::Unsupported(_) => None,
                }
            }

            pub fn wnc(&self) -> Option<u16> {
                match self {
                    $( Messages::$variant(m) => m.wnc, )+
                    Messages::Unsupported(_) => None,
                }
            }

            /// SBF block number, without the revision.
            pub fn block_number(&self) -> u16 {
                match self {
                    $( Messages::$variant(_) => $code, )+
                    Messages::Unsupported(block_number) => *block_number,
                }
            }

            /// Write a supported block's payload without its trailing padding. The
            /// caller resolves `Unsupported` before dispatching here.
            pub(crate) fn write_body(&self) -> BinResult<Vec<u8>> {
                let mut cursor = Cursor::new(Vec::new());
                match self {
                    $( Messages::$variant(m) => m.write_le(&mut cursor)?, )+
                    Messages::Unsupported(_) => unreachable!("Unsupported is surfaced before write_body"),
                }
                Ok(cursor.into_inner())
            }

            /// Read a supported block's payload into its `Messages` variant. The
            /// caller resolves `Unsupported` before dispatching here.
            pub(crate) fn parse_body(block_id: &Id, payload: &[u8]) -> BinResult<Self> {
                let mut cursor = Cursor::new(payload);
                let mut message = match block_id.message_type() {
                    $( MessageKind::$variant => Self::$variant($variant::read_le(&mut cursor)?), )+
                    MessageKind::Unsupported => unreachable!("Unsupported is surfaced before parse_body"),
                };
                if let Self::INSSupport(m) = &mut message {
                    m.revision = block_id.revision();
                }
                Ok(message)
            }
        }
    };
}

define_messages!(
    MeasExtra => 4000,
    DOP => 4001,
    GALNav => 4002,
    GLONav => 4004,
    PVTCartesian => 4006,
    PVTGeodetic => 4007,
    SatVisibility => 4012,
    ChannelStatus => 4013,
    ReceiverStatus => 4014,
    Commands => 4015,
    GEORawL1 => 4020,
    MeasEpoch => 4027,
    BaseVectorGeod => 4028,
    GALIon => 4030,
    GALUtc => 4031,
    GALGstGps => 4032,
    GPSCNav => 4042,
    BaseVectorCart => 4043,
    PosCart => 4044,
    RTCMDatum => 4049,
    ExtSensorMeas => 4050,
    PosLocal => 4052,
    DiskStatus => 4059,
    INSSupport => 4077,
    BDSNav => 4081,
    QualityInd => 4082,
    RFStatus => 4092,
    QZSNav => 4095,
    RxMessage => 4103,
    Meas3Ranges => 4109,
    Meas3Doppler => 4111,
    BDSIon => 4120,
    ExtSensorInfo => 4222,
    ExtSensorStatus => 4223,
    ImuSetup => 4224,
    INSNavCart => 4225,
    INSNavGeod => 4226,
    ExtEventINSNavCart => 4229,
    ExtEventINSNavGeod => 4230,
    VelSensorSetup => 4244,
    NavCart => 4272,
    GPSNav => 5891,
    GPSIon => 5893,
    GPSUtc => 5894,
    GEONav => 5896,
    ReceiverSetup => 5902,
    PosCovCartesian => 5905,
    PosCovGeodetic => 5906,
    VelCovCartesian => 5907,
    VelCovGeodetic => 5908,
    XPPSOffset => 5911,
    ReceiverTime => 5914,
    DiffCorrIn => 5919,
    EndOfPVT => 5921,
    EndOfMeas => 5922,
    ExtEvent => 5924,
    Comment => 5936,
    AttEuler => 5938,
    AttCovEuler => 5939,
    AuxAntPositions => 5942,
    EndOfAtt => 5943,
    BaseStation => 5949,
);

impl Messages {
    /// Update the fields derived from the rest of the message: counts, text and sub-block
    /// lengths, the `sb_list` of the INS navigation messages and the `type_` of an
    /// [`ExtSensorMeasSet`]. Call `update_fields` after changing a message and before
    /// writing it.
    ///
    /// Delegates to a message-specific update method, if one is supplied for this message
    /// variant. Update may have completed only partially if this method returns an error.
    pub fn update_fields(&mut self) -> Result<(), FieldError> {
        match self {
            Messages::AuxAntPositions(m) => m.update_fields(),
            Messages::BaseVectorCart(m) => m.update_fields(),
            Messages::BaseVectorGeod(m) => m.update_fields(),
            Messages::ChannelStatus(m) => m.update_fields(),
            Messages::Comment(m) => m.update_fields(),
            Messages::DiskStatus(m) => m.update_fields(),
            Messages::ExtEventINSNavCart(m) => m.update_fields(),
            Messages::ExtEventINSNavGeod(m) => m.update_fields(),
            Messages::ExtSensorMeas(m) => m.update_fields(),
            Messages::GLONav(m) => m.update_fields(),
            Messages::INSNavCart(m) => m.update_fields(),
            Messages::INSNavGeod(m) => m.update_fields(),
            Messages::MeasEpoch(m) => m.update_fields(),
            Messages::MeasExtra(m) => m.update_fields(),
            Messages::QualityInd(m) => m.update_fields(),
            Messages::ReceiverStatus(m) => m.update_fields(),
            Messages::RFStatus(m) => m.update_fields(),
            Messages::RxMessage(m) => m.update_fields(),
            Messages::SatVisibility(m) => m.update_fields(),
            _ => Ok(()),
        }
    }

    /// SBF block revision whose layout matches the fields that the message writes.
    pub(crate) fn revision(&self) -> u8 {
        match self {
            Messages::INSSupport(m) => m.revision,
            Messages::GLONav(m) => u8::from(m.c.is_some()),
            Messages::ImuSetup(m) => u8::from(m.vehicle_alignment.is_some()),
            Messages::DiskStatus(_)
            | Messages::ExtEvent(_)
            | Messages::MeasEpoch(_)
            | Messages::ReceiverStatus(_) => 1,
            Messages::PVTCartesian(_) | Messages::PVTGeodetic(_) => 2,
            Messages::MeasExtra(_) => 3,
            Messages::ReceiverSetup(_) => 4,
            _ => 0,
        }
    }
}

pub fn is_sync(bytes: &[u8; 2]) -> bool {
    bytes == SYNC
}
