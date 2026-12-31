use std::ffi::{CStr, CString};
use libc::c_char;

#[export_name = "runtime_process_archive"]
pub extern "C" fn runtime_process_archive(path: *const c_char) -> *mut c_char {
    if path.is_null() { return std::ptr::null_mut(); }
    let c_str = unsafe { CStr::from_ptr(path) };
    let zip_path = match c_str.to_str() {
        Ok(s) => s,
        Err(_) => return std::ptr::null_mut(),
    };

    // Mirror main.rs processing flow
    crate::state::clear_state(); // reset cached runtime state between calls
    crate::state::set_archive_path(zip_path);
    
    // Debug logging to file
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("C:\\temp\\rust_debug.log") {
        let _ = writeln!(f, "[{}] process_archive: zip_path={}", std::process::id(), zip_path);
    }
    
    runtime_log!("process_archive: zip_path='{}' exists={} ", zip_path, std::path::Path::new(zip_path).exists());
    crate::archive::create_empty_zip_if_missing(zip_path);
    let mut files = crate::archive::read_zip_files(zip_path);
    runtime_log!("process_archive: read {} files", files.len());
    // Covergate: swap archive entries for their istanbul-instrumented variants
    // when COVERGATE_JS_MAP is set (no-op otherwise). Done here (before the
    // map is cloned into state and installed) so every consumer sees the
    // instrumented sources.
    crate::js_executor::covergate::swap_instrumented(&mut files);
    
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("C:\\temp\\rust_debug.log") {
        let _ = writeln!(f, "[{}] process_archive: read {} files", std::process::id(), files.len());
        for (name, content) in files.iter() {
            let _ = writeln!(f, "[{}]   file '{}' = {} chars", std::process::id(), name, content.len());
        }
    }
    
    let file_rows = crate::module::build_file_rows(&files);
    crate::state::set_last_file_rows(file_rows.clone());
    crate::state::set_archive_files(files.clone());
    // Install the module into the persistent sim context (once): the .ui node
    // registries, container render lambdas and action closures stay live so
    // iterations and UI ticks run against the same context.
    if let Err(e) = crate::js_executor::sim_ctx::install(&files) {
        // Surface via the C# logger (eprintln alone is swallowed by the FFI
        // host and invisible to the test's LogLines).
        runtime_log!("process_archive: sim_ctx install failed: {}", e);
        eprintln!("process_archive: sim_ctx install failed: {:?}", e);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("C:\\temp\\rust_debug.log") {
            let _ = writeln!(f, "[{}] process_archive: sim_ctx install failed: {:?}", std::process::id(), e);
        }
    }
    let mut entity_rows: Vec<Vec<String>> = Vec::new();
    crate::module::process_module(&files, &mut entity_rows);
    eprintln!("process_archive: panels after process_module = {:?}", crate::state::last_panels().lock().unwrap());
    crate::state::set_last_entity_rows(entity_rows.clone());

    // Record the loaded state in memory (no snapshot file is written).
    crate::state::persist_state(&file_rows, &entity_rows);

    // Return an empty path string (caller must free).
    match CString::new(String::new()) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
