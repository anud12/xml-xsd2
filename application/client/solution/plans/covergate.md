# Covergate — multi-language coverage for one `dotnet test` subset

**Status: working example** (global) + **working per-test attribution**.
Branch `feature/covergate`, per-test extension on `feature/covergate-per-test`.
One filtered `dotnet test` run drives the extraction of *all* runtime dependency
layers and aggregates them into `coverage/covergate-report.md` / `.json` with a
threshold gate; with `--per-test`, every test additionally gets its OWN
`/coverage` folder attributed to that single test.

```
node tools/covergate/run.mjs [--filter <vstest-filter>] [--gate]
    [--skip-csharp] [--skip-rust] [--skip-js] [--keep]
    [--per-test] [--per-test-filter <fqn-subset-filter>]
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

## Per-test coverage (`--per-test`)

Each test can get its OWN `/coverage` folder inside its case folder:

```
Tests/GameScene/<Stage>/<...>/<case-folder>/coverage/
    manifest.json   {fqn, displayName, elapsedMs, hitsDelta, at, strategy, caseFolder}
    report.json     {test, generatedAt, elapsedMs, hitsDelta,
                     layers: {csharp, rust, js}}   — SAME layer shape as the
                     global report (status/scope/line{percent,covered,total,
                     coveredFiles,totalFiles}/files[])
    report.md       human summary (layer totals + files hit by this test)
```

The GLOBAL report (`coverage/covergate-report.md/.json`, committed) is
**unchanged**: same format, still the union over the whole run.

### Strategy — in-process boundary snapshots (chosen over per-test processes)

Two strategies were evaluated:

* **(a) PER-TEST `dotnet test` invocations** (filter = one test, collect+flush
  per run): correct attribution by construction, but ~373 spawned test
  processes (each re-spawning the Godot child, re-discovering, re-running the
  suite harness) ≈ 10-20 s each → **1-2 h** for the Stage_ family, plus
  per-run artifact plumbing. Kept as the documented fallback.
* **(b) IN-PROCESS attribution** (chosen): the ONE Godot process keeps
  running the whole suite; a boundary hook snapshots all three layers between
  tests and the runner diffs the snapshots. Wall-clock cost ≈ the plain run +
  ~1.5 s/test of post-processing (**~10 min** for 373 tests — see below).

(b) works because a **reliable per-test boundary signal exists inside the
Godot child** — the research chain (all verified against the actual
`gdUnit4.api 5.1.0-rc3` / `gdUnit4.test.adapter 3.0.0` binaries, see
tools/covergate/probe/):

1. `dotnet test` → the VSTest adapter spawns ONE Godot child
   (`-s res://gdunit4_testadapter_v5/GdUnit4TestRunnerScene.cs`); the runner
   scene derives from `GdUnit4TestRunnerSceneCore`, which **is a
   `Godot.SceneTree`** — i.e. the main loop.
2. Child-side, `GodotGdUnit4RestServer` (the named-pipe server) receives
   `ExecuteTestSuiteCommand`s and runs each suite through an
   `ExecutionContext`, whose **static-ish** `Current` is
   `Thread.GetData(Thread.GetNamedDataSlot("ExecutionContext"))` — set by the
   context ctor on the thread that started the command (the MAIN thread:
   `Process()` is called from the runner node's `_Process`).
3. The context's `EventListeners` is the suite's single
   `ITestEventListener` (the pipe server), built with a collection
   expression (`[testEventListener]` → a **read-only**
   `ReadOnlySingleElementList` whose `set_Item` throws). Every test event
   (`TestBefore`/`TestAfter`, `SuiteBefore`/`SuiteAfter`) goes through
   `FireTestEvent` → `EventListeners.ToList().ForEach(PublishEvent)`.

So `CovergateBootstrap` hooks the main loop's `process_frame` signal (deferred
connect; fast 50 ms retry loop until it lands — the first suites start within
~1 s of `_Initialize`). On the main thread it reads the context out of the
named TLS slot and **swaps the `<EventListeners>k__BackingField`** for a
mutable `List<ITestEventListener>` whose first entry is a `BoundaryListener`
proxy (array / writable-list fallbacks kept). Sub-contexts (one per test case)
capture the collection reference at construction, so the swap must beat the
first test case — it does (the frame handler runs during the
`SyncProcessFrame` await right after the suite context is created).

The proxy forwards every event and, at each boundary:

* **TestBefore** — pauses the 1 s coverlet flush loop (see rough edges) and
  snapshots the live hits array;
* **TestAfter** — snapshots again, writes the **hits delta** in coverlet's
  binary hits format (`[int32 len][int32 hits]*`) to
  `per-test/hits-<n>.bin`, P/Invokes the runtime's `covergate_dump_profile`
  (LLVM counter snapshot → `prof-<n>.profraw`) and `covergate_dump_js`
  (cumulative `globalThis.__coverage__` → `js-<n>.json`), resumes+flushes the
  global hits file, and appends a `boundaries.jsonl` line. Duplicate
