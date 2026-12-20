use crate::decode::{text, Snapshot};
use crate::layout::*;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    id: i32,
    name: String,
    car: String,
    gap: Option<f64>,
    laps_down: i32,
    class: String,
    place: u8,
    pits: i16,
    penalties: i16,
    in_pits: bool,
    last: Option<f64>,
    best: Option<f64>,
    progress: f64,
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
pub struct Race {
    pub session: i32,
    pub track: String,
    pub driver_id: i32,
    pub flag: &'static str,
    pub remaining: Option<f64>,
    pub lap: i32,
    pub pace: Option<f64>,
    pub distance: f64,
    pub length: f64,
    pub elapsed: f64,
    pub planned_laps: Option<f64>,
    pub contacts: Vec<Contact>,
    pub entries: Vec<Entry>,
}

fn pace(value: f64) -> Option<f64> {
    (10.0..3600.0).contains(&value).then_some(value)
}

fn flag(info: &LMUScoringInfo, me: &LMUVehicleScoring) -> &'static str {
    let local = info.sector_flag;
    match info.game_phase {
        1 => "RECON",
        2 => "GRID",
        3 => "FORMATION",
        4 => "START",
        6 => "FULL YELLOW",
        7 => "STOPPED",
        8 => "FINISHED",
        9 => "PAUSED",
        5 if me.under_yellow == 1 || local.iter().any(|&v| (v as i8) > 0) => "LOCAL YELLOW",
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

pub fn read_race(s: &Snapshot, me: &LMUVehicleScoring) -> Race {
    let info = &s.info;
    let length = info.lap_dist;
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
        .map(|(seconds, lap)| (seconds / lap + fraction).ceil() - fraction);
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
            progress: (c.lap_dist / length).rem_euclid(1.0),
            position: (c.in_garage_stall == 0 && c.pos.x.is_finite() && c.pos.z.is_finite()
                && c.pos.x.abs() < 1e6 && c.pos.z.abs() < 1e6)
                .then_some([c.pos.x, c.pos.z]),
            status: c.finish_status,
        });
    }
    entries.sort_by_key(|c| c.place);
    Race {
        session: info.session,
        track: text(&info.track_name),
        driver_id: me.id,
        flag: flag(info, me),
        remaining,
        lap: completed + 1,
        pace,
        distance: me.lap_dist,
        length,
        elapsed,
        planned_laps,
        contacts,
        entries,
    }
}
