use super::common::RiseSet;
use crate::util::{
    binrw::{
        map_i1, map_u1_zero, map_u2, map_u4, unmap_i1, unmap_u1_zero, unmap_u2, unmap_u4,
        NestedBlock, NestedHeader, SubBlock,
    },
    fields::{list_length, sub_block_length, FieldError},
    signal::glonass_frequency_number,
};
use alloc::vec::Vec;
use binrw::binrw;
use core::array::from_fn;
use num_enum::FromPrimitive;

/// Health of one signal from a 2-bit status slot.
#[derive(Clone, Copy, Debug, FromPrimitive)]
#[repr(u8)]
pub enum SignalHealth {
    /// Health unknown or not applicable.
    Unknown = 0,
    Healthy = 1,
    #[num_enum(default)]
    Reserved = 2,
    Unhealthy = 3,
}

/// Tracking status of one signal from a 2-bit status slot.
#[derive(Clone, Copy, Debug, FromPrimitive)]
#[repr(u8)]
pub enum TrackingStatus {
    /// Idle or not applicable.
    Idle = 0,
    Search = 1,
    Sync = 2,
    #[num_enum(default)]
    Tracking = 3,
}

/// PVT usage of one signal from a 2-bit status slot.
#[derive(Clone, Copy, Debug, FromPrimitive)]
#[repr(u8)]
pub enum PvtStatus {
    NotUsed = 0,
    WaitingEphemeris = 1,
    Used = 2,
    #[num_enum(default)]
    Rejected = 3,
}

// ChannelStatus Block 4013
#[binrw]
#[derive(Clone, Debug)]
pub struct ChannelStatus {
    #[br(map = map_u4)]
    #[bw(map = unmap_u4)]
    pub tow: Option<u32>,
    #[br(map = map_u2)]
    #[bw(map = unmap_u2)]
    pub wnc: Option<u16>,
    pub n: u8,
    pub sb1_length: u8,
    pub sb2_length: u8,
    pub reserved: [u8; 3],
    #[br(args { count: usize::from(n), inner: (usize::from(sb1_length), usize::from(sb2_length)) },
         map = |v: Vec<NestedBlock<ChannelSatInfoHeader, ChannelStateInfo>>| v.into_iter().map(ChannelSatInfo::from).collect())]
    #[bw(args_raw = (usize::from(*sb1_length), usize::from(*sb2_length)),
         map = |v: &Vec<ChannelSatInfo>| v.iter().cloned().map(NestedBlock::from).collect::<Vec<NestedBlock<ChannelSatInfoHeader, ChannelStateInfo>>>())]
    pub sat_info: Vec<ChannelSatInfo>,
}

impl ChannelStatus {
    /// Set `n` to the number of entries in `sat_info`, and the `n2` of each entry to the
    /// number of entries in its `state_info`.
    ///
    /// Increase `sb1_length` if it is too small to hold the fields of an entry in `sat_info`,
    /// not counting its `state_info`. Increase `sb2_length` if it is too small to hold the
    /// largest entry in any `state_info`.
    pub(crate) fn update_fields(&mut self) -> Result<(), FieldError> {
        self.n = list_length("n", &self.sat_info)?;
        for sub_block in &mut self.sat_info {
            sub_block.n2 = list_length("n2", &sub_block.state_info)?;
            self.sb2_length =
                sub_block_length("sb2_length", self.sb2_length, &sub_block.state_info)?;
        }
        let headers = self.sat_info.iter().map(|sub_block| {
            NestedBlock::<ChannelSatInfoHeader, ChannelStateInfo>::from(sub_block.clone()).header
        });
        self.sb1_length = sub_block_length("sb1_length", self.sb1_length, headers)?;
        Ok(())
    }
}

// First-level header of a ChannelSatInfo sub-block. Internal wire type; the flat
// public ChannelSatInfo is bridged from NestedBlock via From/Into.
#[binrw]
#[derive(Clone, Debug)]
struct ChannelSatInfoHeader {
    pub svid: u8,
    /// GLONASS frequency number with an offset of 8, from 1 to 14 for satellites launched
    /// after 2005 and up to 21 before that (supported in firmware prior to 1.5.x); reserved
    /// otherwise.
    #[br(map = map_u1_zero)]
    #[bw(map = unmap_u1_zero)]
    pub freq_nr: Option<u8>,
    pub reserved1: [u8; 2],
    /// Bit field: bits 0-8 azimuth in degrees, bits 14-15 rise/set indicator.
    pub azimuth_rise_set: u16,
    /// Sequence of 2-bit health status fields, one per signal.
    pub health_status: u16,
    /// Elevation in degrees relative to the local horizontal plane.
    #[br(map = map_i1)]
    #[bw(map = unmap_i1)]
    pub elevation: Option<i8>,
    pub n2: u8,
    pub rx_channel: u8,
    pub reserved2: u8,
}

