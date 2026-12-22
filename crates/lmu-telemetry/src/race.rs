use crate::decode::{text, Snapshot};
use crate::layout::*;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: i32,
    name: String,
    pub car: String,
    gap: Option<f64>,
    laps_down: i32,
    pub class: String,
    place: u8,
    pits: i16,
    penalties: i16,
    in_pits: bool,
    last: Option<f64>,
    best: Option<f64>,
    completed_laps: i32,
    progress: Option<f64>,
    position: Option<[f64; 2]>,
    status: i8,
}

#[derive(Clone, Debug, Serialize)]
pub struct Contact {
    pub right: f64,
    pub ahead: f64,
    pub angle: f64,
    pub class: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RawFlags {
    game_phase: u8,
    yellow_flag_state: u8,
    sector_flag: [u8; 3],
    under_yellow: u8,
    vehicle_flag: u8,
    count_lap_flag: u8,
    lap_invalidated: Option<u8>,
    in_garage_stall: u8,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Race {
    pub raw_flags: RawFlags,
    pub session: i32,
    pub track: String,
    pub driver_id: i32,
    pub flag: &'static str,
    pub remaining: Option<f64>,
    pub lap: i32,
    pub invalid: bool,
    pub sector: u8,
    pub lap_time: f64,
    pub pace: Option<f64>,
    pub leader_laps: Option<i32>,
    pub leader_lap_dist: Option<f64>,
    pub leader_pace: Option<f64>,
    pub distance: f64,
    pub length: f64,
    pub elapsed: f64,
    pub max_laps: Option<i32>,
    pub planned_laps: Option<f64>,
    pub contacts: Vec<Contact>,
    pub entries: Vec<Entry>,
}

fn pace(value: f64) -> Option<f64> {
    (10.0..3600.0).contains(&value).then_some(value)
}

pub(crate) fn flag(info: &LMUScoringInfo, me: &LMUVehicleScoring) -> &'static str {
    // Sector codes are not booleans. Preserve the raw bytes for diagnostics.
    // Only an explicit per-car warning or a full-course phase identifies yellow.
    match info.game_phase {
        1 => "RECON",
        2 => "GRID",
        3 => "FORMATION",
        4 => "START",
        6 => "FULL YELLOW",
        7 => "STOPPED",
        8 => "FINISHED",
        9 => "PAUSED",
        5 if me.under_yellow == 1 => "LOCAL YELLOW",
        5 if me.flag == 6 => "BLUE",
        5 => "GREEN",
        _ => "WAITING",
    }
}

// The SDK stores local-to-world rows. Project onto the car's right and rear axes.
fn contact(me: &LMUVehicleScoring, other: &LMUVehicleScoring) -> Option<Contact> {
    if me.in_pits != 0
        || other.in_pits != 0
        || other.in_garage_stall != 0
        || other.finish_status >= 2
    {
        return None;
    }
    let dx = other.pos.x - me.pos.x;
    let dy = other.pos.y - me.pos.y;
    let dz = other.pos.z - me.pos.z;
    let distance = dx * dx + dy * dy + dz * dz;
    if !(0.01..=2500.0).contains(&distance) {
        return None;
    }
    let [x, y, z] = me.ori;
    let vertical = dx * x.y + dy * y.y + dz * z.y;
    let right = dx * x.x + dy * y.x + dz * z.x;
    let ahead = -(dx * x.z + dy * y.z + dz * z.z);
    if !vertical.is_finite()
        || vertical.abs() > 3.0
        || !(0.01..=2500.1).contains(&(right * right + ahead * ahead))
    {
        return None;
    }
    let [ox, oy, oz] = other.ori;
    let angle =
        (-(ox.z * x.x + oy.z * y.x + oz.z * z.x)).atan2(ox.z * x.z + oy.z * y.z + oz.z * z.z);
    Some(Contact {
        right,
        ahead,
        angle: if angle.is_finite() { angle } else { 0.0 },
        class: text(&other.vehicle_class),
    })
}

// Latch short cautions and pit visits between scoring updates. Never credit
// a partial lap after connecting, changing leaders or losing a scoring packet.
#[derive(Default)]
pub struct LeaderHistory {
    previous: Option<(i32, i16)>,
    dirty: bool,
    recent: [f64; 3],
    count: usize,
}

impl LeaderHistory {
    fn observe(&mut self, s: &Snapshot, car: &LMUVehicleScoring) -> Option<f64> {
        let (id, laps) = (car.id, car.total_laps);
        let bad = !matches!(flag(&s.info, car), "GREEN" | "BLUE")
            || car.count_lap_flag != 2 || car.in_pits != 0 || car.in_garage_stall != 0;
        match self.previous {
            Some((old, n)) if old == id && n == laps => self.dirty |= bad,
            Some((old, n)) if old == id && n.checked_add(1) == Some(laps) => {
                if laps > 1 && !self.dirty && !bad {
                    if let Some(t) = pace(car.last_lap_time) {
                        self.recent.rotate_right(1);
                        self.recent[0] = t;
                        self.count = (self.count + 1).min(3);
                    }
                }
                self.dirty = bad;
            }
            _ => { self.count = 0; self.dirty = true; }
        }
        self.previous = Some((id, laps));
        if bad || self.count < 2 { return None; }
        let mut times = self.recent;
        times[..self.count].sort_by(f64::total_cmp);
        match self.count {
            2 if times[1] <= times[0] * 1.15 => Some((times[0] + times[1]) / 2.0),
            3 if times[1] <= times[0] * 1.15 || times[2] <= times[1] * 1.15 => Some(times[1]),
            _ => None,
        }
    }

