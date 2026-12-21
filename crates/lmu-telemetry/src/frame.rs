//! What the UI receives.

use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Waiting,
    Verifying,
    Live,
    Mock,
    Mismatch,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum TyreZones {
    #[default]
    None,
    One,
    Three,
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Caps {
    pub tyre_zones: TyreZones,
    pub brake_temp: bool,
    pub pressure: bool,
    pub wear: bool,
    pub driver_aids: bool,
    pub virtual_energy: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Tyre {
    /// Left, centre, right (car-relative), or one value, or empty.
    pub temps_c: Vec<f64>,
    pub pressure_kpa: Option<f64>,
    pub life_pct: Option<f64>,
    pub brake_c: Option<f64>,
    pub flat: bool,
    pub compound_index: Option<u8>,
    pub compound_type: Option<u8>,
    pub compound_name: Option<String>,
    pub optimal_c: Option<f64>,
    pub inner_c: Option<[f64; 3]>,
    pub carcass_c: Option<f64>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Fuel {
    pub litres: f64,
    pub capacity: f64,
    pub clean_count: u32,
    pub session_burn: Option<f64>,
    pub clean_pace: Option<f64>,
    pub per_lap: Option<f64>,
    pub laps_left: Option<f64>,
    pub energy_pct: Option<f64>,
    pub energy_per_lap_pct: Option<f64>,
    pub energy_laps_left: Option<f64>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Rival {
    pub id: i32,
    pub place: u8,
    pub name: String,
    pub class: String,
    /// Positive: ahead on track. Negative: behind.
    pub gap_s: f64,
    /// +1: a lap or more ahead of you in the race. -1: behind.
    pub lap_delta: i8,
    pub in_pits: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub speed_kmh: f64,
    pub gear: i32,
    pub rpm: f64,
    pub max_rpm: f64,
    pub throttle: f64,
    pub brake: f64,
    pub clutch: Option<f64>,
    /// -1 (full left) to 1 (full right).
    pub steering: f64,
    pub steering_deg: f64,
    pub abs_active: bool,
    pub tc_active: bool,
    pub limiter: bool,
    pub delta: Option<f64>,
    pub tyres: Vec<Tyre>,
    pub fuel: Fuel,
    pub relative: Vec<Rival>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Message {
    pub state: State,
    pub detail: String,
    pub caps: Caps,
    pub frame: Option<Frame>,
}
