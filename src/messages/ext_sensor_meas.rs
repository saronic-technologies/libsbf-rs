use super::common::{ConnectionPort, ExtSensorModel};
use crate::util::{
    binrw::{
        map_f4, map_f8, map_i2, map_u1_enum, map_u2, map_u2_zero, map_u4, unmap_f4, unmap_f8,
        unmap_i2, unmap_u1_enum, unmap_u2, unmap_u2_zero, unmap_u4, unwrap_subblocks,
        wrap_subblocks,
    },
    fields::{list_length, sub_block_length, FieldError},
};
use alloc::vec::Vec;
use binrw::binrw;
use bitflags::bitflags;

/// Values of `type_` that have a measurement field in [`ExtSensorMeasSet`], in the order of
/// the fields.
const MEASUREMENT_TYPES: [u8; 5] = [
    ExtSensorMeasSetType::Acceleration as u8,
    ExtSensorMeasSetType::AngularRate as u8,
    ExtSensorMeasSetType::Info as u8,
    ExtSensorMeasSetType::Velocity as u8,
    ExtSensorMeasSetType::ZeroVelocityFlag as u8,
];

// External Sensor Measurement Block 4050
#[binrw]
#[derive(Clone, Debug)]
pub struct ExtSensorMeas {
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    pub n: u8,
    pub sb_length: u8,
    #[br(args { count: usize::from(n), inner: (usize::from(sb_length),) }, map = unwrap_subblocks)]
    #[bw(args_raw = (usize::from(*sb_length),), map = wrap_subblocks)]
    pub ext_sensor_meas_set: Vec<ExtSensorMeasSet>,
}

impl ExtSensorMeas {
    /// Set the `type_` of each set to the type of the one measurement that it holds, then
    /// update `n` and `sb_length`.
    ///
    /// A set with several measurements is an error, since `type_` announces only one. A set
    /// without a measurement is an error if its `type_` is one that [`ExtSensorMeasSet`] has a
    /// field for, since the padding written in its place would read back as a measurement of
    /// zeros. A set with any other `type_` never holds a measurement and is left unchanged.
    pub(crate) fn update_fields(&mut self) -> Result<(), FieldError> {
        for (index, set) in self.ext_sensor_meas_set.iter_mut().enumerate() {
            let present: Vec<u8> = [
                set.acc.is_some(),
                set.ang_rate.is_some(),
                set.info.is_some(),
                set.vel.is_some(),
                set.zero_vel_flag.is_some(),
            ]
            .into_iter()
            .zip(MEASUREMENT_TYPES)
            .filter_map(|(is_present, type_)| is_present.then_some(type_))
            .collect();
            match present[..] {
                [type_] => set.type_ = type_,
                [] if !MEASUREMENT_TYPES.contains(&set.type_) => {}
                _ => return Err(FieldError::InvalidMeasurementSet(index)),
            }
        }
        self.n = list_length("n", &self.ext_sensor_meas_set)?;
        self.sb_length = sub_block_length("sb_length", self.sb_length, &self.ext_sensor_meas_set)?;
        Ok(())
    }
}

#[repr(u8)]
pub enum ExtSensorMeasSetType {
    Acceleration = 0,
    AngularRate = 1,
    _Reserved = 2,
    Info = 3,
    Velocity = 4,
    ZeroVelocityFlag = 20,
}

bitflags! {
    /// ObsInfo bit field of an [`ExtSensorMeasSet`] sub-block.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ExtSensorMeasObsInfo: u8 {
        /// Bit 0: measurements are temperature compensated.
        const TEMP_COMPENSATED = 1 << 0;
        /// Bit 1: sensor is saturated.
        const SATURATED = 1 << 1;
        /// Bit 2: measurements are scrambled since the "Measurement
        /// Availability" permission is not granted.
        const SCRAMBLED = 1 << 2;
        /// Bits 3-4: proprietary.
        const PROPRIETARY = (1 << 3) | (1 << 4);
        /// Bit 5: sensor data did not pass the internal sanity check.
        const SANITY_CHECK_FAILED = 1 << 5;
    }
}

