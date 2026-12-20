use lmu_telemetry::{
    lap::{Builder, Lap, Source},
    Engine,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU8, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, Emitter, State};

#[derive(Default)]
pub struct Library {
    pub mode: AtomicU8,
    laps: Mutex<Vec<Lap>>,
}
#[tauri::command]
pub fn delta_mode(state: State<'_, Library>, mode: u8) {
    state.mode.store(mode, Ordering::Relaxed)
}
#[tauri::command]
pub fn session_laps(state: State<'_, Library>) -> Vec<Lap> {
    state.laps.lock().unwrap().clone()
}

fn path(track: &str, car: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("Teremety")
        .join("laps");
    std::fs::create_dir_all(&dir).ok()?;
    let hash = track
        .bytes()
        .chain([0])
        .chain(car.bytes())
        .fold(14695981039346656037u64, |a, b| {
            (a ^ b as u64).wrapping_mul(1099511628211)
        });
    Some(dir.join(format!("{hash:016x}.json")))
}
#[derive(Default)]
pub struct Book {
    builder: Builder,
    track: String,
    car: String,
    session: i32,
    elapsed: f64,
    length: f64,
    best: Option<Lap>,
    pb: Option<Lap>,
    previous: Option<(i32, f64, f64, u8)>,
}
impl Book {
    pub fn update(&mut self, app: &AppHandle, lib: &Library, engine: &Engine, visible: bool) {
        let (Some(race), Some(r)) = (&engine.race, engine.lap_reading) else {
            return;
        };
        let Some(driver) = race.entries.iter().find(|c| c.id == race.driver_id) else {
            return;
        };
        if self.track != race.track
            || self.car != driver.car
            || self.session != race.session
            || self.length != race.length
            || race.elapsed + 0.5 < self.elapsed
        {
            *self = Self {
                track: race.track.clone(),
                car: driver.car.clone(),
                length: race.length,
                session: race.session,
                ..Default::default()
            };
            self.pb = path(&self.track, &self.car)
                .and_then(|file| Lap::load(&file).ok())
                .filter(|l| {
                    l.valid
                        && l.track == self.track
                        && l.car == self.car
                        && l.length == self.length
                        && l.source == Source::PersonalBest
                });
            *lib.laps.lock().unwrap() = self.pb.iter().cloned().collect();
            let _ = app.emit_to("launcher", "laps-changed", ());
        }
        self.elapsed = race.elapsed;
        if let Some(mut lap) =
            self.builder
                .push(r, self.length, &self.track, &self.car, &driver.class)
        {
            if lap.valid && self.best.as_ref().is_none_or(|l| lap.total < l.total) {
                lap.source = Source::SessionBest;
                self.best = Some(lap.clone());
                if self.pb.as_ref().is_none_or(|l| lap.total < l.total) {
                    let mut pb = lap.clone();
                    pb.source = Source::PersonalBest;
                    let handle = app.clone();
                    let saved = pb.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        if let Some(file) = path(&saved.track, &saved.car) {
                            if let Err(e) = saved.export(&file) {
                                super::log(&handle, &format!("Personal best: {e}"));
                            }
                        } else {
                            super::log(&handle, "Personal best folder unavailable");
                        }
                    });
                    self.pb = Some(pb);
                }
            }
            let mut laps = lib.laps.lock().unwrap();
            laps.retain(|l| l.source != Source::PersonalBest);
            if lap.source == Source::SessionBest {
                for old in laps.iter_mut().filter(|l| l.source == Source::SessionBest) {
                    old.source = Source::Session
                }
            }
            laps.push(lap);
            if laps.len() > 20 {
                if let Some(i) = laps.iter().position(|l| l.source == Source::Session) {
                    laps.remove(i);
                }
            }
            if let Some(pb) = &self.pb {
                if !laps
                    .iter()
                    .any(|l| l.number == pb.number && l.total == pb.total)
                {
                    laps.insert(0, pb.clone())
                }
            }
            drop(laps);
            let _ = app.emit_to("launcher", "laps-changed", ());
        }
        let mode = lib.mode.load(Ordering::Relaxed);
        if !visible || mode == 0 {
            self.previous = None;
            return;
        }
        let reference = if mode == 2 { &self.pb } else { &self.best };
        let output = reference.as_ref().and_then(|lap| {
            let delta = lap.delta(r.point, self.builder.eligible())?;
            let mut trend = 0.;
            if let Some((n, d, v, m)) = self.previous {
                if n == r.number && m == mode && r.point.distance >= d {
                    trend = delta - v;
                    if r.point.distance > d + 35. {
                        self.previous = None;
                    }
                } else {
                    self.previous = None
                }
            }
            self.previous
                .get_or_insert((r.number, r.point.distance, delta, mode));
            let mut sectors = [None; 3];
            let mut accumulated = 0.;
            for (i, value) in sectors.iter_mut().enumerate() {
                if i + 1 == r.point.sector as usize {
                    *value = Some(delta - accumulated);
                    break;
                }
                let Some(time) = lap.sectors[i] else { break };
                if r.current[i] <= 0. {
                    break;
                }
                let split = r.current[i] - if i == 0 { 0. } else { r.current[0] };
                *value = Some(split - time);
                accumulated += split - time;
            }
            Some((delta, lap.total + delta, sectors, trend))
        });
        if output.is_none() {
            self.previous = None
        }
        let _ = app.emit_to("overlay", "lap-delta", output);
    }
}
