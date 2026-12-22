//! Phase 0 check. Run with LMU on track:
//!   cargo run -p lmu-telemetry --bin lmu-diag
//! Options: --mock | --file <dump> | --dump <path> | --watch

use lmu_telemetry::decode::{self, text, OBJECT_SIZE};
use lmu_telemetry::layout::*;
use lmu_telemetry::mock::MockSource;
use lmu_telemetry::source::{open_live, FileSource, Source};
use lmu_telemetry::verify::{sanity, speed_ms, Probe};
use std::mem::size_of;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
    let watch = args.iter().any(|a| a == "--watch");

    println!("mapping name : {MAPPING_NAME}");
    println!("expected size: {OBJECT_SIZE} bytes");
    println!(
        "struct sizes : wheel {}, telemetry {}, scoring {}, scoringInfo {}",
        size_of::<LMUWheel>(),
        size_of::<LMUVehicleTelemetry>(),
        size_of::<LMUVehicleScoring>(),
        size_of::<LMUScoringInfo>()
    );

    let mut source: Box<dyn Source> = if args.iter().any(|a| a == "--mock") {
        Box::new(MockSource::new())
    } else if let Some(path) = value("--file") {
        Box::new(FileSource(path.into()))
    } else {
        #[cfg(windows)]
        match lmu_telemetry::source::LiveSource::open() {
            Ok(s) => println!("mapped region: {} bytes (page-rounded)", s.region_size),
            Err(e) => println!("mapping      : {e}"),
        }
        match open_live() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("FAIL: {e}");
                std::process::exit(2);
            }
        }
    };

    let mut buf = vec![0; OBJECT_SIZE];
    let mut probe = Probe::default();
    loop {
        let ok = report(source.as_mut(), &mut buf, &mut probe);
        if !watch {
            if let Some(path) = value("--dump") {
                match std::fs::write(path, &buf) {
                    // A dump holds driver names, Steam IDs, server IP and paths.
                    Ok(()) => println!("dump written to {path} (contains names and IDs: keep private)"),
                    Err(e) => eprintln!("dump failed: {e}"),
                }
            }
            std::process::exit(if ok { 0 } else { 1 });
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

fn report(source: &mut dyn Source, buf: &mut [u8], probe: &mut Probe) -> bool {
    if let Err(e) = source.copy_into(buf) {
        println!("FAIL copy: {e}");
        return false;
    }
    let s = match decode::snapshot(buf) {
        Ok(s) => s,
        Err(e) => {
            println!("FAIL decode: {e}");
            return false;
        }
    };
    let (track, len) = (s.info.track_name, s.info.lap_dist);
    println!("\ngame version : {}", s.game_version);
    println!("track        : {:?} ({len:.0} m)", text(&track));
    println!(
        "vehicles     : scoring {}, telemetry {}, player index {}",
        s.cars.len(),
        s.active_vehicles,
        s.player_idx
    );
    let phase=s.info.game_phase;
    let sectors=s.info.sector_flag;
    let yellow=s.info.yellow_flag_state;
    println!("flags        : phase={phase} yellow={yellow} sectors={sectors:?}");
    if let Some(me)=s.cars.iter().find(|c| c.is_player != 0) {
        let (under,flag,count,garage)=(me.under_yellow,me.flag,me.count_lap_flag,me.in_garage_stall);
        println!("player flags : underYellow={under} flag={flag} count={count} garage={garage}");
    }
    let problems = sanity(&s);
    if let Some(p) = s.player {
        let (rpm, max, gear) = (p.engine_rpm, p.engine_max_rpm, p.gear);
        let (fuel, ve, name) = (p.fuel, p.virtual_energy, p.vehicle_name);
        println!("car          : {}", text(&name));
        println!("RPM          : {rpm:.0} / {max:.0}");
        println!("speed        : {:.1} km/h", speed_ms(p.local_vel) * 3.6);
        println!("gear         : {gear}");
        println!("fuel         : {fuel:.2} L, virtual energy {ve:.3}");
        let wheels = p.wheels;
        for (label, w) in ["FL", "FR", "RL", "RR"].iter().zip(wheels) {
            let t = w.temperature;
            let (pr, br, wear, carcass) = (w.pressure, w.brake_temp, w.wear, w.tire_carcass_temperature);
            println!(
                "tyre {label}      : L/C/R {:.1}/{:.1}/{:.1} C, carcass {:.1} C, {pr:.0} kPa, wear {wear:.3}, brake {br:.0} C",
                t[0] - 273.15,
                t[1] - 273.15,
                t[2] - 273.15,
                carcass - 273.15
            );
        }
        probe.update(&p);
        println!("capabilities : {:?}", probe.caps);
    } else {
        println!("player       : no car (get in the car and run again)");
    }
    if problems.is_empty() && s.player.is_some() {
        println!("RESULT       : PASS. Compare RPM, speed and gear with the in-game dash.");
        true
    } else {
        for p in &problems {
            println!("FAILED CHECK : {p}");
        }
        println!("RESULT       : NOT VERIFIED");
        false
    }
}