deliveries of the same `(type, id)` event (GdUnit4 can deliver one TestAfter
through both the suite and the sub-context) are skipped; suite events carry
`Guid.Empty` and are kept.

Runner side (`run.mjs`, step 6b): per test — C# delta hits through the
`report --hits` override (coverlet's own reporter, same semantics as the
global report); Rust `llvm-profdata merge` + `llvm-cov export --name-regex
xml_xsds2` per snapshot, diffed line-by-line against the previous snapshot
(`--name-regex` keeps the src files' data identical but is ~19x faster —
0.65 s vs 12.4 s per export); JS: each test gets a **fresh QuickJS context**,
so its boundary snapshot IS that test's coverage (statements with `s > 0`;
the denominator is the union of instrumented lines seen in the run).

### Attribution semantics (read before trusting a number)

* A line counts as covered by test k when its counter **increased** between
  test k's boundary snapshots (C#/Rust). Hits that land OUTSIDE a test window
  — suite-level setup before the first `TestBefore`, engine idle ticks between
  suites — are attributed to nobody (the baseline), not to a test. Example:
  `extract_invoke.rs` is 156/156 in the global union but appears in no single
  test's report — it is hit outside the per-test windows.
* Per-test windows also include **background engine ticks** that happen while
  the test runs (the sim keeps iterating) — per-test numbers are an upper
  bound of "what the test itself did".
* JS: fresh-context assumption (verified: every snapshot holds exactly that
  test's module). Two case folders whose `module/index.js` is byte-identical
  share the swap candidate (content-matched) — the coverage is attributed to
  the first matching candidate's path (e.g. SetGoalAndWalk's report shows the
  ArrivalEndsLoop path for its identical module).
* Macro expansions: per-line data for expansion-heavy files (e.g.
  `extract_invoke.rs`) comes from the expansion `target_regions` line spans —
  the same approximation llvm-cov's own summary makes; exact for the
  counters, approximate for which physical line owns them.

### Folder location + gitignore decision

`fqnToCaseFolder` maps the GdUnit4 FQN (`…Setup.Test.Stage_25.PathfindingMove.
StopOrder.TestClass.Method`) to `Tests/GameScene/Stage_25/PathfindingMove/
StopOrder` (namespace segments from the `Stage_N`/`Ffi`/`Steps` marker up to
`TestClass`, validated against `TestClass.cs`); unexpected shapes fall back to
`<out>/per-test/unmapped/<sanitised fqn>`.

**Per-test folders are GITIGNORED** (`/Tests/**/coverage/`): the global report
stays the committed source of truth (one diff-able artifact, stable format),
while 373 local folders would add churn with no review value. Raw per-test
artifacts (hits deltas, profraws, JS snapshots, boundaries/trace) live in the
already-gitignored `coverage/covergate/<ts>/per-test/`.

### Full-family cost (373 tests, measured)

| phase | cost | note |
|---|---|---|
| one `dotnet test` (all layers) | **~1.5-2.5 min** measured (373 tests, incl. build+instrument+cargo+global collection) | the per-test run IS the global run — no extra test processes |
| per-test post-processing | ~1.5 s/test → **~9-10 min** | merge 0.04 s + export 0.65 s + c# report 0.8 s per test, sequential (16 cores available — parallelisable to ~2-3 min if ever needed) |
| strategy (a) comparison | 373 × ~10-20 s → **1-2 h** | one `dotnet test` process per test: Godot child spawn + discovery + harness each time |

### Known rough edges

* **Stale cargo fingerprint**: `cargo build` trusts its fingerprint, not the
  on-disk dll — after a run restored the original dll, a same-flags rebuild
  silently keeps the ORIGINAL on disk ("no coverage data" from llvm-cov). The
  pipeline is safe because step 0's `dotnet build` runs the csproj's plain
  cargo step (different RUSTFLAGS → fingerprint flip) before step 2's
  instrumented build; manual `cargo build` experiments must `touch src/lib.rs`
  (or delete the dll) first.
* **Flush race window**: the 1 s flush loop can be mid-`UnloadModule` exactly
  when a test starts (the claim resets the live hits array); the pause flag
  is checked at flush entry, so a flush that already started can still zero a
  few hits of the first milliseconds of a test window (understates that test
  slightly; the global file is unaffected — the flush merged them).
* **TLS assumption**: the suite context is discovered via the named TLS slot
  on the main thread; if a future GdUnit4 starts suite commands on a worker
  thread, injection silently stops (detectable: no `injected-*` marker /
  empty `boundaries.jsonl`).
* **Exit-time profraw**: `__llvm_profile_set_filename` is process-global —
  `covergate_dump_profile` restores the original filename after every dump so
  the process-exit write (the global rust layer) still lands on
  `rt-<pid>.profraw`.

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