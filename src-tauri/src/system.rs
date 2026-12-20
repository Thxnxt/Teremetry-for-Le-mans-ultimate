//! Windows-only counters. Called on the recording worker, never on the telemetry thread.
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::mpsc,
    time::Duration,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            Diagnostics::ToolHelp::*, Performance::*, ProcessStatus::*, Registry::*,
            SystemInformation::*, Threading::*, WindowsProgramming::QueryProcessCycleTime,
        },
    },
};

fn wide(v: &[u16]) -> String {
    String::from_utf16_lossy(&v[..v.iter().position(|&x| x == 0).unwrap_or(v.len())])
        .trim()
        .to_owned()
}
fn registry(key: &str, name: &str) -> String {
    let mut buf = [0u16; 256];
    let mut bytes = 512;
    let encode = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    unsafe {
        if RegGetValueW(
            HKEY_LOCAL_MACHINE,
            encode(key).as_ptr(),
            encode(name).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        ) == 0
        {
            return wide(&buf);
        }
    }
    "N/A (registry unavailable)".into()
}
fn ram() -> (Option<u64>, Option<u64>) {
    unsafe {
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 {
            return (None, None);
        }
        (
            Some(m.ullTotalPhys / 1048576),
            Some((m.ullTotalPhys - m.ullAvailPhys) / 1048576),
        )
    }
}
pub fn environment() -> Value {
    let mut gpu = "N/A (primary adapter unavailable)".to_string();
    let mut screen = json!("N/A (display unavailable)");
    unsafe {
        let mut d: DISPLAY_DEVICEW = zeroed();
        d.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        for i in 0..32 {
            if EnumDisplayDevicesW(null(), i, &mut d, 0) == 0 {
                break;
            }
            if d.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 {
                gpu = wide(&d.DeviceString);
                break;
            }
        }
        let mut m: DEVMODEW = zeroed();
        m.dmSize = size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(null(), ENUM_CURRENT_SETTINGS, &mut m) != 0 {
            let (x, y, hz) = (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency);
            screen = json!({"width":x,"height":y,"hz":(hz>1).then_some(hz)});
        }
    }
    json!({"os":format!("Windows build {}",registry(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion","CurrentBuildNumber")),
      "cpu":registry(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0","ProcessorNameString"),
      "logicalCores":unsafe{GetActiveProcessorCount(ALL_PROCESSOR_GROUPS)},"ramMiB":ram().0,"primaryGpu":gpu,"primaryDisplay":screen})
}
fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}
struct Snapshot {
    system: Option<(u64, u64)>,
    processes: HashMap<u32, (u64, u64, usize, Option<u64>)>,
    children: usize,
}
fn snapshot() -> Snapshot {
    let pid = std::process::id();
    let mut parents = HashMap::new();
    let mut candidates = Vec::new();
    let mut processes = HashMap::new();
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h != INVALID_HANDLE_VALUE {
            let mut p: PROCESSENTRY32W = zeroed();
            p.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(h, &mut p);
            while ok != 0 {
                parents.insert(p.th32ProcessID, p.th32ParentProcessID);
                if wide(&p.szExeFile).eq_ignore_ascii_case("msedgewebview2.exe") {
                    candidates.push(p.th32ProcessID)
                }
                ok = Process32NextW(h, &mut p);
            }
            CloseHandle(h);
        }
        // Check the whole ancestry before opening any WebView process.
        candidates.retain(|id| {
            let mut current = *id;
            for _ in 0..32 {
                let Some(&parent) = parents.get(&current) else {
                    return false;
                };
                if parent == pid {
                    return true;
                }
                current = parent;
            }
            false
        });
        let children = candidates.len();
        candidates.push(pid);
        for id in candidates {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, id);
            if h.is_null() {
                continue;
            }
            let (mut created, mut end, mut kernel, mut user) =
                (zeroed(), zeroed(), zeroed(), zeroed());
            let mut memory: PROCESS_MEMORY_COUNTERS = zeroed();
            let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            if GetProcessTimes(h, &mut created, &mut end, &mut kernel, &mut user) != 0
                && K32GetProcessMemoryInfo(h, &mut memory, size) != 0
            {
                let mut cycles = 0;
                let work = (QueryProcessCycleTime(h, &mut cycles) != 0).then_some(cycles);
                processes.insert(
                    id,
                    (
                        ticks(created),
                        ticks(kernel) + ticks(user),
                        memory.WorkingSetSize,
                        work,
                    ),
                );
            }
            CloseHandle(h);
        }
        let (mut idle, mut kernel, mut user) = (zeroed(), zeroed(), zeroed());
        let system = (GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0)
            .then(|| (ticks(idle), ticks(kernel) + ticks(user)));
        Snapshot {
            system,
            processes,
            children,
        }
    }
}

