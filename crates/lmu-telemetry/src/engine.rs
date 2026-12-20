//! One `tick()` per UI frame: connect, copy, verify, decode, derive.

use crate::decode::{self, text, Snapshot, OBJECT_SIZE};
use crate::frame::*;
use crate::layout::*;
use crate::mock::MockSource;
use crate::source::{open_live, Source};
use crate::verify::{sanity, speed_ms, Probe};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const PASSES_TO_GO_LIVE: u32 = 10;
const FAILS_TO_REPORT: u32 = 30;
const STALE_AFTER: Duration = Duration::from_secs(2);
const RETRY_EVERY: Duration = Duration::from_secs(1);
const PAUSED: &str = "Game paused, in menus, or closed";

pub struct Engine {
    mock: bool,
    source: Option<Box<dyn Source>>,
    buf: Vec<u8>,
    probe: Probe,
    fuel: FuelTracker,
    passes: u32,
    fails: u32,
    last_open: Option<Instant>,
    clock: (u64, u64),
    changed_at: Instant,
    frozen: bool,
    car_key: (String, String, i32, i32),
    session_time: f64,
    pub race: Option<crate::race::Race>,
    last: Message,
}

impl Engine {
    pub fn new(mock: bool) -> Self {
        Self {
            mock,
            source: None,
            buf: vec![0; OBJECT_SIZE],
            probe: Probe::default(),
            fuel: FuelTracker::default(),
            passes: 0,
            fails: 0,
            last_open: None,
            clock: (0, 0),
            changed_at: Instant::now(),
            frozen: false,
            car_key: Default::default(),
            session_time: 0.0,
            race: None,
            last: Message::default(),
        }
    }

    /// Run on a caller-supplied source (tests, replaying dumps).
    pub fn with_source(source: Box<dyn Source>, now: Instant) -> Self {
        Self { source: Some(source), changed_at: now, ..Self::new(false) }
    }

    pub fn set_mock(&mut self, mock: bool) {
        if mock != self.mock {
            *self = Self::new(mock);
        }
    }

    fn status(&mut self, state: State, detail: impl Into<String>) -> Message {
        self.race = None;
        self.last = Message { state, detail: detail.into(), caps: self.probe.caps, frame: None };
        self.last.clone()
    }

    pub fn tick(&mut self, now: Instant) -> Message {
        if self.source.is_none() {
            if self.last_open.is_some_and(|t| now.duration_since(t) < RETRY_EVERY) {
                return self.last.clone();
            }
            self.last_open = Some(now);
            let opened = if self.mock {
                Ok(Box::new(MockSource::new()) as Box<dyn Source>)
            } else {
                open_live()
            };
            match opened {
                Ok(s) => {
                    self.source = Some(s);
                    self.changed_at = now;
                    self.passes = 0;
                }
                Err(e) => return self.status(State::Waiting, e),
            }
        }
        let Some(source) = self.source.as_mut() else { return self.last.clone() };
        if let Err(e) = source.copy_into(&mut self.buf) {
            if self.fails >= FAILS_TO_REPORT {
                self.source = None;
                self.last_open = Some(now);
            }
            return self.fail(e);
        }
        let snap = match decode::snapshot(&self.buf) {
            Ok(s) => s,
            Err(e) => return self.fail(e),
        };

        // Stale data: the mapping outlives the game while we hold it open.
        let et = snap.info.current_et;
        let pet = snap.player.map_or(0.0, |p| p.elapsed_time);
        let clock = (et.to_bits(), pet.to_bits());
        if clock != self.clock {
            self.clock = clock;
            self.changed_at = now;
            self.frozen = false;
        } else if now.duration_since(self.changed_at) > STALE_AFTER {
            // Release our handle so a closed game's mapping can disappear.
            self.source = None;
            self.frozen = true;
            self.last_open = Some(now);
            return self.status(State::Waiting, PAUSED);
        } else if self.frozen {
            // Reopened, but the clock still has not moved: stay quiet.
            return self.status(State::Waiting, PAUSED);
        }

        let problems = sanity(&snap);
        if !problems.is_empty() {
            return self.fail(problems.join("; "));
        }
        self.fails = 0;
        let Some(player) = snap.player else {
            self.passes = 0;
            self.fuel = FuelTracker::default();
            return self.status(State::Waiting, "Connected. Waiting for you to get in a car");
        };

        let track = snap.info.track_name;
        let name = player.vehicle_name;
        let key = (text(&track), text(&name), snap.info.session, player.id);
        if key != self.car_key || et + 0.5 < self.session_time {
            self.car_key = key;
            self.race = None;
            self.probe = Probe::default();
            self.fuel = FuelTracker::default();
        }
        self.session_time = et;
        self.passes = self.passes.saturating_add(1);
        if self.passes < PASSES_TO_GO_LIVE {
            return self.status(State::Verifying, "Checking the memory layout");
        }
        self.probe.update(&player);
        let frame = self.frame(&snap, &player);
        let version = snap.game_version;
        self.last = Message {
            state: if self.mock { State::Mock } else { State::Live },
            detail: format!("game version {version}"),
            caps: self.probe.caps,
            frame: Some(frame),
        };
        self.last.clone()
    }

