//! Publishes a fake `LMU_Data` mapping so the live (not demo) path can be
//! tested without the game. Do not run while LMU is running.
//!   cargo run -p lmu-telemetry --example fake_lmu

#[cfg(windows)]
fn main() {
    use lmu_telemetry::{decode::OBJECT_SIZE, layout::MAPPING_NAME, mock::render};
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Memory::*;

    let name: Vec<u16> = MAPPING_NAME.encode_utf16().chain([0]).collect();
    // SAFETY: pagefile-backed mapping with a NUL-terminated name.
    let view = unsafe {
        let h = CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            std::ptr::null(),
            PAGE_READWRITE,
            0,
            OBJECT_SIZE as u32,
            name.as_ptr(),
        );
        assert!(!h.is_null(), "CreateFileMappingW failed");
        assert!(GetLastError() != ERROR_ALREADY_EXISTS, "{MAPPING_NAME} already exists. Close LMU first.");
        MapViewOfFile(h, FILE_MAP_WRITE, 0, 0, OBJECT_SIZE)
    };
    assert!(!view.Value.is_null(), "MapViewOfFile failed");

    println!("Publishing {MAPPING_NAME}. Press Ctrl+C to stop.");
    let start = std::time::Instant::now();
    let mut buf = vec![0; OBJECT_SIZE];
    loop {
        render(&mut buf, start.elapsed().as_secs_f64());
        // SAFETY: the view is OBJECT_SIZE bytes, mapped read/write, owned here.
        unsafe { std::ptr::copy_nonoverlapping(buf.as_ptr(), view.Value.cast::<u8>(), OBJECT_SIZE) };
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("fake_lmu only runs on Windows");
}
