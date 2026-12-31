//! Covergate: per-test-run JavaScript coverage for module scripts executed
//! by QuickJS inside the runtime.
//!
//! Both hooks are env-gated and no-ops on ordinary runs:
//!
//! * `COVERGATE_JS_MAP` — JSON object mapping archive-relative file names
//!   (`"module/index.js"`) to absolute paths of istanbul-instrumented sources.
//!   [`swap_instrumented`] replaces matching entries' content when an archive
//!   is installed; the instrumented sources maintain `globalThis.__coverage__`
//!   (istanbul format) in the sim context.
//! * `COVERGATE_JS_OUT` — directory into which [`dump_coverage`] appends one
//!   JSON line per iteration holding the full `globalThis.__coverage__`. The
//!   covergate runner merges the dumps into a coverage-final.json.
//!
//! NOTE: this rquickjs/quickjs-ng build (vendored in rquickjs-sys 0.10) does
//! NOT expose QuickJS' built-in `__coverage__` (the vendored quickjs has no
//! coverage instrumentation compiled in), so the instrumentation itself is
//! done OFFLINE by the covergate runner (istanbul-lib-instrument) — the
//! runtime's job is only to swap in the instrumented variants and dump the
//! global. See plans/covergate.md.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::Write;

/// Append a debug line to $COVERGATE_JS_OUT/covergate-js.log (best effort).
fn debug_log(msg: &str) {
    let Ok(out_dir) = env::var("COVERGATE_JS_OUT") else { return };
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true)
        .open(std::path::Path::new(&out_dir).join("covergate-js.log")) {
        let _ = writeln!(f, "{} {msg}", std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    }
}

/// Replaces archive entries with their instrumented variants when
/// `COVERGATE_JS_MAP` is set (a JSON `{archiveName: [instrumentedPath, ...]}`
/// map). Several test modules share the archive key `module/index.js`, so each
/// key carries a candidate list; a candidate is accepted only when its
/// `/* covergate:src=<path> */` header points at a file whose content equals
/// the archive entry's original content (the instrumenter emits that header).
pub fn swap_instrumented(files: &mut HashMap<String, String>) {
    let Ok(map_json) = env::var("COVERGATE_JS_MAP") else { return };
    let Ok(mapping) = serde_json::from_str::<HashMap<String, Vec<String>>>(&map_json) else {
        eprintln!("covergate: COVERGATE_JS_MAP is not valid JSON");
        return;
    };
    let mut swapped = 0;
    let entry_count = mapping.len();
    for (name, candidates) in mapping {
        let Some(original) = files.get(&name).cloned() else { continue };
        for candidate in &candidates {
            let Ok(text) = fs::read_to_string(candidate) else { continue };
            let Some(src) = text.lines().next()
                .and_then(|l| l.strip_prefix("/* covergate:src="))
                .and_then(|s| s.strip_suffix(" */")) else { continue };
            if fs::read_to_string(src).ok().as_deref() == Some(original.as_str()) {
                if let Some(content) = files.get_mut(&name) {
                    *content = text;
                    swapped += 1;
                }
                break;
            }
        }
    }
    debug_log(&format!("swap: map entries={} swapped={}", entry_count, swapped));
    if swapped > 0 {
        runtime_log!("covergate: swapped {swapped} archive file(s) to instrumented variants");
    }
}

/// Appends `globalThis.__coverage__` (istanbul format) as one JSON line to
/// `$COVERGATE_JS_OUT/dump.jsonl` when `COVERGATE_JS_OUT` is set.
pub fn dump_coverage() {
    let Ok(out_dir) = env::var("COVERGATE_JS_OUT") else { return };
    let Some(json) = eval_coverage() else {
        debug_log("dump: no coverage object");
        return;
    };
    let path = std::path::Path::new(&out_dir).join("dump.jsonl");
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{json}");
    }
}

/// Writes the live `globalThis.__coverage__` to `path` (one JSON object,
/// overwritten). Used by the per-test boundary hook
/// (`covergate_dump_js` in ffi_mod/misc/covergate_dump.rs): the counters are
/// cumulative for the process, so consecutive per-test snapshots are diffed
/// by the covergate runner to attribute statements to single tests.
pub fn dump_coverage_to(path: &str) {
    let Some(json) = eval_coverage() else {
        debug_log(&format!("dump-to {path}: no coverage object"));
        return;
    };
    match fs::write(path, json) {
        Ok(()) => debug_log(&format!("dump-to {path}: ok")),
        Err(e) => debug_log(&format!("dump-to {path}: write failed: {e}")),
    }
}

/// Evaluates `JSON.stringify(globalThis.__coverage__ || {})` in the sim
/// context; `None` when there is no context or the eval fails or the global
/// is empty.
fn eval_coverage() -> Option<String> {
    let ctx = crate::js_executor::sim_ctx::ctx()?;
    let evaluated = crate::js_executor::sim_ctx::sim_with(ctx, |c| {
        c.eval::<String, _>("JSON.stringify(globalThis.__coverage__ || {})")
    });
    let Ok(json) = evaluated else {
        debug_log(&format!("dump: eval failed: {:?}", evaluated.err()));
        return None;
    };
    if json == "{}" {
        debug_log("dump: __coverage__ empty");
        return None;
    }
    Some(json)
}