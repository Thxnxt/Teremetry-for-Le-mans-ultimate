//! Tauri shell: overlay window, tray, hotkeys, and the telemetry thread.

mod recorder;
mod sessions;
mod laps;
#[cfg(windows)]
mod system;

use lmu_telemetry::{Engine, State as Link};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const WINDOW: &str = "overlay";
const PERIOD: Duration = Duration::from_micros(16_667); // 60 Hz

#[derive(Default)]
struct Flags {
    edit: AtomicBool,
    mock: AtomicBool,
    hud: AtomicBool,
    panel_hidden: AtomicBool,
    hud_rate: AtomicU8,
    panel_rate: AtomicU8,
    conflicts: AtomicU8,
    duplicate: AtomicBool,
    track: std::sync::Mutex<String>,
}

#[derive(serde::Serialize, Clone, Copy)]
struct UiState {
    edit: bool,
    mock: bool,
    hud: bool,
    panel_hidden: bool,
    updates_enabled: bool,
    conflicts: u8,
    duplicate: bool,
}

fn ui_state(app: &AppHandle) -> UiState {
    let f = app.state::<Flags>();
    UiState {
        edit: f.edit.load(Ordering::Relaxed),
        mock: f.mock.load(Ordering::Relaxed),
        hud: f.hud.load(Ordering::Relaxed),
        panel_hidden: f.panel_hidden.load(Ordering::Relaxed),
        conflicts: f.conflicts.load(Ordering::Relaxed),
        duplicate: f.duplicate.load(Ordering::Relaxed),
        updates_enabled: app.config().plugins.0.contains_key("updater"),
    }
}

fn apply_edit(app: &AppHandle, edit: bool) -> tauri::Result<()> {
    if edit {
        if let Some(panel) = app.get_webview_window("launcher") {
            panel.hide()?;
        }
    }
    if let Some(w) = app.get_webview_window(WINDOW) {
        // Click-through is off only while editing.
        w.set_ignore_cursor_events(!edit)?;
        if edit {
            w.show()?;
            set_hud(app,true);
            app.state::<Flags>().panel_hidden.store(true, Ordering::Relaxed);
            w.set_focus()?;
        }
    }
    app.state::<Flags>().edit.store(edit, Ordering::Relaxed);
    app.emit("ui-state", ui_state(app))
}

fn apply_mock(app: &AppHandle, mock: bool) -> tauri::Result<()> {
    if app.state::<sessions::Sessions>().busy(){return Ok(())}
    if app.state::<Flags>().mock.swap(mock, Ordering::Relaxed)!=mock {
        log(app,if mock {"demo mode on"} else {"demo mode off"});
    }
    app.emit("ui-state", ui_state(app))
}

fn switch_panel(app: &AppHandle, panel_visible: bool) -> tauri::Result<()> {
    apply_edit(app, false)?;
    if let (Some(panel), Some(hud)) = (app.get_webview_window("launcher"), app.get_webview_window(WINDOW)) {
        if panel_visible {
            hud.hide()?;
            panel.show()?;
            panel.unminimize()?;
            panel.set_focus()?;
        } else {
            panel.hide()?;
            hud.show()?;
        }
    }
    let flags = app.state::<Flags>();
    set_hud(app,!panel_visible);
    flags.panel_hidden.store(!panel_visible, Ordering::Relaxed);
    app.emit("ui-state", ui_state(app))
}

#[tauri::command]
fn input_rate(window: tauri::WebviewWindow, rate: u8) {
    let flags = window.state::<Flags>();
    let target = if window.label() == WINDOW { &flags.hud_rate } else { &flags.panel_rate };
    target.store(match rate { 30 | 60 => rate, _ => 0 }, Ordering::Relaxed);
}

#[tauri::command]
fn show_launcher(app: AppHandle, visible: bool) -> Result<(), String> {
    switch_panel(&app, visible).map_err(|e| e.to_string())
}

#[tauri::command]
fn can_auto_update() -> bool {
    #[cfg(windows)]
    { lmu_telemetry::source::mapping_absent() }
    #[cfg(not(windows))]
    { false }
}

#[tauri::command]
fn get_ui_state(app: AppHandle) -> UiState {
    ui_state(&app)
}

