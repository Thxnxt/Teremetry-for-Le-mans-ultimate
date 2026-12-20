//! Where snapshots come from: the live mapping, a dump file, or the mock.

use crate::decode::OBJECT_SIZE;

pub trait Source: Send {
    /// Fill `buf` (OBJECT_SIZE bytes) with a consistent copy.
    fn copy_into(&mut self, buf: &mut [u8]) -> Result<(), String>;
}

pub struct FileSource(pub std::path::PathBuf);

impl Source for FileSource {
    fn copy_into(&mut self, buf: &mut [u8]) -> Result<(), String> {
        let data = std::fs::read(&self.0).map_err(|e| e.to_string())?;
        if data.len() < OBJECT_SIZE {
            return Err(format!("dump is {} bytes, need {OBJECT_SIZE}", data.len()));
        }
        buf.copy_from_slice(&data[..OBJECT_SIZE]);
        Ok(())
    }
}

#[cfg(windows)]
pub use win::{mapping_absent, LiveSource};

#[cfg(windows)]
mod win {
    use super::*;
    use crate::decode::*;
    use crate::layout::*;
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
    use windows_sys::Win32::System::Memory::*;

    /// Only a missing mapping permits an unattended restart. Access errors defer it.
    pub fn mapping_absent() -> bool {
        let name: Vec<u16> = MAPPING_NAME.encode_utf16().chain([0]).collect();
        // SAFETY: name is terminated and a successful open owns exactly one handle.
        unsafe {
            let handle = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
            if handle.is_null() {
                return GetLastError() == windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
            }
            CloseHandle(handle);
            false
        }
    }

    /// Read-only view of `LMU_Data`. Never creates the mapping.
    pub struct LiveSource {
        handle: HANDLE,
        base: *const u8,
        /// Page-rounded size of the view, from VirtualQuery.
        pub region_size: usize,
        check: Vec<u8>,
    }

    // SAFETY: the view is read-only and owned by exactly one LiveSource.
    unsafe impl Send for LiveSource {}

    impl LiveSource {
        pub fn open() -> Result<Self, String> {
            let name: Vec<u16> = MAPPING_NAME.encode_utf16().chain([0]).collect();
            // SAFETY: `name` is NUL-terminated and outlives the call.
            let handle = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr()) };
            if handle.is_null() {
                return Err(format!("{MAPPING_NAME} not found. Is LMU running with Enable Plugins on?"));
            }
            // SAFETY: handle is valid; length 0 maps the whole object.
            let view = unsafe { MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0) };
            if view.Value.is_null() {
                // SAFETY: handle came from OpenFileMappingW.
                let code = unsafe {
                    let code = GetLastError();
                    CloseHandle(handle);
                    code
                };
                return Err(format!("MapViewOfFile failed (Windows error {code})"));
            }
            let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: view.Value is a mapped address; mbi is a valid out pointer.
            let got = unsafe { VirtualQuery(view.Value, &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>()) };
            let me = Self {
                handle,
                base: view.Value as *const u8,
                region_size: if got == 0 { 0 } else { mbi.RegionSize },
                check: vec![0; OBJECT_SIZE],
            };
            if me.region_size < OBJECT_SIZE {
                return Err(format!(
                    "mapping is {} bytes, layout needs {OBJECT_SIZE}. Game build does not match.",
                    me.region_size
                ));
            }
            Ok(me)
        }

        /// Volatile copy of `start..start+len`, widened to 8-byte words.
        fn copy_range(&self, buf: &mut [u8], start: usize, len: usize) {
            let first = start / 8;
            let last = (start + len).div_ceil(8).min(buf.len() / 8);
            for i in first..last {
                // SAFETY: i*8+8 <= OBJECT_SIZE rounded down <= region_size, and
                // the view is page aligned, so the read is in bounds and aligned.
                let word = unsafe { std::ptr::read_volatile(self.base.cast::<u64>().add(i)) };
                buf[i * 8..i * 8 + 8].copy_from_slice(&word.to_ne_bytes());
            }
        }

        /// Copy only the parts in use (~2 KB per car), not all 325 KB.
        fn copy_used(&self, buf: &mut [u8]) {
            self.copy_range(buf, GENERIC, size_of::<LMUGeneric>());
            self.copy_range(buf, SCORING_INFO, size_of::<LMUScoringInfo>());
            self.copy_range(buf, ACTIVE_VEHICLES, 3);
            let cars = read::<LMUScoringInfo>(buf, SCORING_INFO)
                .map_or(0, |i| i.num_vehicles)
                .clamp(0, MAX_VEHICLES as i32) as usize;
            let active = read::<u8>(buf, ACTIVE_VEHICLES).map_or(0, usize::from).min(MAX_VEHICLES);
            self.copy_range(buf, VEH_SCORING, cars * size_of::<LMUVehicleScoring>());
            self.copy_range(buf, TELEM_INFO, active * size_of::<LMUVehicleTelemetry>());
        }
    }

    impl Source for LiveSource {
        /// Two copies must match, which rejects a write that lands mid-copy.
        /// This is weaker than the game's own lock, which is not used yet.
        fn copy_into(&mut self, buf: &mut [u8]) -> Result<(), String> {
            let mut check = std::mem::take(&mut self.check);
            let mut ok = false;
            for _ in 0..5 {
                buf.fill(0);
                check.fill(0);
                self.copy_used(buf);
                self.copy_used(&mut check);
                // The event counters and FFB torque in `generic` change constantly.
                let skip = SCORING;
                if buf[skip..] == check[skip..] {
                    ok = true;
                    break;
                }
                std::thread::yield_now();
            }
            self.check = check;
            ok.then_some(()).ok_or_else(|| "data kept changing during copy".into())
        }
    }

    impl Drop for LiveSource {
        fn drop(&mut self) {
            // SAFETY: both were returned by the matching open/map calls.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.base as *mut _ });
                CloseHandle(self.handle);
            }
        }
    }
}

pub fn open_live() -> Result<Box<dyn Source>, String> {
    #[cfg(windows)]
    {
        win::LiveSource::open().map(|s| Box::new(s) as Box<dyn Source>)
    }
    #[cfg(not(windows))]
    {
        Err("live telemetry needs Windows; use mock mode".into())
    }
}
