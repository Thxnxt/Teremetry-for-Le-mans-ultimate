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

#[derive(Default,Clone,Copy)]
pub struct ReadStats {
    pub copied: bool,
    pub failed: bool,
    pub stale: bool,
}

pub struct Engine {
    pub lap_reading: Option<crate::lap::Reading>,
    pub read_stats: ReadStats,
    mock: bool,
    source: Option<Box<dyn Source>>,
    buf: Vec<u8>,
    probe: Probe,
    fuel: FuelTracker,
    leader: crate::race::LeaderHistory,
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
            lap_reading: None,
            read_stats: ReadStats::default(),
            mock,
            source: None,
            buf: vec![0; OBJECT_SIZE],
            probe: Probe::default(),
            fuel: FuelTracker::default(),
            leader: Default::default(),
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
        self.leader = Default::default();
        self.race = None;
        self.last = Message { state, detail: detail.into(), caps: self.probe.caps, frame: None };
        self.last.clone()
    }

    pub fn tick(&mut self, now: Instant) -> Message {
        self.lap_reading = None;
        self.read_stats = ReadStats::default();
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
        self.read_stats.copied = true;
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
            self.read_stats.stale = true;
            // Release our handle so a closed game's mapping can disappear.
            self.source = None;
            self.frozen = true;
            self.last_open = Some(now);
            return self.status(State::Waiting, PAUSED);
        } else if self.frozen {
            self.read_stats.stale = true;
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
            self.leader = Default::default();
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
        let player_id = player.id;
        if let Some(me) = snap.cars.iter().find(|c| { let id = c.id; id == player_id }) {
            let sector = match me.sector { 1 => 1, 2 => 2, _ => 3 };
            let (x,z) = (me.pos.x,me.pos.z);
            self.lap_reading = Some(crate::lap::Reading {
                number: i32::from(me.total_laps).max(0) + 1,
                invalid: me.in_pits != 0 || me.in_garage_stall != 0 || player.lap_invalidated != 0
                    || me.count_lap_flag != 2 || !matches!(crate::race::flag(&snap.info, me), "GREEN" | "BLUE"),
                previous_time: me.last_lap_time,
                splits: [me.last_sector1, me.last_sector2],
                current: [me.cur_sector1, me.cur_sector2],
                point: crate::lap::Point {
                    distance: me.lap_dist, lap_time: snap.info.current_et - me.lap_start_et,
                    speed_kph: frame.speed_kmh, throttle: frame.throttle, brake: frame.brake,
                    clutch: frame.clutch, steering: frame.steering_deg, gear: frame.gear,
                    abs: frame.abs_active, tc: frame.tc_active, sector,
                    track_x: x.is_finite().then_some(x), track_z: z.is_finite().then_some(z),
                },
            });
        }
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
        self.read_stats.failed = true;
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
            self.race = me.map(|driver| self.leader.read(s, driver));
        }
        let tyres = wheels
            .iter()
            .enumerate()
            .map(|(i,w)| {
                let t = w.temperature;
                let inner = w.tire_inner_layer_temperature;
                let name = if i < 2 { p.front_tire_compound_name } else { p.rear_tire_compound_name };
                let name = text(&name);
                let axle = if i < 2 { p.front_tire_compound_index } else { p.rear_tire_compound_index };
                let carcass = w.tire_carcass_temperature;
                let (pressure, wear, brake) = (w.pressure, w.wear, w.brake_temp);
                let flat = w.flat != 0;
                Tyre {
                    compound_name: (!name.trim().is_empty() && name.trim() != "0" &&
                        !name.chars().any(|c| c.is_control() || c == '�')).then_some(name),
                    compound_index: code(w.compound_index).or_else(|| code(axle)),
                    compound_type: code(w.compound_type),
                    optimal_c: target_c(w.optimal_temp.into()),
                    inner_c: zones_c(inner),
                    carcass_c: kelvin_c(carcass),
                    temps_c: match caps.tyre_zones {
                        TyreZones::Three => zones_c(t).map(Vec::from).unwrap_or_default(),
                        TyreZones::One => {
                            let k = if (200.0..600.0).contains(&carcass) { carcass } else { t[1] };
                            kelvin_c(k).into_iter().collect()
                        }
                        TyreZones::None => vec![],
                    },
                    pressure_kpa: (caps.pressure && (50.0..=400.0).contains(&pressure)).then_some(pressure),
                    // Direction of `wear` is unconfirmed; assumes 1.0 = new.
                    life_pct: (caps.wear && wear > 0.0 && wear <= 1.0).then_some(wear * 100.0),
                    brake_c: (caps.brake_temp && (1.0..=1600.0).contains(&brake)).then_some(brake),
                    flat,
                }
            })
            .collect();

        let (litres, capacity) = (p.fuel, p.fuel_capacity);
        let energy = f64::from(p.virtual_energy);
        let lap = me.map_or(p.lap_number, |c| i32::from(c.total_laps).max(0) + 1);
        let dirty = p.lap_invalidated != 0 || me.map_or(true, |c| {
            !matches!(crate::race::flag(&s.info, c), "GREEN" | "BLUE")
                || c.in_pits != 0 || c.in_garage_stall != 0 || c.count_lap_flag != 2
        });
        let has_energy = caps.virtual_energy && (0.0..=1.001).contains(&energy);
        self.fuel.observe(lap, litres, has_energy.then_some(energy), dirty,
            me.map_or(0.0, |c| c.last_lap_time));
        let per_lap = self.fuel.recent;
        let e_per_lap = self.fuel.energy.filter(|_| has_energy);
        let fuel = Fuel {
            clean_count: self.fuel.count,
            clean_pace: self.fuel.pace,
            session_burn: self.fuel.average,
            litres,
            capacity,
            per_lap,
            laps_left: per_lap.map(|u| litres / u),
            energy_pct: has_energy.then_some(energy * 100.0),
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

/// Accumulate only at line crossings. Latch transient flags throughout the lap.
#[derive(Default)]
pub struct FuelTracker {
    lap: Option<i32>,
    start: (f64, Option<f64>),
    last_fuel: f64,
    dirty: bool,
    used: VecDeque<(f64, Option<f64>)>,
    count: u32,
    average: Option<f64>,
    pace: Option<f64>,
    pub(crate) recent: Option<f64>,
    energy: Option<f64>,
}

impl FuelTracker {
    pub fn observe(&mut self, lap: i32, fuel: f64, energy: Option<f64>, dirty: bool, seconds: f64) {
        let dirty = dirty || !fuel.is_finite() || fuel < 0.0;
        if self.lap == Some(lap) {
            self.dirty |= dirty || fuel > self.last_fuel + 0.05;
            if energy.is_none() { self.start.1 = None; }
        } else {
            if self.lap.is_some_and(|old| lap < old) { *self = Self::default(); }
            let burn = self.start.0 - fuel;
            if self.lap.is_some_and(|old| old > 1 && old.checked_add(1) == Some(lap))
                && !self.dirty && !dirty && burn > 0.01 && fuel <= self.last_fuel + 0.05
                && seconds > 0.0 && seconds.is_finite()
                && self.pace.map_or(true, |pace| seconds <= pace * 1.15)
            {
                let consumption = self.start.1.zip(energy).map(|(a,b)| a-b).filter(|&v| v > 0.0);
                if self.used.len() == 3 { self.used.pop_front(); }
                self.used.push_back((burn, consumption));
                let n = self.used.len() as f64;
                self.recent = Some(self.used.iter().map(|u| u.0).sum::<f64>() / n);
                self.energy = self.used.iter().map(|u| u.1).sum::<Option<f64>>().map(|sum| sum / n);
                let count = self.count as f64;
                self.average = Some((self.average.unwrap_or_default() * count + burn) / (count + 1.0));
                self.pace = Some((self.pace.unwrap_or_default() * count + seconds) / (count + 1.0));
                self.count += 1;
            }
            self.dirty = self.lap.is_none() || dirty;
            self.lap = Some(lap);
            self.start = (fuel, energy);
        }
        self.last_fuel = fuel;
    }
}

#[test]
fn clean_window_and_session_exclude_dirty_and_slow_laps() {
    let mut f = FuelTracker::default();
    let mut fuel = 100.0;
    for lap in 1..=10 {
        f.observe(lap, fuel, None, false, if lap == 7 { 125.0 } else { 100.0 });
        if matches!(lap, 2 | 3 | 4) { f.observe(lap, fuel, None, true, 100.0); }
        fuel -= if lap == 5 { 4.0 } else { 3.0 };
    }
    assert_eq!(f.count, 4);
    assert_eq!(f.recent, Some(3.0));
    assert_eq!(f.average, Some(3.25));
    assert_eq!(f.energy, None);
}

#[test]
fn dirty_scoring_samples_block_fuel_burn_at_the_line() {
    let mut buf = vec![0; OBJECT_SIZE];
    crate::mock::render(&mut buf, 12.0);
    for reason in ["pit", "garage", "cut", "invalid", "sc", "yellow", "sector", "clean"] {
        let mut s = decode::snapshot(&buf).unwrap();
        let mut p = s.player.unwrap();
        let pid = p.id;
        let i = s.cars.iter().position(|c| c.id == pid).unwrap();
        let mut engine = Engine::new(false);
        s.info.game_phase = 5;
        s.info.sector_flag = [0; 3];
        s.cars[i].count_lap_flag = 2;
        s.cars[i].last_lap_time = 100.0;
        p.fuel = 50.0;
        for lap in 1..=3 {
            s.cars[i].total_laps = lap - 1;
            engine.frame(&s, &p);
            if lap == 2 {
                let scoring = s.cars[i];
                match reason {
                    "pit" => s.cars[i].in_pits = 1,
                    "garage" => s.cars[i].in_garage_stall = 1,
                    "cut" => p.lap_invalidated = 1,
                    "invalid" => s.cars[i].count_lap_flag = 1,
                    "sc" => s.info.game_phase = 6,
                    "yellow" => s.cars[i].under_yellow = 1,
                    "sector" => s.info.sector_flag = [1,11,1],
                    _ => {}
                }
                engine.frame(&s, &p);
                s.cars[i] = scoring;
                p.lap_invalidated = 0;
                s.info.game_phase = 5;
                s.info.sector_flag = [0; 3];
            }
            p.fuel -= 3.0;
        }
        assert_eq!(engine.fuel.count, u32::from(matches!(reason, "clean" | "sector")), "{reason}");
    }
}

fn code(v:u8)->Option<u8>{(v>0 && v<255).then_some(v)}
fn kelvin_c(k:f64)->Option<f64>{(200.0..600.0).contains(&k).then_some(k-273.15)}
fn zones_c(v:[f64;3])->Option<[f64;3]>{Some([kelvin_c(v[0])?,kelvin_c(v[1])?,kelvin_c(v[2])?])}
// Accept only disjoint plausible ranges for a Celsius or Kelvin target.
fn target_c(t:f64)->Option<f64>{
    let c=if t>200.0 {t-273.15} else {t};
    (40.0..=160.0).contains(&c).then_some(c)
}

#[test]
fn tyre_optional_channels(){
    assert_eq!(code(0),None);
    assert_eq!(code(255),None);
    assert_eq!(target_c(0.0),None);
    assert_eq!(target_c(f64::NAN),None);
    assert_eq!(target_c(363.15),Some(90.0));
    assert_eq!(target_c(90.0),Some(90.0));
    assert_eq!(zones_c([350.0,0.0,340.0]),None);
    assert_eq!(zones_c([353.15,363.15,373.15]),Some([80.0,90.0,100.0]));
}