// Busiest physical GPU engine across all processes, not app-specific GPU or game FPS.
unsafe fn engine_load(counter: PDH_HCOUNTER) -> Value {
    let (mut bytes, mut count) = (0, 0);
    if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, null_mut())
        != PDH_MORE_DATA
        || bytes == 0
        || bytes > 8_388_608
    {
        return json!("N/A (GPU Engine counters unavailable or too large)");
    }
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
    let ptr = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, ptr) != 0
        || count as usize * size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() > buffer.len() * 8
    {
        return json!("N/A (GPU counter list changed)");
    }
    let mut engines = HashMap::new();
    for item in std::slice::from_raw_parts(ptr, count as usize) {
        if item.FmtValue.CStatus > 1 || item.szName.is_null() {
            continue;
        }
        let v = item.FmtValue.Anonymous.doubleValue;
        if !v.is_finite() || v < 0.0 {
            continue;
        }
        let offset = (item.szName as usize).saturating_sub(ptr as usize);
        if offset >= buffer.len() * 8 || offset % 2 != 0 {
            continue;
        }
        let name = wide(std::slice::from_raw_parts(
            item.szName,
            (buffer.len() * 8 - offset) / 2,
        ));
        if let Some((_, key)) = name.split_once("_luid_") {
            *engines.entry(key.to_string()).or_insert(0.0) += v;
        }
    }
    engines
        .into_values()
        .reduce(f64::max)
        .map(|n| json!(n.min(100.)))
        .unwrap_or(json!("N/A (no valid GPU engines)"))
}
struct Gpu(mpsc::Sender<()>, mpsc::Receiver<Value>);
impl Gpu {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let (send, recv) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("pdh-recorder".into())
            .spawn(move || unsafe {
                let (mut query, mut counter) = (null_mut(), null_mut());
                if PdhOpenQueryW(null(), 0, &mut query) != 0 {
                    return;
                }
                if PdhAddEnglishCounterW(
                    query,
                    w!(r"\GPU Engine(*)\Utilization Percentage"),
                    0,
                    &mut counter,
                ) == 0
                    && PdhCollectQueryData(query) == 0
                {
                    while rx.recv().is_ok() {
                        if PdhCollectQueryData(query) != 0
                            || send.send(engine_load(counter)).is_err()
                        {
                            break;
                        }
                    }
                }
                PdhCloseQuery(query);
            });
        Self(tx, recv)
    }
}
pub struct Sampler {
    last: Snapshot,
    gpu: Option<Gpu>,
    reason: &'static str,
}
impl Sampler {
    pub fn new() -> Self {
        Self {
            last: snapshot(),
            gpu: Some(Gpu::new()),
            reason: "N/A (PDH unavailable)",
        }
    }
    pub fn sample(&mut self) -> Value {
        let before = std::mem::replace(&mut self.last, snapshot());
        let now = &self.last;
        let delta = now.system.zip(before.system).and_then(|((i, t), (j, u))| {
            t.checked_sub(u)
                .filter(|&v| v > 0)
                .map(|n| (i.saturating_sub(j), n))
        });
        let group = |app: bool| {
            let mut rss = 0;
            let mut ticks = 0;
            let mut cycle_delta = Some(0u64);
            let mut count = 0;
            let mut complete = true;
            for (&id, &(created, cpu, bytes, cycles)) in &now.processes {
                if (id == std::process::id()) != app {
                    continue;
                }
                count += 1;
                rss += bytes;
                if let Some(&(_, old, _, prev_cycles)) =
                    before.processes.get(&id).filter(|p| p.0 == created)
                {
                    ticks += cpu.saturating_sub(old);
                    cycle_delta = cycle_delta
                        .zip(cycles.zip(prev_cycles))
                        .map(|(sum, (end, start))| sum + end.saturating_sub(start));
                } else {
                    complete = false
                }
            }
            let expected = if app { 1 } else { now.children };
            let ok = count > 0 && count == expected;
            let valid = ok && complete && (app || before.children == now.children);
            json!({"cpuTime100ns":valid.then_some(ticks),"cycles":valid.then_some(cycle_delta),"count":count,"expected":expected,"rssMiB":ok.then_some(rss as f64/1048576.),
                "cpuPct":delta.filter(|_|valid).map(|(_,n)|100.*ticks as f64/n as f64)})
        };
        let gpu = self
            .gpu
            .as_ref()
            .and_then(|g| {
                g.0.send(()).ok()?;
                match g.1.recv_timeout(Duration::from_millis(25)) {
                    Ok(v) => Some(v),
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        self.reason = "N/A (PDH exceeded 25 ms budget)";
                        None
                    }
                    Err(_) => None,
                }
            })
            .unwrap_or_else(|| {
                self.gpu = None;
                json!(self.reason)
            });
        let (total, used) = ram();
        json!({"systemCpuPct":delta.map(|(i,t)|100.*t.saturating_sub(i) as f64/t as f64),"ramUsedMiB":used,"ramTotalMiB":total,
            "app":group(true),"webview":group(false),"gpuBusiestEnginePct":gpu})
    }
}