    pub fn read(&mut self, s: &Snapshot, me: &LMUVehicleScoring) -> Race {
        let leader = s.cars.iter().find(|c| c.place == 1 && c.finish_status < 2 && c.total_laps >= 0);
        if leader.is_none() { *self = Self::default(); }
        let clean = leader.and_then(|c| self.observe(s, c));
        build_race(s, me, leader, clean)
    }
}

#[cfg(test)]
pub fn read_race(s: &Snapshot, me: &LMUVehicleScoring) -> Race {
    LeaderHistory::default().read(s, me)
}

fn build_race(s: &Snapshot, me: &LMUVehicleScoring, leader: Option<&LMUVehicleScoring>, leader_pace: Option<f64>) -> Race {
    let info = &s.info;
    let length = info.lap_dist;
    let leader_laps = leader.map(|c| i32::from(c.total_laps));
    let leader_lap_dist = leader.map(|c| c.lap_dist)
        .filter(|&d| length.is_finite() && d >= 0.0 && d < length);
    let elapsed = info.current_et;
    let remaining = f64::from(info.session_time_remaining);
    let remaining = if remaining > 0.0 || info.game_phase == 8 {
        remaining
    } else {
        info.end_et - elapsed
    };
    let remaining = (0.0..=604800.0).contains(&remaining).then_some(remaining);
    let pace = pace(me.estimated_lap_time)
        .or_else(|| pace(me.last_lap_time))
        .or_else(|| pace(me.best_lap_time));
    let completed = i32::from(me.total_laps).max(0);
    let fraction = (me.lap_dist / length).clamp(0.0, 1.0);
    let limit = info.max_laps;
    let by_laps = (1..10000)
        .contains(&limit)
        .then(|| (f64::from(limit - completed) - fraction).max(0.0));
    let by_time = remaining
        .zip(pace)
        .filter(|(seconds, _)| *seconds > 0.0)
        .map(|(seconds, lap)| {
            let horizon = match (leader_laps, leader_lap_dist, leader_pace) {
                (Some(n), Some(d), Some(t)) => {
                    let at = f64::from(n) + d / length;
                    ((at + seconds / t - 1e-8).ceil() - at) * t
                }
                _ => seconds,
            };
            (horizon / lap + fraction - 1e-8).ceil() - fraction
        });
    let planned_laps = match (by_laps, by_time) {
        _ if !(10..=13).contains(&info.session)
            || info.game_phase != 5
            || !fraction.is_finite() =>
        {
            None
        }
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    let mut contacts = Vec::new();
    let mut entries = Vec::new();
    for c in &s.cars {
        if c.id != me.id {
            if let Some(car) = contact(me, c) {
                contacts.push(car);
            }
        }
        if c.place == 0 {
            continue;
        }
        entries.push(Entry {
            id: c.id,
            name: text(&c.driver_name),
            car: text(&c.vehicle_name),
            gap: (c.time_behind_leader >= 0.0 && c.time_behind_leader.is_finite()).then_some(c.time_behind_leader),
            laps_down: c.laps_behind_leader,
            class: text(&c.vehicle_class),
            place: c.place,
            pits: c.num_pitstops,
            penalties: c.num_penalties,
            in_pits: c.in_pits != 0,
            last: self::pace(c.last_lap_time),
            best: self::pace(c.best_lap_time),
            completed_laps: i32::from(c.total_laps),
            progress: (length.is_finite() && length > 0.0 && c.lap_dist.is_finite())
                .then(|| (c.lap_dist / length).rem_euclid(1.0)),
            position: (c.in_garage_stall == 0 && c.pos.x.is_finite() && c.pos.z.is_finite()
                && c.pos.x.abs() < 1e6 && c.pos.z.abs() < 1e6)
                .then_some([c.pos.x, c.pos.z]),
            status: c.finish_status,
        });
    }
    entries.sort_by_key(|c| c.place);
    Race {
        raw_flags: RawFlags {
            game_phase: info.game_phase,
            yellow_flag_state: info.yellow_flag_state,
            sector_flag: info.sector_flag,
            under_yellow: me.under_yellow,
            vehicle_flag: me.flag,
            count_lap_flag: me.count_lap_flag,
            lap_invalidated: s.player.map(|p| p.lap_invalidated),
            in_garage_stall: me.in_garage_stall,
        },
        session: info.session,
        track: text(&info.track_name),
        driver_id: me.id,
        flag: flag(info, me),
        remaining,
        lap: completed + 1,
        invalid: me.count_lap_flag != 2 || s.player.is_some_and(|p| p.lap_invalidated != 0),
        sector: match me.sector {1=>1,2=>2,_=>3},
        lap_time: elapsed - me.lap_start_et,
        pace,
        leader_laps,
        leader_lap_dist,
        leader_pace,
        distance: me.lap_dist,
        length,
        elapsed,
        max_laps: by_laps.map(|_| limit),
        planned_laps,
        contacts,
        entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn grid() -> Snapshot {
        let mut buf = vec![0; crate::decode::OBJECT_SIZE];
        crate::mock::render(&mut buf, 12.0);
        let mut s = crate::decode::snapshot(&buf).unwrap();
        s.info.lap_dist = 5000.0;
        s.info.session_time_remaining = 80.0;
        s.info.max_laps = i32::MAX;
        s.cars[11].place = 12;
        s.cars[0].place = 1; // Hypercar, player is car 1 (LMGT3).
        s.cars[0].lap_dist = 2500.0;
        s.cars[0].count_lap_flag = 2;
        s.cars[0].last_lap_time = 90.0;
        s.cars[1].estimated_lap_time = 110.0;
        s.cars[1].total_laps = 8;
        s.cars[1].lap_dist = 500.0;
        s
    }
    #[test]
    fn overall_leader_sets_timed_horizon_only_after_clean_laps() {
        let mut s = grid();
        let me = s.cars[1];
        let mut h = LeaderHistory::default();
        for n in 10..=13 {
            s.cars[0].total_laps = n;
            let r = h.read(&s, &me);
            assert_eq!(r.leader_laps, Some(i32::from(n)));
            assert_eq!(r.leader_lap_dist, Some(2500.0));
            if n < 13 {
                assert_eq!(r.leader_pace, None);
                assert_eq!(r.planned_laps, Some(0.9));
            } else {
                assert_eq!(r.leader_pace, Some(90.0));
                assert_eq!(r.planned_laps, Some(1.9));
            }
        }
        s.cars[0].in_pits = 1;
        assert_eq!(h.read(&s,&me).leader_pace, None);
        s.cars[0].in_pits = 0;
        s.cars[0].id = 42;
        assert_eq!(h.read(&s,&me).leader_pace, None);
        s.cars[0].place = 0;
        assert_eq!(h.read(&s,&me).leader_laps, None);
    }

    #[test]
    fn wrapped_progress_survives_lapped_gap_reset() {
        let mut s = grid();
        s.cars[1].lap_dist = 4990.0;
        s.cars[1].laps_behind_leader = 3;
        s.cars[1].time_behind_leader = f64::NAN;
        let r = read_race(&s,&s.cars[1]);
        let c = r.entries.iter().find(|e| e.id == 1).unwrap();
        assert_eq!(c.progress, Some(0.998));
        assert_eq!(c.gap, None);
        assert_eq!(c.laps_down, 3);
        s.cars[1].lap_dist = 5010.0;
        s.cars[1].total_laps = 9;
        s.cars[1].time_behind_leader = 0.0;
        let r = read_race(&s,&s.cars[1]);
        let c = r.entries.iter().find(|e| e.id == 1).unwrap();
        assert!((c.progress.unwrap()-0.002).abs() < 1e-9);
        assert_eq!(c.completed_laps, 9);
    }
}
