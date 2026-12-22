use lmu_telemetry::session::{self, Index, LIMIT};
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{sync_channel, SyncSender},
        Mutex,
    },
    thread::JoinHandle,
};
use tauri::{AppHandle, Emitter, Manager};
type Writer = (SyncSender<Value>, JoinHandle<Result<(), String>>);
#[derive(Default)]
pub struct Sessions {
    closing: AtomicBool,
    pub rate: std::sync::atomic::AtomicU8,
    pub replay: AtomicBool,
    writer: Mutex<Option<Writer>>,
    reader: Mutex<Option<(String, File, Index)>>,
    upload: Mutex<Option<(PathBuf, File)>>,
}
impl Sessions {
    fn finish(&self) -> io::Result<()> {
        let mut guard = self.writer.lock().unwrap();
        self.rate.store(0, Relaxed);
        if let Some((tx, worker)) = guard.take() {
            drop(tx);
            worker
                .join()
                .map_err(|_| io::Error::other("Worker stopped"))?
                .map_err(io::Error::other)?;
        }
        Ok(())
    }
    pub fn shutdown(&self) {
        self.closing.store(true, Relaxed);
        if let Err(e) = self.finish() {
            eprintln!("Session shutdown failed: {e}")
        }
    }
    pub fn busy(&self) -> bool {
        self.writer.lock().unwrap().is_some() || self.replay.load(Relaxed)
    }
}
fn space(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut free = 0;
        if unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        if free < 512 * 1024 * 1024 {
            return Err(io::Error::other(
                "Recording stopped · less than 512 MiB free",
            ));
        }
    }
    Ok(())
}
fn path(dir: &Path, id: &str) -> io::Result<PathBuf> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(io::Error::other("Invalid session ID"));
    }
    let p = dir.join(format!("{id}.trm"));
    if p.is_symlink() {
        return Err(io::Error::other("Session link rejected"));
    }
    Ok(p)
}
fn write_loop(
    dir: PathBuf,
    mut file: File,
    rx: std::sync::mpsc::Receiver<Value>,
    mut auto: Option<session::AutoClose>,
) -> io::Result<bool> {
    let mut size = file.metadata()?.len();
    let epoch = std::time::Instant::now();
    let now = || epoch.elapsed().as_millis() as u64;
    let mut expired = false;
    loop {
        let wait = auto.as_ref().map_or(60_000, |g| g.remaining(now()));
        let batch = match rx.recv_timeout(std::time::Duration::from_millis(wait)) {
            Ok(data) => data,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => {
                if auto.is_some() {
                    expired = true;
                    break;
                }
                continue;
            }
        };
        if let Some(gate) = auto.as_mut() {
            let key = batch["sessionKey"]
                .as_str()
                .filter(|_| batch["index"]["state"] == "live");
            if gate.observe(now(), key, batch["race"]["elapsed"].as_f64()) {
                expired = true;
                break;
            }
        }
        for row in batch
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(&batch))
        {
            let bytes = session::block(&row)?;
            size += bytes.len() as u64;
            if size > LIMIT {
                return Err(io::Error::other("Recording stopped · 250 MB limit"));
            }
            space(&dir)?;
            file.write_all(&bytes)?;
        }
        file.sync_data()?;
    }
    file.sync_all()?;
    Ok(expired)
}
fn handle(app: AppHandle, op: String, id: String, data: Value) -> Result<Value, String> {
    let s = app.state::<Sessions>();
    let execute = || -> io::Result<Value> {
        let dir = app
            .path()
            .local_data_dir()
            .map_err(io::Error::other)?
            .join("Teremety")
            .join("sessions");
        fs::create_dir_all(&dir)?;
        let new_id = || {
            std::time::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_nanos()
                .to_string()
        };
        let err = io::Error::other;
        match op.as_str() {
            "start" => {
                let mut guard = s.writer.lock().unwrap();
                if s.closing.load(Relaxed) || guard.is_some() || s.replay.load(Relaxed) {
                    return Err(err("Already recording or replaying"));
                }
                space(&dir)?;
                let name = new_id();
                let mut f = File::create_new(path(&dir, &name)?)?;
                session::header(&mut f, &data)?;
                let (tx, rx) = sync_channel(32);
                let a = app.clone();
                let auto = data["autoKey"]
                    .as_str()
                    .map(|key| session::AutoClose::new(key.into()));
                let token = name.clone();
                let worker = std::thread::Builder::new()
                    .name("session-writer".into())
                    .spawn(move || {
                        let result = write_loop(dir, f, rx, auto)
                            .map(|expired| {
                                if expired {
                                    let _ = a.emit_to("launcher", "session-ended", &token);
                                }
                            })
                            .map_err(|e| e.to_string());
                        if let Err(ref e) = result {
                            let _ = a.emit_to("launcher", "session-error", e);
                        }
                        result
                    })?;
                s.rate
                    .store(if data["hz"] == 30 { 30 } else { 60 }, Relaxed);
                *guard = Some((tx, worker));
                return Ok(json!(name));
            }
            "append" => {
                let guard = s.writer.lock().unwrap();
                let (tx, _) = guard.as_ref().ok_or_else(|| err("Recorder stopped"))?;
                if data.is_array() {
                    tx.send(data).map_err(|_| err("Fixture write stopped"))?;
                    return Ok(Value::Null);
                }
                tx.try_send(data)
                    .map_err(|_| err("Recorder stopped · queue full or disk unavailable"))?;
            }
            "stop" => s.finish()?,
            "list" => {
                let mut list = vec![];
                for item in fs::read_dir(&dir)?.flatten() {
                    let file = item.path();
                    if file.extension().is_none_or(|x| x != "trm") || file.is_symlink() {
                        continue;
                    }
                    let mut f = File::open(&file)?;
                    if let Ok(idx) = Index::scan(&mut f) {
                        let mut summary = idx.summary();
                        summary["id"] = json!(file.file_stem().unwrap().to_string_lossy());
                        summary["bytes"] = json!(f.metadata()?.len());
                        list.push(summary);
                    }
                }
                return Ok(json!(list));
            }
            "open" => {
                let mut file = File::open(path(&dir, &id)?)?;
                let idx = Index::scan(&mut file)?;
                if idx.keys.is_empty() {
                    return Err(err("No complete blocks"));
                }
                let value = json!({"keys":idx.keys,"meta":idx.meta});
                let guard = s.writer.lock().unwrap();
                let diagnostics = app.state::<crate::recorder::Recorder>();
                let debug = diagnostics.stop.lock().unwrap();
                if guard.is_some() || debug.is_some() || s.replay.swap(true, Relaxed) {
                    return Err(err("Stop recording or replay first"));
                }
                *s.reader.lock().unwrap() = Some((id, file, idx));
                return Ok(value);
            }
            "close" => {
                *s.reader.lock().unwrap() = None;
                s.replay.store(false, Relaxed);
            }
            "tyres" => {
                let mut reader = s.reader.lock().unwrap();
                let (name,file,idx) = reader.as_mut().ok_or_else(||err("No replay"))?;
                if *name != id {return Err(err("Session changed"))}
                let start = data.as_u64().ok_or_else(||err("Invalid offset"))? as usize;
                let mut wheels = vec![];
                for i in start..idx.keys.len().min(start.saturating_add(128)) {
                    let mut row = idx.read(file,i)?;
                    let tyres = row["frame"].get_mut("tyres").map(Value::take).unwrap_or(Value::Null);
                    wheels.push(json!({
                        "tyres": tyres,
                        "stall": row["race"]["rawFlags"]["inGarageStall"],
                    }));
                }
                return Ok(Value::Array(wheels))
            }
            "trace" => {
                let mut reader = s.reader.lock().unwrap();
                let (name, file, idx) = reader.as_mut().ok_or_else(|| err("No replay"))?;
                if *name != id {
                    return Err(err("Session changed"));
                }
                let start = data.as_u64().ok_or_else(|| err("Invalid trace offset"))? as usize;
                return Ok(Value::Array(idx.trace(file, start, 96)?));
            }
            "read" => {
                let mut reader = s.reader.lock().unwrap();
                let (name, file, idx) = reader.as_mut().ok_or_else(|| err("No replay"))?;
                if *name != id {
                    return Err(err("Session changed"));
                }
                let first = idx.seek(data.as_u64().unwrap_or_default());
                let mut rows = vec![];
                for i in first..(first + 12).min(idx.keys.len()) {
                    rows.push(idx.read(file, i)?)
                }
                return Ok(json!(rows));
            }
            "delete" => {
                if s.busy() {
                    return Err(err("Close recording or replay first"));
                }
                fs::remove_file(path(&dir, &id)?)?;
            }
            "export" => {
                let mut src = File::open(path(&dir, &id)?)?;
                let dest = app
                    .path()
                    .download_dir()
                    .map_err(io::Error::other)?
                    .join(format!("Teremety-{id}-{}.trm", new_id()));
                let mut output = File::create_new(&dest)?;
                io::copy(&mut src, &mut output)?;
                return Ok(json!(dest));
            }
            "import" => {
                space(&dir)?;
                let mut upload = s.upload.lock().unwrap();
                if data["first"] == true {
                    if let Some((p, f)) = upload.take() {
                        drop(f);
                        let _ = fs::remove_file(p);
                    }
                    let p = dir.join(format!("{}.part", new_id()));
                    *upload = Some((p.clone(), File::create_new(p)?));
                }
                let (_, file) = upload.as_mut().ok_or_else(|| err("Missing upload"))?;
                let bytes: Vec<u8> = serde_json::from_value(data["bytes"].clone())?;
                if file.metadata()?.len() + bytes.len() as u64 > LIMIT {
                    return Err(err("File exceeds 250 MB"));
                }
                file.write_all(&bytes)?;
                if data["last"] == true {
                    let (tmp, f) = upload.take().unwrap();
                    drop(f);
                    let result = (|| -> io::Result<()> {
                        let mut input = File::open(&tmp)?;
                        let idx = Index::scan(&mut input)?;
                        if idx.keys.is_empty() {
                            return Err(err("Empty session"));
                        }
                        for i in 0..idx.keys.len() {
                            idx.read(&mut input, i)?;
                        }
                        drop(input);
                        fs::rename(&tmp, path(&dir, &new_id())?)
                    })();
                    if result.is_err() {
                        let _ = fs::remove_file(tmp);
                    }
                    result?;
                }
            }
            _ => return Err(err("Unknown session operation")),
        }
        Ok(Value::Null)
    };
    execute().map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn sessions(
    app: AppHandle,
    op: String,
    id: String,
    data: Value,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || handle(app, op, id, data))
        .await
        .map_err(|e| e.to_string())?
}
