//! Plausibility gate (fatal) and capability probe (per-field fallback).
//!
//! Native LMU_Data has no layout version and no begin/end update counters, so
//! a wrong layout can only be detected from the values themselves.

use crate::decode::{text, Snapshot};
use crate::frame::{Caps, TyreZones};
use crate::layout::*;

fn name_ok(bytes: &[u8]) -> bool {
    match bytes.iter().position(|&b| b == 0) {
        Some(n) => n > 0 && bytes[..n].iter().all(|&b| b >= 0x20),
        None => false,
    }
}

fn within(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

pub fn speed_ms(v: LMUVect3) -> f64 {
    let (x, y, z) = (v.x, v.y, v.z);
    (x * x + y * y + z * z).sqrt()
}

/// Returns every failed check. Empty means the data is safe to show.
pub fn sanity(s: &Snapshot) -> Vec<String> {
    let mut bad = Vec::new();
    let mut check = |ok: bool, what: String| {
        if !ok {
            bad.push(what);
        }
    };
    if s.cars.is_empty() {
        return bad;
    }
    let track_len = s.info.lap_dist;
    let track = s.info.track_name;
    check(name_ok(&track), "trackName is not a readable string".into());
    check(within(track_len, 500.0, 30_000.0), format!("track length {track_len} m"));

    let Some(p) = s.player else { return bad };
    let (rpm, max_rpm, gear) = (p.engine_rpm, p.engine_max_rpm, p.gear);
    let (fuel, cap) = (p.fuel, p.fuel_capacity);
    let (thr, brk, steer) = (p.unfiltered_throttle, p.unfiltered_brake, p.unfiltered_steering);
    let speed = speed_ms(p.local_vel);
    check(within(rpm, 0.0, 25_000.0), format!("RPM {rpm}"));
    check(within(max_rpm, 1_000.0, 25_000.0), format!("max RPM {max_rpm}"));
    check((-1..=10).contains(&gear), format!("gear {gear}"));
    check(within(speed, 0.0, 150.0), format!("speed {speed} m/s"));
    check(within(cap, 1.0, 250.0) && within(fuel, 0.0, cap + 1.0), format!("fuel {fuel} of {cap} L"));
    check(
        within(thr, 0.0, 1.001) && within(brk, 0.0, 1.001) && within(steer, -1.001, 1.001),
        format!("pedals/steering {thr} {brk} {steer}"),
    );
    // A rotation matrix has unit-length rows. Very sensitive to misalignment.
    let rows = p.ori;
    for row in rows {
        let len = speed_ms(row);
        check(within(len, 0.97, 1.03), format!("orientation row length {len}"));
    }
    // Telemetry and scoring are separate arrays; they must agree about "me".
    let id = p.id;
    let name = p.vehicle_name;
    match s.cars.iter().find(|c| {
        let cid = c.id;
        cid == id
    }) {
        Some(c) => {
            let cname = c.vehicle_name;
            check(text(&cname) == text(&name), "vehicle name differs between telemetry and scoring".into());
        }
        None => check(false, format!("player id {id} missing from scoring")),
    }
    bad
}

/// Latches a capability once seen working, so widgets do not flicker.
#[derive(Default)]
pub struct Probe {
    pub caps: Caps,
}

impl Probe {
    pub fn update(&mut self, p: &LMUVehicleTelemetry) {
        let wheels = p.wheels;
        let kelvin = |t: f64| within(t, 200.0, 600.0);
        let zones_ok = wheels.iter().all(|w| {
            let t = w.temperature;
            t.iter().all(|&v| kelvin(v))
        });
        // Identical zones on every wheel means the build mirrors one value.
        let zones_differ = wheels.iter().any(|w| {
            let t = w.temperature;
            (t[0] - t[1]).abs() > 0.05 || (t[1] - t[2]).abs() > 0.05
        });
        let carcass_ok = wheels.iter().all(|w| {
            let t = w.tire_carcass_temperature;
            kelvin(t)
        });
        let c = &mut self.caps;
        if zones_ok && zones_differ {
            c.tyre_zones = TyreZones::Three;
        } else if c.tyre_zones != TyreZones::Three {
            c.tyre_zones = if zones_ok || carcass_ok { TyreZones::One } else { TyreZones::None };
        }
        c.brake_temp |= wheels.iter().all(|w| {
            let t = w.brake_temp;
            within(t, 1.0, 1_600.0)
        });
        c.pressure |= wheels.iter().all(|w| {
            let v = w.pressure;
            within(v, 50.0, 400.0)
        });
        c.wear |= wheels.iter().all(|w| {
            let v = w.wear;
            within(v, 0.0, 1.0)
        }) && wheels.iter().any(|w| {
            let v = w.wear;
            v > 0.0
        });
        c.driver_aids = p.abs_active <= 1 && p.tc_active <= 1;
        let ve = p.virtual_energy;
        c.virtual_energy |= ve > 0.0 && ve <= 1.001;
    }
}
