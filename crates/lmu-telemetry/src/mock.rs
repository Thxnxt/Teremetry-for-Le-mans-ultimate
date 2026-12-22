//! Builds a fake `LMU_Data` image, so demo mode and the tests run the same
//! verify and decode path as the game.

use crate::decode::*;
use crate::layout::*;
use crate::source::Source;
use std::mem::size_of;
use std::time::Instant;

const TRACK_M: f64 = 4000.0;
const LAP_S: f64 = 40.0;
const CARS: usize = 12;

pub struct MockSource {
    start: Instant,
}

impl MockSource {
    pub fn new() -> Self {
        Self { start: Instant::now() }
    }
}

impl Default for MockSource {
    fn default() -> Self {
        Self::new()
    }
}

impl Source for MockSource {
    fn copy_into(&mut self, buf: &mut [u8]) -> Result<(), String> {
        render(buf, self.start.elapsed().as_secs_f64());
        Ok(())
    }
}

fn zeroed<T: Copy>() -> T {
    // SAFETY: only used with the layout structs, which are plain numbers.
    unsafe { std::mem::zeroed() }
}

fn put<T: Copy>(buf: &mut [u8], offset: usize, value: T) {
    let dst = &mut buf[offset..offset + size_of::<T>()];
    // SAFETY: dst is exactly size_of::<T>() bytes; write is unaligned.
    unsafe { std::ptr::write_unaligned(dst.as_mut_ptr().cast::<T>(), value) }
}

fn name<const N: usize>(s: &str) -> [u8; N] {
    let mut out = [0; N];
    let n = s.len().min(N - 1);
    out[..n].copy_from_slice(&s.as_bytes()[..n]);
    out
}