impl NestedHeader for ChannelSatInfoHeader {
    fn nested_count(&self) -> usize {
        usize::from(self.n2)
    }
}

/// One satellite's channel status: the first-level header fields followed by its
/// per-antenna state sub-blocks.
#[derive(Clone, Debug)]
pub struct ChannelSatInfo {
    pub svid: u8,
    pub freq_nr: Option<u8>,
    pub reserved1: [u8; 2],
    pub azimuth_rise_set: u16,
    pub health_status: u16,
    pub elevation: Option<i8>,
    pub n2: u8,
    pub rx_channel: u8,
    pub reserved2: u8,
    pub state_info: Vec<ChannelStateInfo>,
}

impl From<NestedBlock<ChannelSatInfoHeader, ChannelStateInfo>> for ChannelSatInfo {
    fn from(nb: NestedBlock<ChannelSatInfoHeader, ChannelStateInfo>) -> Self {
        ChannelSatInfo {
            svid: nb.header.svid,
            freq_nr: nb.header.freq_nr,
            reserved1: nb.header.reserved1,
            azimuth_rise_set: nb.header.azimuth_rise_set,
            health_status: nb.header.health_status,
            elevation: nb.header.elevation,
            n2: nb.header.n2,
            rx_channel: nb.header.rx_channel,
            reserved2: nb.header.reserved2,
            state_info: nb.items.into_iter().map(SubBlock::into_inner).collect(),
        }
    }
}

impl From<ChannelSatInfo> for NestedBlock<ChannelSatInfoHeader, ChannelStateInfo> {
    fn from(si: ChannelSatInfo) -> Self {
        NestedBlock {
            header: ChannelSatInfoHeader {
                svid: si.svid,
                freq_nr: si.freq_nr,
                reserved1: si.reserved1,
                azimuth_rise_set: si.azimuth_rise_set,
                health_status: si.health_status,
                elevation: si.elevation,
                n2: si.n2,
                rx_channel: si.rx_channel,
                reserved2: si.reserved2,
            },
            items: si.state_info.into_iter().map(SubBlock::from).collect(),
        }
    }
}

impl ChannelSatInfo {
    /// GLONASS frequency number, from -7 to 6 for satellites launched after 2005 and up to 13
    /// before that (supported in firmware prior to 1.5.x), None when the receiver reports 0.
    /// Only GLONASS satellites set it; for other satellites the value is reserved.
    pub fn frequency_number(&self) -> Option<i8> {
        self.freq_nr.map(glonass_frequency_number)
    }

    /// Azimuth in degrees from bits 0-8, 0 is North; None when the raw value is 511.
    pub fn azimuth(&self) -> Option<u16> {
        let value = self.azimuth_rise_set & 0x1FF;
        if value == 511 {
            None
        } else {
            Some(value)
        }
    }

    /// Rise/set indicator from bits 14-15 of the azimuth field.
    pub fn rise_set(&self) -> RiseSet {
        RiseSet::from((self.azimuth_rise_set >> 14) as u8)
    }

    /// Health of each of the eight 2-bit signal slots in health_status. Which
    /// signal a slot maps to depends on the constellation; see the
    /// ChannelStatus tables in the reference guide.
    pub fn health_statuses(&self) -> [SignalHealth; 8] {
        from_fn(|i| SignalHealth::from((self.health_status >> (2 * i)) as u8 & 0x03))
    }
}

// ChannelStateInfo sub-sub-block
#[binrw]
#[derive(Clone, Debug)]
pub struct ChannelStateInfo {
    /// Antenna number, 0 for the main antenna.
    pub antenna: u8,
    pub reserved: u8,
    /// Sequence of 2-bit tracking status fields: 0 idle, 1 search, 2 sync, 3 tracking.
    pub tracking_status: u16,
    /// Sequence of 2-bit PVT status fields: 0 not used, 1 waiting, 2 used, 3 rejected.
    pub pvt_status: u16,
    pub pvt_info: u16,
}

impl ChannelStateInfo {
    /// Tracking status of each of the eight 2-bit signal slots in
    /// tracking_status. Which signal a slot maps to depends on the
    /// constellation; see the ChannelStatus tables in the reference guide.
    pub fn tracking_statuses(&self) -> [TrackingStatus; 8] {
        from_fn(|i| TrackingStatus::from((self.tracking_status >> (2 * i)) as u8 & 0x03))
    }

    /// PVT usage of each of the eight 2-bit signal slots in pvt_status. Which
    /// signal a slot maps to depends on the constellation; see the
    /// ChannelStatus tables in the reference guide.
    pub fn pvt_statuses(&self) -> [PvtStatus; 8] {
        from_fn(|i| PvtStatus::from((self.pvt_status >> (2 * i)) as u8 & 0x03))
    }
}
