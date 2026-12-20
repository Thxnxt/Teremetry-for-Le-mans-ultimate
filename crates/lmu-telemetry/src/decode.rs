//! Bounded, copy-out reads from an owned snapshot buffer.
//! No reference to shared memory (or into a packed field) is ever held.

use crate::layout::*;
use std::mem::{offset_of, size_of};

pub const OBJECT_SIZE: usize = size_of::<LMUObjectOut>();

/// # Safety
/// Implement only for `Copy` types where every bit pattern is a valid value.
pub unsafe trait Pod: Copy {}
unsafe impl Pod for i32 {}
unsafe impl Pod for u8 {}
unsafe impl Pod for LMUGeneric {}
unsafe impl Pod for LMUScoringInfo {}
unsafe impl Pod for LMUVehicleScoring {}
unsafe impl Pod for LMUVehicleTelemetry {}

/// Returns `None` instead of reading past the end of the buffer.
pub fn read<T: Pod>(buf: &[u8], offset: usize) -> Option<T> {
    let end = offset.checked_add(size_of::<T>())?;
    let bytes = buf.get(offset..end)?;
    // SAFETY: `bytes` is exactly size_of::<T>() long, T is Pod, and
    // read_unaligned has no alignment requirement.
    Some(unsafe { std::ptr::read_unaligned(bytes.as_ptr().cast::<T>()) })
}

pub const GENERIC: usize = offset_of!(LMUObjectOut, generic);
pub const SCORING: usize = offset_of!(LMUObjectOut, scoring);
pub const TELEMETRY: usize = offset_of!(LMUObjectOut, telemetry);
pub const SCORING_INFO: usize = SCORING + offset_of!(LMUScoringData, scoring_info);
pub const VEH_SCORING: usize = SCORING + offset_of!(LMUScoringData, veh_scoring_info);
pub const ACTIVE_VEHICLES: usize = TELEMETRY + offset_of!(LMUTelemetryData, active_vehicles);
pub const PLAYER_IDX: usize = TELEMETRY + offset_of!(LMUTelemetryData, player_vehicle_idx);
pub const HAS_VEHICLE: usize = TELEMETRY + offset_of!(LMUTelemetryData, player_has_vehicle);
pub const TELEM_INFO: usize = TELEMETRY + offset_of!(LMUTelemetryData, telem_info);

pub fn scoring_offset(i: usize) -> usize {
    VEH_SCORING + i * size_of::<LMUVehicleScoring>()
}
pub fn telemetry_offset(i: usize) -> usize {
    TELEM_INFO + i * size_of::<LMUVehicleTelemetry>()
}

/// Text of a fixed, NUL-terminated field. Lossy: the encoding is undocumented.
pub fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// Everything one frame needs, copied out of the buffer.
pub struct Snapshot {
    pub game_version: i32,
    pub info: LMUScoringInfo,
    pub cars: Vec<LMUVehicleScoring>,
    pub active_vehicles: usize,
    pub player_idx: usize,
    /// `None` in menus, at the monitor without a car, or while spectating.
    pub player: Option<LMUVehicleTelemetry>,
}

pub fn snapshot(buf: &[u8]) -> Result<Snapshot, String> {
    let short = || format!("buffer is {} bytes, need {OBJECT_SIZE}", buf.len());
    if buf.len() < OBJECT_SIZE {
        return Err(short());
    }
    let generic: LMUGeneric = read(buf, GENERIC).ok_or_else(short)?;
    let info: LMUScoringInfo = read(buf, SCORING_INFO).ok_or_else(short)?;
    let n = info.num_vehicles;
    if !(0..=MAX_VEHICLES as i32).contains(&n) {
        return Err(format!("numVehicles = {n}, expected 0..={MAX_VEHICLES}"));
    }
    let active = read::<u8>(buf, ACTIVE_VEHICLES).ok_or_else(short)? as usize;
    let idx = read::<u8>(buf, PLAYER_IDX).ok_or_else(short)? as usize;
    let has = read::<u8>(buf, HAS_VEHICLE).ok_or_else(short)?;
    if active > MAX_VEHICLES || has > 1 {
        return Err(format!("activeVehicles = {active}, playerHasVehicle = {has}"));
    }
    let player = if has == 1 && n > 0 {
        if idx >= active {
            return Err(format!("playerVehicleIdx {idx} >= activeVehicles {active}"));
        }
        read(buf, telemetry_offset(idx))
    } else {
        None
    };
    let cars = (0..n as usize).filter_map(|i| read(buf, scoring_offset(i))).collect();
    Ok(Snapshot {
        game_version: generic.game_version,
        info,
        cars,
        active_vehicles: active,
        player_idx: idx,
        player,
    })
}