    /// A single bad read is skipped. A run of them is reported.
    fn fail(&mut self, why: String) -> Message {
        self.fails = self.fails.saturating_add(1);
        if self.fails >= FAILS_TO_REPORT {
            self.passes = 0;
            return self.status(State::Mismatch, why);
        }
        self.last.clone()
    }

    fn frame(&mut self, s: &Snapshot, p: &LMUVehicleTelemetry) -> Frame {
        let caps = self.probe.caps;
        let pid = p.id;
        let me = s.cars.iter().find(|c| {
            let id = c.id;
            id == pid
        });
        let wheels = p.wheels;
        if self.race.as_ref().is_none_or(|race| race.elapsed != s.info.current_et) {
            self.race = me.map(|driver| crate::race::read_race(s, driver));
        }
        let tyres = wheels
            .iter()
            .map(|w| {
                let t = w.temperature;
                let carcass = w.tire_carcass_temperature;
                let (pressure, wear, brake) = (w.pressure, w.wear, w.brake_temp);
                let flat = w.flat != 0;
                Tyre {
                    temps_c: match caps.tyre_zones {
                        TyreZones::Three => t.iter().map(|k| k - 273.15).collect(),
                        TyreZones::One => {
                            let k = if (200.0..600.0).contains(&carcass) { carcass } else { t[1] };
                            vec![k - 273.15]
                        }
                        TyreZones::None => vec![],
                    },
                    pressure_kpa: caps.pressure.then_some(pressure),
                    // Direction of `wear` is unconfirmed; assumes 1.0 = new.
                    life_pct: caps.wear.then_some(wear * 100.0),
                    brake_c: caps.brake_temp.then_some(brake),
                    flat,
                }
            })
            .collect();

        let (litres, capacity) = (p.fuel, p.fuel_capacity);
        let energy = f64::from(p.virtual_energy);
        let lap = p.lap_number;
        let in_pits = me.is_some_and(|c| c.in_pits != 0);
        let caution = s.info.game_phase == 6;
        self.fuel.update(lap, litres, energy, in_pits || caution);
        let per_lap = self.fuel.per_lap(|u| u.0);
        let e_per_lap = caps.virtual_energy.then(|| self.fuel.per_lap(|u| u.1)).flatten();
        let fuel = Fuel {
            litres,
            capacity,
            per_lap,
            laps_left: per_lap.map(|u| litres / u),
            energy_pct: caps.virtual_energy.then_some(energy * 100.0),
            energy_per_lap_pct: e_per_lap.map(|u| u * 100.0),
            energy_laps_left: e_per_lap.map(|u| energy / u),
        };

        let steering = p.unfiltered_steering;
        let range = f64::from(p.physical_steering_wheel_range);
        let delta = p.delta_best;
        let best = me.map_or(0.0, |c| c.best_lap_time);
        Frame {
            speed_kmh: speed_ms(p.local_vel) * 3.6,
            gear: p.gear,
            rpm: p.engine_rpm,
            max_rpm: p.engine_max_rpm,
            throttle: p.unfiltered_throttle,
            brake: p.unfiltered_brake,
            clutch: {
                let clutch = p.unfiltered_clutch;
                (0.0..=1.0).contains(&clutch).then_some(clutch)
            },
            steering,
            steering_deg: steering * range / 2.0,
            abs_active: caps.driver_aids && p.abs_active != 0,
            tc_active: caps.driver_aids && p.tc_active != 0,
            limiter: p.speed_limiter != 0,
            delta: (best > 0.0 && delta.is_finite() && delta.abs() < 60.0).then_some(delta),
            tyres,
            fuel,
            relative: me.map(|m| relative(s, m)).unwrap_or_default(),
        }
    }
}

