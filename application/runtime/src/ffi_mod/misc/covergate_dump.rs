//! Covergate per-test dump seams (called from the client's
//! `Sources/Covergate/CovergateBootstrap.cs` at GdUnit4 test boundaries).
//!
//! Both are no-ops unless invoked; they exist so ONE long-running Godot
//! process can snapshot all three coverage layers BETWEEN tests instead of
//! only at process exit:
//!
//! * `covergate_dump_js` — writes the live `globalThis.__coverage__`
//!   (istanbul format) to the given path (see js_executor/covergate.rs).
//! * `covergate_dump_profile` — writes the live LLVM coverage counters to
//!   the given path via `__llvm_profile_set_filename` +
//!   `__llvm_profile_write_file`. The profiler runtime symbols only exist
//!   in `-C instrument-coverage` builds, so this one is gated behind
//!   `--cfg covergate_profile` (the covergate runner appends that cfg to
//!   RUSTFLAGS for the instrumented build; plain builds stay link-clean).
//!
//! See plans/covergate.md ("Per-test coverage").

/// Writes the live QuickJS `globalThis.__coverage__` to `path` (one JSON
/// object, overwritten). Always compiled — no profiler-runtime dependency.
///
/// # Safety
/// `path` is a NUL-terminated C string owned by the caller.
#[no_mangle]
pub unsafe extern "C" fn covergate_dump_js(path: *const std::os::raw::c_char) {
    if path.is_null() {
        return;
    }
    let path = std::ffi::CStr::from_ptr(path).to_string_lossy().into_owned();
    crate::js_executor::covergate::dump_coverage_to(&path);
}

/// Writes the live LLVM coverage counters to `path` (a raw profile).
/// Only compiled with `--cfg covergate_profile` (the symbols below come
/// from the profiler runtime linked into instrument-coverage builds).
///
/// The ORIGINAL filename (from LLVM_PROFILE_FILE) is restored afterwards:
/// `__llvm_profile_set_filename` is process-global, and without the restore
/// the process-EXIT write (which feeds the run's global rust report) would
/// land on the last boundary's file instead of `rt-<pid>.profraw`.
#[cfg(covergate_profile)]
#[no_mangle]
pub unsafe extern "C" fn covergate_dump_profile(path: *const std::os::raw::c_char) {
    if path.is_null() {
        return;
    }
    let original = __llvm_profile_get_filename();
    __llvm_profile_set_filename(path);
    // Return value: 0 on success, non-zero when the file could not be
    // opened/written — nothing useful to do with it on the C# side.
    let _ = __llvm_profile_write_file();
    if !original.is_null() {
        __llvm_profile_set_filename(original);
    }
}

#[cfg(covergate_profile)]
extern "C" {
    fn __llvm_profile_set_filename(filename: *const std::os::raw::c_char);
    fn __llvm_profile_get_filename() -> *const std::os::raw::c_char;
    fn __llvm_profile_write_file() -> std::os::raw::c_int;
}