use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub struct Recorder {
    pub active: AtomicBool,
    pub conflict: AtomicBool,
    pub(crate) stop: Mutex<Option<mpsc::Sender<()>>>,
    counts: [AtomicU64; 8],
    pub link: Mutex<String>,
}
impl Recorder {
    pub fn count(&self, i: usize, ok: bool) {
        if ok {
            self.counts[i].fetch_add(1, Relaxed);
        }
    }
    pub fn sent(&self, label: &str, fast: bool, ok: bool) {
        self.count(
            (if fast { 3 } else { 5 }) + usize::from(label == "launcher"),
            ok,
        );
        self.count(7, !ok);
    }
    fn take(&self) -> Value {
        let [copies, failed, stale, inputs, preview, race, recording, errors] =
            self.counts.each_ref().map(|n| n.swap(0, Relaxed));
        json!({"sharedCopies":copies,"readFailures":failed,"staleReads":stale,"inputsHud":inputs,"inputsLauncher":preview,
            "raceHud":race,"raceLauncher":recording,"ipcErrors":errors})
    }
}
#[tauri::command]
pub fn debug_status(state: tauri::State<'_, Recorder>) -> Value {
    json!({"hotkey":!state.conflict.load(Relaxed),"sampling":state.active.load(Relaxed),"worker":state.stop.lock().unwrap().is_some()})
}

#[tauri::command]
pub fn record(app: AppHandle, start: bool, delay: u32, seconds: u32) -> Result<(), String> {
    let rec = app.state::<Recorder>();
    let mut guard = rec.stop.lock().unwrap();
    if start && app.state::<crate::sessions::Sessions>().replay.load(Relaxed) { return Err("Replay active".into()); }
    if !start {
        if let Some(s) = guard.as_ref() {
            let _ = s.send(());
        }
        return Ok(());
    }
    if guard.is_some() {
        return Err("Recorder already running".into());
    }
    if !matches!(seconds, 0 | 30 | 60 | 180) || !matches!(delay, 0 | 5) {
        return Err("Invalid duration".into());
    }
    let (send, stop) = mpsc::channel();
    let handle = app.clone();
    std::thread::Builder::new()
        .name("debug-recorder".into())
        .spawn(move || {
            let rec = handle.state::<Recorder>();
            let result = run(&handle, &rec, delay, seconds, stop);
            rec.active.store(false, Relaxed);
            *rec.stop.lock().unwrap() = None;
            match result {
                Ok(Some(row)) => {
                    let _ = handle.emit_to("overlay", "debug-final", row);
                }
                _ => {
                    let _ = handle.emit("debug-cancel", ());
                }
            }
        })
        .map_err(|e| e.to_string())?;
    *guard = Some(send);
    Ok(())
}
fn run(
    app: &AppHandle,
    rec: &Recorder,
    delay: u32,
    seconds: u32,
    stop: mpsc::Receiver<()>,
) -> tauri::Result<Option<Value>> {
    let second = Duration::from_secs(1);
    for n in (1..=delay).rev() {
        app.emit("debug-countdown", n)?;
        if stop.recv_timeout(second).is_ok() {
            return Ok(None);
        }
    }
    #[cfg(windows)]
    let (mut sampler, env) = (crate::system::Sampler::new(), crate::system::environment());
    #[cfg(not(windows))]
    let env = json!({"os":"N/A (Windows only)"});
    rec.take();
    rec.link.lock().unwrap().clear();
    let start = Instant::now();
    rec.active.store(true, Relaxed);
    app.emit("debug-begin", env)?;
    let mut last = start;
    let mut next = start + second;
    loop {
        let manual = stop
            .recv_timeout(next.saturating_duration_since(Instant::now()))
            .is_ok();
        let now = Instant::now();
        let elapsed = now.duration_since(start).as_secs_f64();
        let done = manual || (seconds != 0 && elapsed >= seconds as f64);
        if done {
            rec.active.store(false, Relaxed)
        }
        let counts = rec.take();
        let ui = crate::ui_state(app);
        let link = if ui.mock {
            "Demo Mode".into()
        } else {
            rec.link.lock().unwrap().clone()
        };
        #[cfg(windows)]
        let system = sampler.sample();
        #[cfg(not(windows))]
        let system = json!({});
        let row = json!({"t":elapsed,"dt":now.duration_since(last).as_secs_f64(),"link":link,"hud":ui.hud,
            "counts":counts,"system":system,"nativeMs":now.elapsed().as_secs_f64()*1000.});
        if done {
            return Ok(Some(row));
        }
        app.emit_to("overlay", "debug-sample", row)?;
        app.emit_to("launcher", "debug-progress", elapsed)?;
        last = now;
        next += second;
        if next <= Instant::now() {
            next = Instant::now() + second
        }
    }
}

fn directory() -> Result<PathBuf, String> {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or("LOCALAPPDATA unavailable")?
        .join("Teremety")
        .join("debug-reports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
#[tauri::command]
pub fn open_reports() -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(directory()?)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn save_report(stem: String, report: String, markdown: String) -> Result<String, String> {
    if !stem.starts_with("teremety-debug-")
        || stem.len() > 120
        || !stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Invalid report name".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dir = directory()?;
        for (ext, body) in [("json", report), ("md", markdown)] {
            let target = dir.join(format!("{stem}.{ext}"));
            let temp = target.with_extension(format!("{ext}.tmp"));
            std::fs::write(&temp, body)
                .and_then(|_| std::fs::rename(&temp, &target))
                .map_err(|e| e.to_string())?;
        }
        Ok(dir.join(stem).display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