/// Up to three cars each side of you on track, nearest first from the middle.
pub fn relative(s: &Snapshot, me: &LMUVehicleScoring) -> Vec<Rival> {
    let len = s.info.lap_dist;
    let (my_id, my_into, my_dist) = (me.id, me.time_into_lap, me.lap_dist);
    let my_laps = me.total_laps;
    let est = me.estimated_lap_time;
    let lap_time = if est > 10.0 && est.is_finite() { est } else { 120.0 };
    if !(len > 0.0) {
        return vec![];
    }
    let wrap = |v: f64, m: f64| v - (v / m).round() * m;
    let mut all: Vec<Rival> = s
        .cars
        .iter()
        .filter_map(|c| {
            let (id, into, dist) = (c.id, c.time_into_lap, c.lap_dist);
            let (laps, status, garage) = (c.total_laps, c.finish_status, c.in_garage_stall);
            if id == my_id || status >= 2 || garage != 0 {
                return None;
            }
            let ahead_m = wrap(dist - my_dist, len);
            let mut gap = wrap(into - my_into, lap_time);
            // If the game's estimate disagrees with position, trust position.
            if !gap.is_finite() || gap.signum() != ahead_m.signum() {
                gap = ahead_m / len * lap_time;
            }
            let progress = f64::from(laps) - f64::from(my_laps) + (dist - my_dist) / len;
            let driver = c.driver_name;
            let class = c.vehicle_class;
            Some(Rival {
                id,
                place: c.place,
                name: text(&driver),
                class: text(&class),
                gap_s: gap,
                lap_delta: (progress - ahead_m / len).round().clamp(-99.0, 99.0) as i8,
                in_pits: c.in_pits != 0,
            })
        })
        .collect();
    all.sort_by(|a, b| b.gap_s.total_cmp(&a.gap_s));
    let split = all.iter().position(|r| r.gap_s < 0.0).unwrap_or(all.len());
    all[split.saturating_sub(3)..(split + 3).min(all.len())].to_vec()
}

/// Median use over the last five clean laps.
#[derive(Default)]
pub struct FuelTracker {
    lap: Option<i32>,
    start: (f64, f64),
    last_fuel: f64,
    dirty: bool,
    used: VecDeque<(f64, f64)>,
}

impl FuelTracker {
    pub fn update(&mut self, lap: i32, fuel: f64, energy: f64, dirty: bool) {
        match self.lap {
            Some(prev) if lap == prev => {
                // Fuel going up means a refuel.
                self.dirty |= dirty || fuel > self.last_fuel + 0.05;
            }
            Some(prev) => {
                let used = (self.start.0 - fuel, self.start.1 - energy);
                if lap < prev { self.used.clear(); }
                if prev.checked_add(1) == Some(lap) && !self.dirty && !dirty && used.0 > 0.01 {
                    self.used.push_back(used);
                    if self.used.len() > 5 {
                        self.used.pop_front();
                    }
                }
                self.begin(lap, fuel, energy, dirty);
            }
            // The lap we join on is partial, so it never counts.
            None => self.begin(lap, fuel, energy, true),
        }
        self.last_fuel = fuel;
    }

    fn begin(&mut self, lap: i32, fuel: f64, energy: f64, dirty: bool) {
        self.lap = Some(lap);
        self.start = (fuel, energy);
        self.dirty = dirty;
    }

    pub fn per_lap(&self, pick: impl Fn(&(f64, f64)) -> f64) -> Option<f64> {
        let mut v: Vec<f64> = self.used.iter().map(pick).filter(|&u| u > 0.0).collect();
        v.sort_by(f64::total_cmp);
        let n = v.len();
        (n > 0).then(|| (v[(n - 1) / 2] + v[n / 2]) / 2.0)
    }
}