#[tauri::command]
fn set_edit_mode(app: AppHandle, edit: bool) -> Result<(), String> {
    apply_edit(&app, edit).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_mock(app: AppHandle, mock: bool) -> Result<(), String> {
    apply_mock(&app, mock).map_err(|e| e.to_string())
}

#[tauri::command]
async fn export_csv(app: AppHandle, rows: Vec<[f64; 11]>) -> Result<String, String> {
    if rows.is_empty() || rows.len() > 18_000 || rows.iter().flatten().any(|n| !n.is_finite()) {
        return Err("Invalid telemetry samples".into());
    }
    let dir = app.path().document_dir().map_err(|e| e.to_string())?.join("Teremety");
    tauri::async_runtime::spawn_blocking(move || -> std::io::Result<String> {
        std::fs::create_dir_all(&dir)?;
        let stamp = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_millis();
        let path = dir.join(format!("telemetry-{stamp}.csv"));
        let mut csv = String::from("session_s,lap,distance_m,speed_kmh,gear,rpm,throttle,brake,steering,fuel_l,demo\n");
        for row in rows {
            csv.push_str(&row.map(|n| n.to_string()).join(","));
            csv.push('\n');
        }
        let mut file = std::fs::File::create_new(&path)?;
        if let Err(error) = file.write_all(csv.as_bytes()).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(error);
        }
        Ok(path.display().to_string())
    }).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

fn set_hud(app:&AppHandle,visible:bool){
    if app.state::<Flags>().hud.swap(visible, Ordering::Relaxed)!=visible {
        log(app,if visible {"HUD shown"} else {"HUD hidden"});
    }
}

// The OS releases the lock on process exit, including crashes.
fn instance_lock(app:&AppHandle)->std::io::Result<std::fs::File>{
    let dir=app.path().local_data_dir().map_err(std::io::Error::other)?.join("Teremety");
    std::fs::create_dir_all(&dir)?;
    let file=std::fs::OpenOptions::new().create(true).truncate(false).write(true).read(true)
        .open(dir.join("instance.lock"))?;
    file.try_lock()?;
    Ok(file)
}

fn log(app: &AppHandle, line: &str) {
    let Ok(root) = app.path().local_data_dir() else { return };
    let dir=root.join("Teremety").join("logs");
    let flags=app.state::<Flags>();
    let track=flags.track.lock().unwrap_or_else(|e|e.into_inner());
    let track=if flags.mock.load(Ordering::Relaxed) {"Monza (Demo)"} else if track.is_empty() {"N/A"} else {track.as_str()};
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("teremety.log")) {
        let ms = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis());
        let _ = writeln!(f, "utc_ms={ms} pid={} track={track:?} {}",std::process::id(),line.replace(['\r','\n']," "));
    }
}