#[binrw]
#[derive(Clone, Debug)]
pub struct ExtSensorMeasSet {
    #[br(map = map_u1_enum)]
    #[bw(map = unmap_u1_enum)]
    pub source: ConnectionPort,
    #[br(map = map_u1_enum)]
    #[bw(map = unmap_u1_enum)]
    pub sensor_model: ExtSensorModel,
    pub type_: u8,
    #[br(map = |x: u8| ExtSensorMeasObsInfo::from_bits_retain(x))]
    #[bw(map = |x: &ExtSensorMeasObsInfo| x.bits())]
    pub obs_info: ExtSensorMeasObsInfo,

    #[br(if(type_ == ExtSensorMeasSetType::Acceleration as u8))]
    pub acc: Option<ExtSensorMeasAcceleration>,
    #[br(if(type_ == ExtSensorMeasSetType::AngularRate as u8))]
    pub ang_rate: Option<ExtSensorMeasAngularRate>,
    #[br(if(type_ == ExtSensorMeasSetType::Info as u8))]
    pub info: Option<ExtSensorMeasInfo>,
    #[br(if(type_ == ExtSensorMeasSetType::Velocity as u8))]
    pub vel: Option<ExtSensorMeasVelocity>,
    #[br(if(type_ == ExtSensorMeasSetType::ZeroVelocityFlag as u8))]
    pub zero_vel_flag: Option<ExtSensorMeasZeroVelocityFlag>,
}

#[binrw]
#[derive(Clone, Debug)]
pub struct ExtSensorMeasAcceleration {
    #[br(map = map_f8)]
    #[bw(map = unmap_f8)]
    pub ax: Option<f64>,
    #[br(map = map_f8)]
    #[bw(map = unmap_f8)]
    pub ay: Option<f64>,
    #[br(map = map_f8)]
    #[bw(map = unmap_f8)]
    pub az: Option<f64>,
}

#[binrw]
#[derive(Clone, Debug)]
pub struct ExtSensorMeasAngularRate {
    #[br(map = map_f8)]
    #[bw(map = unmap_f8)]
    pub wx: Option<f64>,
    #[br(map = map_f8)]
    #[bw(map = unmap_f8)]
    pub wy: Option<f64>,
    #[br(map = map_f8)]
    #[bw(map = unmap_f8)]
    pub wz: Option<f64>,
}

#[binrw]
#[derive(Clone, Debug)]
pub struct ExtSensorMeasVelocity {
    #[br(map = map_f4)]
    #[bw(map = unmap_f4)]
    pub vx: Option<f32>,
    #[br(map = map_f4)]
    #[bw(map = unmap_f4)]
    pub vy: Option<f32>,
    #[br(map = map_f4)]
    #[bw(map = unmap_f4)]
    pub vz: Option<f32>,
    #[br(map = map_f4)]
    #[bw(map = unmap_f4)]
    pub stdx: Option<f32>,
    #[br(map = map_f4)]
    #[bw(map = unmap_f4)]
    pub stdy: Option<f32>,
    #[br(map = map_f4)]
    #[bw(map = unmap_f4)]
    pub stdz: Option<f32>,
}

#[binrw]
#[derive(Clone, Debug)]
pub struct ExtSensorMeasInfo {
    #[br(map = map_i2)]
    #[bw(map = unmap_i2)]
    pub sensor_temp: Option<i16>,
    /// Sample sequence number while the sensor time stamp is unknown.
    #[br(map = map_u2_zero)]
    #[bw(map = unmap_u2_zero)]
    pub sequence_number: Option<u16>,
    pub _reserved: [u8; 20],
}

#[binrw]
#[derive(Clone, Debug)]
pub struct ExtSensorMeasZeroVelocityFlag {
    pub zero_v_flag: f64,
    pub _reserved: [u8; 16],
}
