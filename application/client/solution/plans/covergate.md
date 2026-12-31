# Covergate — multi-language coverage for one `dotnet test` subset

**Status: working example.** Branch `feature/covergate`. One filtered `dotnet test`
run drives the extraction of *all* runtime dependency layers and aggregates them
into `coverage/covergate-report.md` / `.json` with a threshold gate.

```
node tools/covergate/run.mjs [--filter <vstest-filter>] [--gate]
    [--skip-csharp] [--skip-rust] [--skip-js] [--keep]
```

Default filter: `FullyQualifiedName~Stage_` — the WHOLE Stage_ family: the report counts
only what the stage tests exercise (v2). `--filter` narrows to a subset; the JS roots
follow the filter (whole family = every `Stage_N` dir, nothing else).
Sample output of a real run (filter `FullyQualifiedName~Stage_25`, 9/9 passed — the
first working example, before the Stage_-family default):

| layer | line coverage | scope |
|---|---|---|
| csharp | 23.7% (37/79 files w/ hits) | `Sources/**` product code inside the test assembly |
| rust   | 55.6% (5601/10078 lines)     | `application/runtime/src/**` (the dll the run exercises) |
| js     | 98.1% (404/412 lines)        | module JS executed by QuickJS inside the runtime |

---

## The problem covergate solves

The client is a Godot 4 / GdUnit4 project, but the interesting code is spread
over four languages and **two processes**:

1. **C#** — `Sources/**` (and `Tests/**`), compiled into `New Game Project.dll`.
2. **Rust** — `application/runtime` (`libxml_xsd2.dll`), P/Invoked from
   `Sources/Runtime/RuntimeInterop.cs` / `EntityInterop.cs`.
3. **JS** — test module scripts (`Tests/**/module/*.js`) zipped into an archive
   by `Tests/GameScene/Steps/AddFileToArchive.cs`, shipped into the runtime and
   `eval`ed inside **QuickJS** (rquickjs 0.10).
4. **TS** — `Modules/**` sources; their emitted JS runs through the same JS path.

GdUnit4's `[RequireGodotRuntime]` tests execute inside a **spawned Godot
process** (`Godot … -s res://gdunit4_testadapter_v5/GdUnit4TestRunnerScene.cs`),
not the VSTest host. That single fact breaks the usual tooling:

* `dotnet test --collect:"XPlat Code Coverage"` instruments the *test host*,
  the Godot child runs the *real* code → the collector dir comes back **empty**
  (verified: 0-byte results for the whole suite).
* Project autoloads are not instantiated under `-s`, and Godot's shutdown path
  does not fire .NET's `AppDomain.ProcessExit`, so coverlet's tracker inside
  the instrumented assembly never flushes its hits file on its own.
* `cargo test --lib` covers the Rust crate *natively*, but the game exercises
  the **cdylib through P/Invoke from the Godot process** — a different code
  path (archive loading, effect scheduling, FFI entry points).

Covergate therefore instruments **on disk**, lets the Godot child run against
the instrumented binaries, and converts whatever the child leaves behind.

---

## Layer 1 — C# (coverlet 6.0.4, offline)

### Mechanism

`tools/covergate/csharp/` (`CovergateCs.csproj` + `Program.cs`, commands
`instrument` / `report` / `info`) drives coverlet 6.0.4 — the copy bundled in
the `coverlet.collector` NuGet package — through **reflection**, because
`coverlet.core` is strong-named and keeps its whole surface `internal`
(friends: `coverlet.*` + `DynamicProxyGenAssembly2`):

* internal interfaces (`ILogger`, `IFileSystem`, `IInstrumentationHelper`) are
  implemented with `System.Reflection.DispatchProxy` (the sanctioned
  `InternalsVisibleTo("DynamicProxyGenAssembly2")` route);
* internal helpers (`FileSystem`, `ProcessExitHandler`, `RetryHelper`,
  `SourceRootTranslator`, `InstrumentationHelper`, `CecilSymbolHelper`) and
  `Coverage`/`CoverageParameters`/`CoveragePrepareResult` are constructed via
  `Activator` with reflected ctor shapes;