fn telemetry_loop(app: AppHandle) {
    let mut engine = Engine::new(false);
    let library = app.state::<laps::Library>();
    let mut book = laps::Book::default();
    let mut shown = None;
    let mut logged = None;
    let mut last_track=String::new();
    let flags = app.state::<Flags>();
    let rec = app.state::<recorder::Recorder>();
    let sessions=app.state::<sessions::Sessions>();
    let mut tick = 0u32;
    let mut deadline = Instant::now();
    loop {
        let started = Instant::now();
        if sessions.replay.load(Ordering::Relaxed) {
            if shown.take().is_some() {book=laps::Book::default();engine=Engine::new(false);}
            deadline=Instant::now();
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let mock = flags.mock.load(Ordering::Relaxed);
        engine.set_mock(mock);
        // The webviews synthesize Monza locally. No shared-memory polling in demo.
        if mock {
            if sessions.rate.load(Ordering::Relaxed)>0 {let _=app.emit_to("launcher","demo-capture",());}
            if shown.is_some() {
                book = laps::Book::default();
            }
            shown = None;
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let hud = flags.hud.load(Ordering::Relaxed);
        let panel = !flags.panel_hidden.load(Ordering::Relaxed);
        let a = if hud { flags.hud_rate.load(Ordering::Relaxed) } else { 0 };
        let b = sessions.rate.load(Ordering::Relaxed).max(if panel { flags.panel_rate.load(Ordering::Relaxed) } else { 0 });
        let delta = hud && library.mode.load(Ordering::Relaxed) != 0;
        let stride = match a.max(b).max(if delta {30} else {0}) { 60 => 1, 30 => 2, _ => 6 };
        let msg = engine.tick(started);
        if tick % 2 == 0 && !sessions.replay.load(Ordering::Relaxed) {
            book.update(&app, &library, &engine, hud);
        }
        let recording = rec.active.load(Ordering::Relaxed);
        if recording {
            let mut link = rec.link.lock().unwrap();
            let name = match msg.state { Link::Live => "Live", Link::Verifying => "Verifying", Link::Mismatch => "Mismatch", _ => "Waiting" };
            if link.as_str() != name { *link = name.into(); }
            let reads = engine.read_stats;
            rec.count(0, reads.copied);
            rec.count(1, reads.failed);
            rec.count(2, reads.stale);
        }

        if let Some(r)=engine.race.as_ref().filter(|_|msg.state==Link::Live) {
            if r.track!=last_track {
                last_track.clone_from(&r.track);
                flags.track.lock().unwrap_or_else(|e|e.into_inner()).clone_from(&last_track);
            }
        }
        let state=match msg.state {
            Link::Waiting if msg.detail.contains("not found")=>"not found",
            Link::Live=>"live", Link::Mismatch=>"mismatch", Link::Verifying=>"verifying", _=>"waiting"
        };
        if logged!=Some(state) {
            log(&app,&format!("LMU_Data {state}"));
            logged=Some(state);
            if state!="live" {
                last_track.clear();
                flags.track.lock().unwrap_or_else(|e|e.into_inner()).clear();
            }
        }
        let key = (msg.state, msg.caps, (msg.state != Link::Live).then(|| msg.detail.clone()));
        let changed = shown.as_ref() != Some(&key);
        if changed {
            // UI details may fluctuate even if the connection state is unchanged.
            shown = Some(key);
        }
        if let Some(f) = &msg.frame {
            let inputs = (f.speed_kmh, f.gear, f.throttle, f.brake, f.clutch,
                          f.steering_deg, f.abs_active, f.tc_active);
            for (label, rate) in [(WINDOW, a), ("launcher", b)] {
                if rate == 60 || (rate == 30 && tick % 2 == 0) {
                    let ok = if label=="launcher" && sessions.rate.load(Ordering::Relaxed)>0 {
                        let timing=engine.lap_reading.map(|r|(r.point.distance,r.number,r.point.lap_time,r.point.sector));
                        app.emit_to(label,"launcher-inputs",(inputs.0,inputs.1,inputs.2,inputs.3,inputs.4,inputs.5,inputs.6,inputs.7,timing)).is_ok()
                    }else{app.emit_to(label, if label=="launcher" {"launcher-inputs"} else {"hud-inputs"}, inputs).is_ok()};
                    if recording { rec.sent(label, true, ok); }
                }
            }
        }
        // The launcher also records laps while hidden.
        if changed || tick % 6 < stride && (msg.frame.is_some() || tick % 30 < stride) {
            for label in ["launcher", WINDOW] {
                if label == WINDOW && !hud { continue; }
                let telemetry = app.emit_to(label, "telemetry", &msg);
                let ok = app.emit_to(label, "race", &engine.race).is_ok();
                if recording {
                    rec.sent(label, false, ok);
                    rec.count(7, telemetry.is_err());
                }
            }
        }
        tick = ((tick / stride + 1) * stride) % 30;
        let period = PERIOD * stride;
        deadline += period;
        if deadline <= Instant::now() { deadline = Instant::now() + period; }
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
    }
}

pub fn run() {
    let panel_key = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyT);
    let session_key = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyR);
    let debug_key = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyD);
    let edit_key = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyE);
    let hide_key = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyH);

    tauri::Builder::default()
        .manage(recorder::Recorder::default())
        .manage(Flags::default())
        .manage(sessions::Sessions::default())
        .manage(laps::Library::default())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, key, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if key == &panel_key {
                        let _ = switch_panel(app,true);
                        return;
                    }
                    if app.state::<sessions::Sessions>().replay.load(Ordering::Relaxed){return;}
                    if key == &session_key {
                        let _ = app.emit_to("launcher","session-toggle",());
                        return;
                    }
                    if key == &debug_key {
                        let _ = app.emit_to("launcher", "debug-toggle", ());
                    } else if key == &edit_key {
                        let _ = apply_edit(app, !ui_state(app).edit);
                    } else if key == &hide_key {
                        if let Some(w) = app.get_webview_window(WINDOW) {
                            let show = !w.is_visible().unwrap_or(true);
                            if (if show { w.show() } else { w.hide() }).is_ok() {
                                set_hud(app,show);
                                let _ = app.emit("ui-state", ui_state(app));
                            }
                        }
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![sessions::sessions, laps::session_laps, laps::delta_mode, recorder::record, recorder::debug_status, recorder::save_report, recorder::open_reports, input_rate, get_ui_state, set_edit_mode, set_mock, can_auto_update, export_csv, show_launcher])
        .setup(move |app| {
            if app.config().plugins.0.contains_key("updater") {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            let window = app.get_webview_window(WINDOW).ok_or("overlay window missing")?;
            if let Some(monitor) = window.primary_monitor()? {
                let (p, s) = (monitor.position(), monitor.size());
                window.set_position(PhysicalPosition::new(p.x, p.y))?;
                window.set_size(PhysicalSize::new(s.width, s.height))?;
            }
            window.set_ignore_cursor_events(true)?;
            let panel = app.get_webview_window("launcher").ok_or("launcher missing")?;
            let handle = app.handle().clone();
            panel.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = switch_panel(&handle, false);
                }
            });

            // Another program may own a hotkey. The tray still works, so carry on.
            match instance_lock(app.handle()) {
                Ok(file)=>{app.manage(file);}
                Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>{
                    app.state::<Flags>().duplicate.store(true,Ordering::Relaxed);
                    log(app.handle(),"another instance active");
                }
                Err(e)=>log(app.handle(),&format!("instance check unavailable: {}",e.kind())),
            }
            for (key,name,bit) in [(edit_key,"E",1),(hide_key,"H",2),(debug_key,"D",4),(panel_key,"T",8),(session_key,"R",16)] {
                if let Err(e) = app.global_shortcut().register(key) {
                    if key == debug_key { app.state::<recorder::Recorder>().conflict.store(true, Ordering::Relaxed); }
                    app.state::<Flags>().conflicts.fetch_or(bit,Ordering::Relaxed);
                    log(app.handle(), &format!("hotkey Ctrl+Shift+{name} failed: {e}"));
                }else{
                    log(app.handle(), &format!("hotkey Ctrl+Shift+{name} registered"));
                }
            }
            app.emit("ui-state",ui_state(app.handle()))?;

            let edit = MenuItem::with_id(app, "edit", "Edit mode (Ctrl+Shift+E)", true, None::<&str>)?;
            let mock = MenuItem::with_id(app, "mock", "Demo data on/off", true, None::<&str>)?;
            let reset = MenuItem::with_id(app, "reset", "Reset layout", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let open = MenuItem::with_id(app, "open", "Open Teremety (Ctrl+Shift+T)", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &edit, &mock, &reset, &quit])?;
            if ui_state(app.handle()).updates_enabled {
                let updates = MenuItem::with_id(app, "updates", "App updates", true, None::<&str>)?;
                menu.insert(&updates, 1)?;
            }
            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Teremety")
                .on_menu_event(|app, event| {
                    if app.state::<sessions::Sessions>().replay.load(Ordering::Relaxed) && event.id().as_ref()=="edit"{return;}
                    let now = ui_state(app);
                    let _ = match event.id().as_ref() {
                        "edit" => apply_edit(app, !now.edit),
                        "open" => switch_panel(app, true),
                        "updates" => switch_panel(app, true).and_then(|_| app.emit_to("launcher", "check-updates", ())),
                        "mock" => apply_mock(app, !now.mock),
                        "reset" => app.emit_to(WINDOW, "reset-layout", ()),
                        "quit" => {
                            app.state::<sessions::Sessions>().shutdown();
                            app.exit(0);
                            Ok(())
                        }
                        _ => Ok(()),
                    };
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            let handle = app.handle().clone();
            std::thread::Builder::new().name("telemetry".into()).spawn(move || telemetry_loop(handle))?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Teremety")
        .run(|app,event|{
            if matches!(event,tauri::RunEvent::ExitRequested{..}|tauri::RunEvent::Exit) {
                app.state::<sessions::Sessions>().shutdown();
            }
        });
}
