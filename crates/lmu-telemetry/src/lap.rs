//! Distance is metres, time seconds, steering degrees. Every trace ends at the exact line.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Error, ErrorKind},
    path::Path,
};
pub const STEP: f64 = 5.0;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub distance: f64,
    pub lap_time: f64,
    pub speed_kph: f64,
    pub throttle: f64,
    pub brake: f64,
    pub clutch: Option<f64>,
    pub steering: f64,
    pub gear: i32,
    pub abs: bool,
    pub tc: bool,
    pub sector: u8,
    pub track_x: Option<f64>,
    pub track_z: Option<f64>,
}
impl Point {
    fn interpolate(self, b: Self, d: f64) -> Self {
        let w = ((d - self.distance) / (b.distance - self.distance)).clamp(0., 1.);
        let mix = |a: f64, b: f64| a + (b - a) * w;
        let optional = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(x, y)| mix(x, y));
        Self {
            distance: d,
            lap_time: mix(self.lap_time, b.lap_time),
            speed_kph: mix(self.speed_kph, b.speed_kph),
            brake: mix(self.brake, b.brake),
            throttle: mix(self.throttle, b.throttle),
            clutch: optional(self.clutch, b.clutch),
            steering: mix(self.steering, b.steering),
            track_x: optional(self.track_x, b.track_x),
            track_z: optional(self.track_z, b.track_z),
            ..if w < 0.5 { self } else { b }
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Source {
    SessionBest,
    PersonalBest,
    Imported,
    Demo,
    Session,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lap {
    pub version: u8,
    pub track: String,
    pub car: String,
    pub class: String,
    pub length: f64,
    pub number: i32,
    pub total: f64,
    pub sectors: [Option<f64>; 3],
    pub valid: bool,
    pub source: Source,
    pub points: Vec<Point>,
}
impl Lap {
    pub fn validate(&self) -> io::Result<()> {
        let bad = || Error::new(ErrorKind::InvalidData, "Invalid v1 lap or distance grid");
        if self.version != 1
            || self.track.trim().is_empty()
            || self.car.trim().is_empty()
            || self.number < 1
            || !(10.0..=100000.).contains(&self.length)
            || !(0.1..=86400.).contains(&self.total)
            || self.points.len() != (self.length / STEP).ceil() as usize + 1
        {
            return Err(bad());
        }
        for (i, p) in self.points.iter().enumerate() {
            if p.distance != (i as f64 * STEP).min(self.length)
                || !(0.0..=self.total).contains(&p.lap_time)
                || (i > 0 && self.points[i - 1].lap_time >= p.lap_time)
                || !(1..=3).contains(&p.sector)
                || !(0.0..=1000.).contains(&p.speed_kph)
                || !p.steering.is_finite()
                || ![Some(p.brake), Some(p.throttle), p.clutch]
                    .into_iter()
                    .flatten()
                    .all(|v| (0.0..=1.).contains(&v))
                || ![p.track_x, p.track_z]
                    .into_iter()
                    .flatten()
                    .all(f64::is_finite)
            {
                return Err(bad());
            }
        }
        if self.points[0].lap_time != 0. || self.points.last().unwrap().lap_time != self.total {
            return Err(bad());
        }
        let times = self.sectors.iter().flatten();
        if times
            .clone()
            .any(|&t| !(0.0..self.total).contains(&t) || t == 0.)
            || (times.clone().count() == 3 && (times.sum::<f64>() - self.total).abs() > 0.01)
        {
            return Err(bad());
        }
        Ok(())
    }
    pub fn delta(&self, p: Point, eligible: bool) -> Option<f64> {
        if !eligible
            || !self.valid
            || !(0.0..=self.length).contains(&p.distance)
            || !p.lap_time.is_finite()
            || p.lap_time < 0.
        {
            return None;
        }
        let i = (p.distance / STEP).floor() as usize;
        let a = *self.points.get(i)?;
        let reference = self
            .points
            .get(i + 1)
            .map_or(a, |b| a.interpolate(*b, p.distance));
        Some(p.lap_time - reference.lap_time)
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        if fs::metadata(path)?.len() > 16_777_216 {
            return Err(ErrorKind::InvalidData.into());
        }
        let lap: Self = serde_json::from_slice(&fs::read(path)?)?;
        lap.validate()?;
        Ok(lap)
    }
    pub fn export(&self, path: &Path) -> io::Result<()> {
        self.validate()?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, path)
    }
}

#[derive(Clone, Copy)]
pub struct Reading {
    pub point: Point,
    pub number: i32,
    pub invalid: bool,
    pub previous_time: f64,
    pub splits: [f64; 2],
    pub current: [f64; 2],
}
#[derive(Default)]
pub struct Builder {
    last: Option<Reading>,
    points: Vec<Point>,
    invalid: bool,
}
impl Builder {
    pub fn eligible(&self) -> bool {
        self.last.is_some() && !self.invalid
    }
    pub fn push(
        &mut self,
        r: Reading,
        length: f64,
        track: &str,
        car: &str,
        class: &str,
    ) -> Option<Lap> {
        let p = r.point;
        if !(10.0..=100000.).contains(&length)
            || !(0.0..=length).contains(&p.distance)
            || !(0.0..86400.).contains(&p.lap_time)
        {
            self.invalid = true;
            return None;
        }
        let mut completed = None;
        if let Some(old) = self.last {
            let prev = old.point;
            if old.number == r.number {
                self.invalid |= r.invalid;
                if p.distance + 10. < prev.distance || p.lap_time + 0.5 < prev.lap_time {
                    self.invalid = true
                }
                if p.distance <= prev.distance || p.lap_time <= prev.lap_time {
                    return None;
                }
                self.invalid |=
                    p.distance - prev.distance > 100. || p.lap_time - prev.lap_time > 2.;
                self.fill(prev, p, length);
                self.last = Some(r);
                return None;
            }
            if r.number == old.number + 1
                && prev.distance >= length - 100.
                && p.distance < 100.
                && r.previous_time >= prev.lap_time
            {
                let end = Point {
                    distance: length,
                    lap_time: r.previous_time,
                    sector: 3,
                    ..prev
                };
                self.fill(prev, end, length);
                if let Some(last) = self.points.last_mut() {
                    *last = end
                }
                let [a, b] = r.splits;
                let sectors = if a > 0. && b > a && b < r.previous_time {
                    [Some(a), Some(b - a), Some(r.previous_time - b)]
                } else {
                    [None; 3]
                };
                let lap = Lap {
                    version: 1,
                    track: track.into(),
                    car: car.into(),
                    class: class.into(),
                    number: old.number,
                    length,
                    total: r.previous_time,
                    sectors,
                    valid: !self.invalid,
                    source: Source::Session,
                    points: std::mem::take(&mut self.points),
                };
                if lap.validate().is_ok() {
                    completed = Some(lap)
                }
            }
        }
        self.points.clear();
        self.points.reserve((length / STEP).ceil() as usize + 1);
        self.invalid = r.invalid || p.distance > 30. || p.lap_time > 2.;
        let start = Point {
            distance: 0.,
            lap_time: 0.,
            ..p
        };
        self.points.push(start);
        self.fill(start, p, length);
        self.last = Some(r);
        completed
    }
    fn fill(&mut self, a: Point, b: Point, length: f64) {
        while self.points.last().is_some_and(|p| p.distance < length) {
            let d = (self.points.len() as f64 * STEP).min(length);
            if d > b.distance {
                break;
            }
            self.points.push(if d == b.distance {
                b
            } else {
                a.interpolate(b, d)
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn reading(number: i32, d: f64, invalid: bool) -> Reading {
        Reading {
            number,
            invalid,
            point: Point {
                distance: d,
                lap_time: d / 10.,
                sector: 1,
                ..Default::default()
            },
            previous_time: 2.3,
            splits: [0.7, 1.6],
            current: [0.; 2],
        }
    }
    fn lap(bad: bool) -> Lap {
        let mut builder = Builder::default();
        for d in [0., 7., 14., 21.] {
            builder.push(reading(1, d, bad && d == 7.), 23., "Spa", "AMG", "GT3");
        }
        let lap = builder
            .push(reading(2, 0., false), 23., "Spa", "AMG", "GT3")
            .unwrap();
        assert!(builder.eligible());
        lap
    }
    #[test]
    fn grid_and_line() {
        let l = lap(false);
        assert_eq!(l.points.len(), 6);
        assert_eq!(l.points[5].distance, 23.);
        assert!((l.points[2].lap_time - 1.).abs() < 1e-8);
        for (d, t) in [(0., 0.), (7., 0.5), (18., 2.), (23., 2.3)] {
            let p = Point {
                distance: d,
                lap_time: t,
                ..Default::default()
            };
            assert!((l.delta(p, true).unwrap() - (t - d / 10.)).abs() < 1e-8);
        }
    }
    #[test]
    fn invalid_and_out_lap() {
        assert!(!lap(true).valid);
        assert!(lap(false).delta(Point::default(), false).is_none());
        let mut b = Builder::default();
        b.push(reading(1, 50., false), 100., "Spa", "AMG", "GT3");
        assert!(!b.eligible());
    }
    #[test]
    fn pit_flag_on_duplicate_distance_stays_invalid_until_next_lap() {
        let mut builder = Builder::default();
        for (d, pit) in [
            (0., false),
            (7., false),
            (7., true),
            (15., false),
            (22., false),
        ] {
            builder.push(reading(1, d, pit), 23., "Spa", "AMG", "GT3");
        }
        let completed = builder
            .push(reading(2, 1., false), 23., "Spa", "AMG", "GT3")
            .unwrap();
        assert!(!completed.valid);
        assert!(builder.eligible());
        assert!(completed.delta(reading(2, 1., false).point, true).is_none());
    }
    #[test]
    fn files() {
        let path = std::env::temp_dir().join(format!("teremety-{}-test.json", std::process::id()));
        let mut l = lap(false);
        l.export(&path).unwrap();
        assert_eq!(Lap::load(&path).unwrap().points.len(), 6);
        l.version = 2;
        assert!(l.export(&path).is_err());
        l.version = 1;
        l.points[1].distance = 3.;
        assert!(l.validate().is_err());
        fs::write(&path, b"{}").unwrap();
        assert!(Lap::load(&path).is_err());
        fs::remove_file(path).unwrap();
    }
}