/// Write the state at `t` seconds into `buf`.
pub fn render(buf: &mut [u8], t: f64) {
    buf.fill(0);
    let mut generic: LMUGeneric = zeroed();
    generic.game_version = 1;
    put(buf, GENERIC, generic);

    let mut info: LMUScoringInfo = zeroed();
    info.track_name = name("Mock Raceway");
    info.current_et = 100.0 + t;
    info.lap_dist = TRACK_M;
    info.num_vehicles = CARS as i32;
    info.game_phase = if t % 180.0 >= 175.0 { 6 } else { 5 };
    info.session = 10;
    info.end_et = 1900.0;
    info.session_time_remaining = (1800.0 - t).max(0.0) as f32;
    put(buf, SCORING_INFO, info);

    let my_laps = t / LAP_S;
    for i in 0..CARS {
        let offset_s = if i == 0 { 0.0 } else { (i as f64 - 5.5) * 1.7 };
        let into = (t + offset_s).rem_euclid(LAP_S);
        let mut car: LMUVehicleScoring = zeroed();
        car.id = i as i32;
        car.driver_name = name(&if i == 0 { "You".into() } else { format!("Driver {i}") });
        car.vehicle_name = name(&format!("Car {i}"));
        car.vehicle_class = name(if i % 3 == 0 { "Hypercar" } else { "LMGT3" });
        car.place = (CARS - i) as u8;
        car.total_laps = ((t + offset_s) / LAP_S).floor() as i16;
        car.lap_dist = into / LAP_S * TRACK_M;
        car.time_into_lap = into;
        car.estimated_lap_time = LAP_S;
        car.best_lap_time = LAP_S;
        car.last_lap_time = LAP_S + i as f64 * 0.12;
        let angle = std::f64::consts::TAU * into / LAP_S;
        car.pos.x = 750.0 * angle.cos();
        car.pos.z = -430.0 * angle.sin() + 85.0 * (3.0 * angle).sin();
        if i == 1 {
            let player_angle = std::f64::consts::TAU * my_laps;
            car.pos.x = 750.0 * player_angle.cos() + 3.0;
            car.pos.z = -430.0 * player_angle.sin() + 85.0 * (3.0 * player_angle).sin()
                + 14.0 * (t / 4.0).sin();
            car.lap_dist = (t / LAP_S * TRACK_M - 14.0 * (t / 4.0).sin()).rem_euclid(TRACK_M);
        }
        if i == 0 {
            car.ori = [
                LMUVect3 { x:1.0,y:0.0,z:0.0 },
                LMUVect3 { x:0.0,y:1.0,z:0.0 },
                LMUVect3 { x:0.0,y:0.0,z:1.0 },
            ];
            car.flag = if t % 30.0 > 25.0 { 6 } else { 0 };
        }
        car.is_player = u8::from(i == 0);
        put(buf, scoring_offset(i), car);
    }

    let phase = (t * 0.9).sin();
    let mut p: LMUVehicleTelemetry = zeroed();
    p.id = 0;
    p.vehicle_name = name("Car 0");
    p.elapsed_time = 100.0 + t;
    p.lap_number = my_laps.floor() as i32 + 1;
    p.gear = (4.0 + 2.4 * phase).round() as i32;
    p.engine_rpm = 5000.0 + 3200.0 * (t * 2.3).sin().abs();
    p.engine_max_rpm = 8500.0;
    p.local_vel.z = -(55.0 + 22.0 * phase);
    p.unfiltered_throttle = (phase * 2.0 + 0.5).clamp(0.0, 1.0);
    p.unfiltered_brake = (-phase * 1.6 - 0.3).clamp(0.0, 1.0);
    p.unfiltered_steering = 0.3 * (t * 1.3).sin();
    p.physical_steering_wheel_range = 540.0;
    p.tc_active = u8::from(phase > 0.7 && (t * 6.0).sin() > 0.0);
    p.abs_active = u8::from(phase < -0.7 && (t * 7.0).sin() > 0.0);
    p.delta_best = 0.6 * (t * 0.35).sin();
    p.fuel_capacity = 90.0;
    p.fuel = (70.0 - 1.9 * my_laps).max(1.0);
    p.virtual_energy = (0.9 - 0.035 * my_laps).max(0.02) as f32;
    let axis = |x, y, z| LMUVect3 { x, y, z };
    p.ori = [axis(1.0, 0.0, 0.0), axis(0.0, 1.0, 0.0), axis(0.0, 0.0, 1.0)];
    let mut wheels = [zeroed::<LMUWheel>(); 4];
    for (i, w) in wheels.iter_mut().enumerate() {
        let base = 273.15 + 82.0 + 6.0 * phase + i as f64 * 2.0;
        w.temperature = [base + 4.0, base + 1.0, base - 3.0];
        w.tire_carcass_temperature = base;
        w.pressure = 170.0 + i as f64 * 2.0;
        w.wear = 0.97 - 0.004 * my_laps;
        w.brake_temp = 380.0 + 200.0 * p.unfiltered_brake + if i < 2 { 80.0 } else { 0.0 };
    }
    p.wheels = wheels;
    put(buf, ACTIVE_VEHICLES, 1u8);
    put(buf, PLAYER_IDX, 0u8);
    put(buf, HAS_VEHICLE, 1u8);
    put(buf, telemetry_offset(0), p);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Engine, FuelTracker};
    use crate::frame::State;
    use crate::verify::sanity;
    use std::time::Duration;

    fn image() -> Vec<u8> {
        let mut buf = vec![0; OBJECT_SIZE];
        render(&mut buf, 12.0);
        buf
    }

    #[test]
    fn radar_projects_world_axes_and_excludes_pits() {
        let mut s = snapshot(&image()).unwrap();
        s.cars[0].pos = LMUVect3 {x:0.0,y:0.0,z:0.0};
        let me = s.cars[0];
        s.cars[1].pos = LMUVect3 {x:3.0,y:0.0,z:-4.0};
        let race = crate::race::read_race(&s,&me);
        assert_eq!(race.contacts.len(),1);
        assert_eq!((race.contacts[0].right,race.contacts[0].ahead),(3.0,4.0));
        let mut turned = me;
        turned.ori = [
            LMUVect3{x:0.0,y:0.0,z:-1.0},
            LMUVect3{x:0.0,y:1.0,z:0.0},
            LMUVect3{x:1.0,y:0.0,z:0.0}
        ];
        let race = crate::race::read_race(&s,&turned);
        assert_eq!((race.contacts[0].right,race.contacts[0].ahead),(-4.0,3.0));
        s.cars[1].in_pits = 1;
        assert!(crate::race::read_race(&s,&me).contacts.is_empty());
    }

    #[test]
    fn flags_and_strategy_obey_session_limits() {
        let mut s = snapshot(&image()).unwrap();
        let mut me = s.cars[0];
        me.flag = 6;
        s.info.max_laps = 5;
        let race = crate::race::read_race(&s,&me);
        assert_eq!(race.flag,"BLUE");
        assert_eq!(race.planned_laps,Some(4.7));
        assert_eq!(race.entries.len(),12);
        s.info.max_laps = i32::MAX;
        s.info.session_time_remaining = 75.0;
        assert_eq!(crate::race::read_race(&s,&me).planned_laps,Some(2.7));
        s.info.game_phase = 6;
        let yellow = crate::race::read_race(&s,&me);
        assert_eq!(yellow.flag,"FULL YELLOW");
        assert_eq!(yellow.planned_laps,None);
        s.info.game_phase = 5;
        s.info.session = 1;
        s.info.sector_flag = [255,1,0];
        let practice = crate::race::read_race(&s,&me);
        assert_eq!(practice.flag,"BLUE");
        me.flag = 0;
        for session in [1,5,10] {
            s.info.session = session;
            s.info.sector_flag = [1,11,1];
            me.under_yellow = 0;
            let green = crate::race::read_race(&s,&me);
            assert_eq!(green.flag, "GREEN");
            let json = serde_json::to_value(&green).unwrap();
            assert_eq!(json["rawFlags"]["sectorFlag"], serde_json::json!([1,11,1]));
            me.under_yellow = 1;
            assert_eq!(crate::race::read_race(&s,&me).flag, "LOCAL YELLOW");
        }
        assert_eq!(practice.planned_laps,None);
    }

    #[test]
    fn mock_passes_every_check() {
        let snap = snapshot(&image()).unwrap();
        assert_eq!(sanity(&snap), Vec::<String>::new());
    }

    #[test]
    fn shifted_layout_is_rejected() {
        for shift in [1, 4, 8, 260] {
            let mut buf = image();
            let at = telemetry_offset(0);
            buf.copy_within(at..at + size_of::<LMUVehicleTelemetry>(), at + shift);
            buf[at..at + shift].fill(0);
            let bad = snapshot(&buf).map(|s| sanity(&s));
            assert!(bad.map_or(true, |b| !b.is_empty()), "shift {shift} passed");
        }
    }

    #[test]
    fn garbage_and_short_buffers_do_not_panic() {
        assert!(snapshot(&[0; 16]).is_err());
        assert!(snapshot(&vec![0xFF; OBJECT_SIZE]).is_err());
    }

    #[test]
    fn engine_goes_live_and_reports_neighbours() {
        let mut e = Engine::new(true);
        let t0 = Instant::now();
        let mut last = e.tick(t0);
        for i in 1..20 {
            std::thread::sleep(Duration::from_millis(2));
            last = e.tick(t0 + Duration::from_millis(i * 16));
        }
        assert_eq!(last.state, State::Mock);
        let f = last.frame.unwrap();
        assert_eq!(f.tyres[0].temps_c.len(), 3);
        assert_eq!(f.relative.len(), 6);
        assert!(f.relative.windows(2).all(|w| w[0].gap_s >= w[1].gap_s));
    }

    struct Scripted(std::sync::Arc<std::sync::Mutex<(f64, bool)>>);
    impl Source for Scripted {
        fn copy_into(&mut self, buf: &mut [u8]) -> Result<(), String> {
            let (t, broken) = *self.0.lock().unwrap();
            render(buf, t);
            if broken {
                buf.fill(0xFF);
            }
            Ok(())
        }
    }

    #[test]
    fn one_bad_read_is_skipped_and_a_frozen_game_stays_hidden() {
        let script = std::sync::Arc::new(std::sync::Mutex::new((0.0, false)));
        let t0 = Instant::now();
        let ms = |v| t0 + Duration::from_millis(v);
        let mut e = Engine::with_source(Box::new(Scripted(script.clone())), t0);
        for i in 0..12 {
            script.lock().unwrap().0 = i as f64 * 0.016;
            e.tick(ms(i * 16));
        }
        script.lock().unwrap().1 = true;
        assert_eq!(e.tick(ms(200)).state, State::Live, "one torn read must not blank the HUD");
        script.lock().unwrap().1 = false;
        script.lock().unwrap().0 = 1.0;
        assert_eq!(e.tick(ms(216)).state, State::Live);
        // Same clock for more than two seconds: hidden, and stays hidden.
        assert_eq!(e.tick(ms(2500)).state, State::Waiting);
        assert_eq!(e.tick(ms(2600)).state, State::Waiting);
    }

    #[test]
    fn fuel_ignores_partial_and_refuel_laps() {
        let mut f = FuelTracker::default();
        f.observe(1, 50.0, None, false, 100.0); // joined mid-lap
        f.observe(2, 49.0, None, false, 100.0);
        assert_eq!(f.recent, None);
        f.observe(3, 46.0, None, false, 100.0); // used 3.0
        f.observe(3, 80.0, None, false, 100.0); // refuel
        f.observe(4, 78.0, None, false, 100.0);
        f.observe(5, 75.0, None, false, 100.0); // used 3.0
        assert_eq!(f.recent, Some(3.0));
    }
}