* `CoverageParameters.IncludeTestAssembly = true` — Sources/** and Tests/**
  compile into the single `New Game Project.dll`.

Flow per run (`run.mjs` step 1):

1. `dotnet build` produces original `New Game Project.dll` + `.pdb` in
   `.godot/mono/temp/bin/Debug/`.
2. The runner copies the pair to `<out>/csharp/*.orig` **and** to a work
   subdir, then runs `instrument --module <work dll>`:
   * snapshot the original module **with symbols** (Cecil, `ReadSymbols`),
     capture every method's sequence points into a plain map, dispose the
     snapshot (Cecil holds file handles until `Dispose` — they would lock the
     module against coverlet's own open);
   * `Coverage.PrepareModules()` instruments the work dll **in place**
     (coverlet backs the original up in `%TEMP%`);
   * re-read the instrumented dll, re-host the captured sequence points onto
     it (Cecil 0.11.6's `MethodDebugInformation` ctor is internal →
     `Activator.CreateInstance` with `NonPublic` binding), and write a matching
     portable **pdb** — without this, GdUnit4's discovery loses
     `CodeFilePath` and silently runs **1 of 9** suites;
   * serialise `CoveragePrepareResult` to `prepare.dat` (the hit-index ↔
     source-line model the report needs).
3. The tool's `ProcessExit` hook restores the original pair; the runner then
   copies the instrumented dll+pdb into `bin/Debug` (the Godot child loads
   those).
4. `COVERGATE_CSHARP_OUT=<out>/csharp` is set for the test run. The env-gated
   bootstrap (below) makes the Godot child flush its hits.
5. `report --prepare prepare.dat` → `GetCoverageResult()` → cobertura + json.

### The flush bootstrap

`Sources/Covergate/CovergateBootstrap.cs` (env-gated, `#if GODOT`) is called
from `GdUnit4TestRunnerScene._Initialize` (the `-s` main script — `_Ready` is
too late, autoloads don't run under `-s`). When `COVERGATE_CSHARP_OUT` is
unset it is a no-op, so plain `dotnet test` / editor runs are untouched.

When set it: writes a `ready` marker, then every 1 s (and once immediately)
walks loaded assemblies for coverlet's tracker type
(`Coverlet.Core.Instrumentation.Tracker.<AssemblyName>_<identifier>`) and calls
its static `UnloadModule(null, EventArgs.Empty)` — the merge-safe call that
writes/merges the binary hits file in `%TEMP%`. `Attach` itself also flushes,
so cold trackers are skipped and the loop only catches warm ones.

### Known rough edges (documented, not fixed)

* **Flush timing**: the 1 s loop must beat the Godot process exit. A ~300 ms
  single-test run can finish before the first tick; mitigation is to flush
  from a GdUnit4 suite-end hook (future work). The 9-test subset run flushes
  reliably.
* **File locks**: Rider's indexer / MSBuild / Roslyn servers hold transient
  handles on the built dll+pdb. Mitigations: instrument a *work copy*,
  `CopyWithRetry` (12×500 ms), a tolerant `IFileSystem` proxy for coverlet's
  restore, and a whole-step retry in the runner.
* The scope is `Sources/**` only (per the covergate spec); `Scenes/**` product
  code inside the same assembly is collected by coverlet but reported
  separately (cobertura carries all 691 classes).

---

## Layer 2 — Rust (llvm coverage instruments, `-C instrument-coverage`)

### Mechanism

* The runner rebuilds `application/runtime` with
  `RUSTFLAGS="-C instrument-coverage"` (release, ~7 s incremental; the plain
  `dotnet build` afterwards rebuilds the uninstrumented dll via the csproj's
  cargo step, so the bar stays warm).
* The instrumented `libxml_xsd2.dll` is staged to the solution dir and
  `.godot/mono/temp/bin/Debug/` (where `EnsureDllAccesible` would put it).
* The Godot child process runs it; on clean exit it writes
  `LLVM_PROFILE_FILE`'s `rt-<pid>.profraw` into the run dir.
* `llvm-profdata merge -sparse` + `llvm-cov export --instr-profile=…
  --format=text --summary-only <dll>` → per-file line summaries; scoped to
  `application/runtime/src/**` (cargo dependencies excluded).
* Originals are restored after the run (`<out>/rust/libxml_xsd2.dll.orig`).

### What is proven vs. stubbed

* **Proven**: a real `.profraw` from the Godot-driven run; e.g. the Stage_25
  run shows `extract_invoke.rs` 156/156 lines, `files_map.rs` 22/22, overall
  5601/10078 lines (55.6%).
* **Stubbed / gaps**:
  * line-level only in the report (region/branch data is in the export but
    not surfaced);
  * coverage is attributed to whatever the *dotnet-driven* process touches —
    a `cargo test --lib`-only path is a separate bar and not merged (by
    design: covergate measures the run you gated);
  * no source-level HTML report (artifact is JSON + top-files table);
  * if the Godot child crashes before exit, the profraw is lost (no
    `%c`-continuous mode — deliberate: `%c` writes per-iteration and bloats).

---

## Layer 3 — JS (istanbul offline instrumentation + runtime swap)

### Mechanism

* `tools/covergate/instrument-js.mjs` runs `istanbul-lib-instrument` over the
  module JS the subset's tests zip into their archives (roots derived from the
  filter: `FullyQualifiedName~Stage_25` → `Tests/GameScene/Stage_25`; 9 files
  for the sample). Each instrumented file is prefixed with
  `/* covergate:src=<absolute original path> */` and recorded in `map.json`
  keyed by the **archive key** (`index.js` — the second arg of
  `AddFileToArchive`), plus `manifest.json`.
* The runtime (Rust) does the swap: `src/js_executor/covergate.rs` —
  `swap_instrumented(&mut files)` is called right after
  `read_zip_files` in `ffi_mod/export/process_archive.rs` and
  `reload_archive.rs` (env `COVERGATE_JS_MAP` = the JSON map). Entries are
  content-matched against the original source text, so a stale map is a no-op.
  Done *before* the map is cloned into state / installed into the sim ctx, so
  every consumer (archive loader, `sim_ctx::install`) sees instrumented code.
* QuickJS executes the instrumented module → `globalThis.__coverage__`
  accumulates. After each `runtime_run_iteration`, `dump_coverage`
  (`COVERGATE_JS_OUT`) appends the live `__coverage__` to `dump.jsonl`
  (one JSON object per dump, keyed by solution-relative path).
* The runner merges the dumps elementwise into `coverage-final.json`
  (istanbul shape) and reports **statement-line** coverage (unique statement
  start lines with `s[i] > 0`). Function/branch counters are merged too but
  not yet surfaced.

### Stopgap label

The vendored QuickJS (`rquickjs-sys` 0.10) has **no built-in coverage**
(`grep CONFIG_COVERAGE` over `quickjs.c`/`qjs.c`/`quickjs.h`: nothing), so
istanbul offline instrumentation is a **stopgap** for a hypothetical
`__coverage__`-in-engine approach:

* it needs the runtime swap hook (3 call sites, env-gated) instead of zero
  client-side changes;
* statement granularity is JS-level (TS sources would need their emitted JS +
  source maps — see gaps);
* the dump is a host-side JSONL side channel, not an engine feature.

A future QuickJS patch exposing `__coverage__` natively (or `QJS_Eval` hooks)
would remove the swap; the merge/report side is unchanged.

---

## Layer 4 — TS sources

`Modules/**` TS compiles to JS (tsc) that runs through the **same** QuickJS
path, so the JS layer's mechanism extends to it by pointing
`instrument-js.mjs --roots` at the emitted JS (e.g. `--roots
Modules/…,tests-output`). The sample run does not wire it by default because
the `Stage_0.Typescript.ModuleImport` suite (tsc build) is currently failing
on `main` — documented as a gap, not silently dropped.

---

## Report + gate

* `coverage/covergate-report.md` / `.json` — latest aggregate (per-layer
  covered/total/percent, per-file top-40 tables, run filter, test outcome,
  tool versions: dotnet/cargo/node/llvm-cov/coverlet/istanbul/gdunit4).
* `coverage/covergate/<ts>/` — per-run artifacts (instrumented dlls,
  `prepare.dat`, cobertura, profraw+merged, `coverage-final.json`,
  `dotnet-test.log`, bootstrap markers). Gitignored (43 MB/run); the two
  aggregate reports are committed.
* `tools/covergate/gate.json` — `mode: warn|strict` + per-layer line-coverage
  thresholds (currently all `0`). `--gate` evaluates after aggregation:
  warn → report only; strict → exit 1 when any layer is below threshold.

## Path to a strict gate (top gaps)

1. **Stable baseline + ratchet.** Thresholds are 0 and mode is `warn`. The
   full-suite baseline has 3 non-green tests on `main`
   (`Stage_0.Typescript.ModuleImport` — tsc build failure;
   `Stage_20.HoverWindowDataUpdate`, `Stage_23.WindowCamera` — flaky). A
   strict gate needs a green subset, recorded per-layer baselines, and a
   ratchet-up policy (e.g. CI fails when a layer drops below baseline−ε).
2. **Flush + attribution hardening.** The C# hits flush depends on the 1 s
   bootstrap loop beating Godot exit (short runs can miss a tick → lost
   hits → *understated* coverage; a strict gate must not under-report). Fix:
   flush on GdUnit4 suite end / before process exit, and verify the hits
   file's presence+freshness in the runner before reporting. Rust: merge
   `%c`-mode or add a crash-safe dump. JS: surface function/branch and wire
   TS emitted JS with source maps.
3. **Scope + environment determinism.** C# scope is `Sources/**` only
   (Scenes/** collected but unreported); the instrumented-DLL swap for Rust
   and the JS map are env-gated global mutations — a strict gate should run
   in a clean worktree/CI job (no Rider indexer locks, no stale `%TEMP%`
   backups) and assert the post-run restore (dll/pdb hashes) so a leaked
   instrumented binary can't poison the next bar.