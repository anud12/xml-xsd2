#!/usr/bin/env node
// ============================================================================
//  Covergate runner — per-test-run coverage extraction for ALL runtime
//  dependency layers of the game client, driven by ONE `dotnet test` subset:
//
//    C#    — coverlet 6.0.4 offline IL instrumentation of the compiled test
//            assembly (GdUnit4 runs [RequireGodotRuntime] tests inside a
//            spawned Godot process, so the in-testhost collector sees zero
//            hits; covergate instruments the dll on disk instead and the
//            env-gated bootstrap flushes the hits file — see
//            Sources/Covergate/CovergateBootstrap.cs + plans/covergate.md)
//    Rust  — RUSTFLAGS="-C instrument-coverage" build of libxml_xsd2.dll;
//            the Godot process writes .profraw on exit via LLVM_PROFILE_FILE
//    JS    — istanbul-lib-instrument pass over the module JS the tests zip
//            into their archives; the runtime (src/js_executor/covergate.rs,
//            env-gated) swaps the instrumented variants in and dumps
//            globalThis.__coverage__ per iteration
//
//  Usage:
//    node tools/covergate/run.mjs [--filter <vstest-filter>] [--gate]
//        [--skip-rust] [--skip-js] [--skip-csharp]
//        [--per-test] [--per-test-filter <fqn-subset-filter>] [--keep]
//
//  Output:
//    coverage/covergate/<ts>/            per-run artifacts (+ reports)
//    coverage/covergate-report.md/.json  latest aggregate report
//    <test case folder>/coverage/        PER-TEST coverage (--per-test):
//                                        report.json/report.md/manifest.json
//                                        for every test matching
//                                        --per-test-filter (default: all)
//
//  --per-test turns on in-process per-test attribution: the bootstrap's
//  boundary listener (COVERGATE_PER_TEST_OUT) snapshots the coverage layers
//  at every GdUnit4 test boundary inside the ONE Godot process; the runner
//  diffs the snapshots and writes each test's own /coverage folder. The
//  global report is unchanged. See plans/covergate.md.
//
//  Exit code: 0 normally; with --gate, 1 when a layer is below its threshold
//  and gate.json mode is "strict" (default "warn" = report only).
// ============================================================================

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const TOOLS_DIR = path.dirname(fileURLToPath(import.meta.url));
const SOLUTION = path.resolve(TOOLS_DIR, '..', '..');
const RUNTIME = path.resolve(SOLUTION, '..', '..', 'runtime');
const REPO = path.resolve(SOLUTION, '..', '..', '..');

const args = process.argv.slice(2);
const opt = (name, fallback = '') => {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
};
const has = (name) => args.includes(name);

// Default: the WHOLE Stage_ family — the report counts only what the
// stage tests exercise (v2: reports are scoped to running stage_x tests;
// pass --filter for a narrower subset).
const FILTER = opt('--filter', 'FullyQualifiedName~Stage_');
const GATE = has('--gate');
const SKIP = { rust: has('--skip-rust'), js: has('--skip-js'), csharp: has('--skip-csharp') };
const KEEP = has('--keep');
// Per-test attribution: one /coverage folder per test (see collectPerTest).
const PER_TEST = has('--per-test');
const PER_TEST_FILTER = opt('--per-test-filter', '');

const BIN = path.join(SOLUTION, '.godot', 'mono', 'temp', 'bin', 'Debug');
const TEST_DLL = path.join(BIN, 'New Game Project.dll');
const RUST_DLL = path.join(RUNTIME, 'target', 'release', 'libxml_xsd2.dll');
const LLVM_BIN = path.join(
  process.env.RUSTUP_HOME ?? path.join(process.env.USERPROFILE ?? '', '.rustup'),
  'toolchains', 'stable-x86_64-pc-windows-msvc', 'lib', 'rustlib',
  'x86_64-pc-windows-msvc', 'bin');
const COVERGATE_CS = path.join(TOOLS_DIR, 'csharp', 'CovergateCs.csproj');

const ts = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
const OUT = path.join(SOLUTION, 'coverage', 'covergate', ts);
const PER_TEST_DIR = path.join(OUT, 'per-test');
for (const d of ['csharp', 'rust', 'js']) fs.mkdirSync(path.join(OUT, d), { recursive: true });
if (PER_TEST) fs.mkdirSync(PER_TEST_DIR, { recursive: true });

// The covergate-cs tool as a directly-invocable exe (built once): the
// per-test loop calls it per test, where `dotnet run`'s startup cost adds up.
let csToolExePath = null;

const log = (...m) => console.log('[covergate]', ...m);
const versions = {};

function run(cmd, cmdArgs, opts = {}) {
  const label = `${path.basename(cmd)} ${cmdArgs.slice(0, 3).join(' ')}`;
  log('>', label, opts.env ? `(env: ${Object.keys(opts.env).join(',')})` : '');
  const res = spawnSync(cmd, cmdArgs, {
    cwd: opts.cwd ?? SOLUTION,
    encoding: 'utf8',
    env: { ...process.env, ...(opts.env ?? {}) },
    maxBuffer: 64 * 1024 * 1024,
    shell: false,
  });
  if (res.error) throw res.error;
  if (res.status !== 0 && !opts.allowFail) {
    throw new Error(`${label} failed (exit ${res.status})\n${(res.stderr || '').slice(-2000)}`);
  }
  return res;
}

const win = (p) => p.replace(/\//g, '\\');

// ---------------------------------------------------------------- tool versions
function collectVersions() {
  const v = (cmd, a) => {
    try { return run(cmd, a, { allowFail: true }).stdout.trim().split('\n')[0]; } catch { return '?'; }
  };
  versions.dotnet = v('dotnet', ['--version']);
  versions.cargo = v('cargo', ['--version']);
  versions.node = v('node', ['--version']);
  try {
    const out = run(path.join(LLVM_BIN, 'llvm-cov.exe'), ['--version'], { allowFail: true }).stdout;
    versions['llvm-cov'] = (/LLVM version (.+)/.exec(out)?.[1] ?? out.trim().split('\n')[0]).trim();
  } catch { versions['llvm-cov'] = '?'; }
  versions.coverlet = '6.0.4 (coverlet.collector / coverlet.core)';
  try {
    const pkg = JSON.parse(fs.readFileSync(path.join(TOOLS_DIR, 'node_modules', 'istanbul-lib-instrument', 'package.json'), 'utf8'));
    versions['istanbul-lib-instrument'] = pkg.version;
  } catch { versions['istanbul-lib-instrument'] = '?'; }
  versions.gdunit4 = '5.1.0-rc3 (adapter 3.0.0)';
}

// ------------------------------------------------------------------ js roots
function jsRootsForFilter(filter) {
  // Use the first Stage_/Step_ token of the filter to keep the instrumented
  // set small; everything else falls back to the whole GameScene tree.
  const m = /~((?:Stage|Step)_\d+)/.exec(filter);
  if (m) return [`Tests/GameScene/${m[1]}`];
  // The whole Stage_ family (the default filter): every Stage_N directory,
  // and NOTHING else — Ffi/Steps must not enter the JS denominator when
  // their tests don't run.
  const mf = /~((?:Stage|Step)_)(?!\d)/.exec(filter);
  if (mf) {
    const base = path.join(SOLUTION, 'Tests', 'GameScene');
    return fs.readdirSync(base)
      .filter((d) => /^Stage_\d+$/.test(d) && fs.statSync(path.join(base, d)).isDirectory())
      .sort((a, b) => parseInt(a.slice(6), 10) - parseInt(b.slice(6), 10))
      .map((d) => `Tests/GameScene/${d}`);
  }
  const m2 = /~(Ffi|Menu)\b/.exec(filter);
  if (m2) return [`Tests/GameScene/${m2[1]}`];
  return ['Tests/GameScene'];
}

// -------------------------------------------------------------------- main
collectVersions();
log('filter:', FILTER);
log('out:   ', OUT);

// 0. build (original dlls; also produces the release rust dll via the csproj)
//    Fresh bin outputs first: a previous run may have left the instrumented
//    dll/pdb behind (its mtime is newer than obj/, which would make MSBuild
//    skip the copy and "preserve" the instrumented pair as the original).
for (const f of [TEST_DLL, path.join(BIN, 'New Game Project.pdb')]) {
  try { if (fs.existsSync(f)) fs.unlinkSync(f); } catch { /* locked */ }
}
run('dotnet', ['build', '-v', 'q'], { env: { MSBUILDDISABLENODEREUSE: '1' } });
if (!fs.existsSync(TEST_DLL)) throw new Error('test assembly not found: ' + TEST_DLL);

const testOutcome = { total: 0, passed: 0, failed: 0 };

// 1. C# layer: instrument the compiled test assembly
let csharpArtifacts = null;
if (!SKIP.csharp) {
  // Roslyn/MSBuild keep transient handles on the built dll+pdb; kill the
  // disposable compiler/build server processes so coverlet can open them.
  run('powershell', ['-NoProfile', '-Command',
    "Get-CimInstance Win32_Process -Filter \"name='dotnet.exe'\" | Where-Object { $_.CommandLine -match 'VBCSCompiler|MSBuild\\.dll' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }"],
    { allowFail: true });

  const pdb = path.join(BIN, 'New Game Project.pdb');
  fs.copyFileSync(TEST_DLL, path.join(OUT, 'csharp', 'New Game Project.dll.orig'));
  if (fs.existsSync(pdb)) fs.copyFileSync(pdb, path.join(OUT, 'csharp', 'New Game Project.pdb.orig'));

  // Instrument a COPY of the assembly (kept in OUT/csharp/work): IDE indexers
  // and build servers hold handles on the live bin dll+pdb for the whole
  // duration of the tool run, so the live files are only swapped after the
  // tool has exited (step below). The copy keeps the original file name so
  // coverlet's hits file lands under the expected <module>_<identifier> name.
  const workDir = path.join(OUT, 'csharp', 'work');
  fs.mkdirSync(workDir, { recursive: true });
  const workDll = path.join(workDir, 'New Game Project.dll');
  const workPdb = path.join(workDir, 'New Game Project.pdb');
  fs.copyFileSync(TEST_DLL, workDll);
  if (fs.existsSync(pdb)) fs.copyFileSync(pdb, workPdb);

  let info = null;
  let lastErr = '';
  for (let attempt = 1; attempt <= 3 && !info; attempt++) {
    if (attempt > 1) {
      // A previous attempt may have left the work copy partially instrumented
      // — restore it from the pristine snapshot before retrying.
      fs.copyFileSync(path.join(OUT, 'csharp', 'New Game Project.dll.orig'), workDll);
      const op = path.join(OUT, 'csharp', 'New Game Project.pdb.orig');
      if (fs.existsSync(op)) fs.copyFileSync(op, workPdb);
    }
    const t0 = Date.now();
    const res = run('dotnet', ['run', '--project', 'tools/covergate/csharp', '--',
      'instrument', '--module', win(workDll), '--out', win(path.join(OUT, 'csharp'))],
      { allowFail: true });
    // The tool's ProcessExit restore can fail on transient MSBuild/Roslyn locks;
    // tolerate that as long as FRESH artifacts were produced.
    const infoPath = path.join(OUT, 'csharp', 'instrument.json');
    const instrDll = path.join(OUT, 'csharp', 'New Game Project.dll.instrumented');
    const fresh = fs.existsSync(infoPath) && fs.existsSync(instrDll) &&
      fs.statSync(instrDll).mtimeMs >= t0 - 5000;
    if (res.status === 0 || fresh) {
      if (res.status !== 0) log('c#: instrument exited non-zero (restore lock?) — fresh artifacts present, continuing');
      info = JSON.parse(fs.readFileSync(infoPath, 'utf8'));
    } else {
      lastErr = (res.stderr || '').slice(-2000);
      log(`c#: instrument attempt ${attempt} failed (exit ${res.status}) — retrying`);
    }
  }
  if (!info) throw new Error(`instrument failed after 3 attempts\n${lastErr}`);
  log('c#: instrumented', info.module, '->', info.instrumentedCopy);

  // the tool's ProcessExit hook restored the originals; swap the instrumented pair in
  fs.copyFileSync(info.instrumentedCopy, TEST_DLL);
  const pdbCopy = info.instrumentedCopy.replace(/\.instrumented$/, '.pdb');
  if (fs.existsSync(pdbCopy)) fs.copyFileSync(pdbCopy, pdb);
  csharpArtifacts = info;
}

// 2. Rust layer: instrumented build of the runtime dll
let rustInstrumented = false;
if (!SKIP.rust) {
  if (fs.existsSync(RUST_DLL)) {
    fs.copyFileSync(RUST_DLL, path.join(OUT, 'rust', 'libxml_xsd2.dll.orig'));
  }
  // --cfg covergate_profile enables the covergate_dump_profile export (the
  // __llvm_profile_* symbols only exist in instrument-coverage builds).
  const rustflags = '-C instrument-coverage' + (PER_TEST ? ' --cfg covergate_profile' : '');
  run('cargo', ['build', '--release', '--manifest-path', win(path.join(RUNTIME, 'Cargo.toml'))],
    { cwd: RUNTIME, env: { RUSTFLAGS: rustflags } });
  rustInstrumented = fs.existsSync(RUST_DLL);
  for (const dest of [path.join(SOLUTION, 'libxml_xsd2.dll'), path.join(BIN, 'libxml_xsd2.dll')]) {
    fs.copyFileSync(RUST_DLL, dest);
  }
  log('rust: instrumented dll staged');
}

// 3. JS layer: istanbul-instrument the module JS the subset's tests zip
let jsMap = null;
if (!SKIP.js) {
  const roots = jsRootsForFilter(FILTER);
  const res = run('node', ['tools/covergate/instrument-js.mjs',
    '--roots', roots.join(','), '--out', win(path.join(OUT, 'js'))]);
  log(res.stdout.trim());
  jsMap = JSON.parse(fs.readFileSync(path.join(OUT, 'js', 'map.json'), 'utf8'));
}

// 4. clean stale artifacts so the collectors can't pick up old data
for (const f of fs.readdirSync(process.env.TEMP ?? '.')) {
  if (/^New Game Project_[0-9a-f-]+$/.test(f)) {
    try { fs.unlinkSync(path.join(process.env.TEMP ?? '.', f)); } catch { /* busy */ }
  }
}
for (const f of fs.readdirSync(path.join(OUT, 'rust'))) {
  if (f.endsWith('.profraw')) fs.unlinkSync(path.join(OUT, 'rust', f));
}
const dumpFile = path.join(OUT, 'js', 'dump.jsonl');
if (fs.existsSync(dumpFile)) fs.unlinkSync(dumpFile);

// 5. THE run — one `dotnet test` subset drives all three layers
const testEnv = {
  COVERGATE_CSHARP_OUT: win(path.join(OUT, 'csharp')),
  LLVM_PROFILE_FILE: win(path.join(OUT, 'rust')) + '\\rt-%p.profraw',
};
if (jsMap) {
  testEnv.COVERGATE_JS_MAP = JSON.stringify(jsMap);
  testEnv.COVERGATE_JS_OUT = win(path.join(OUT, 'js'));
}
if (PER_TEST) testEnv.COVERGATE_PER_TEST_OUT = win(PER_TEST_DIR);
const testRes = run('dotnet', ['test', '--no-build', '--settings', '.runsettings',
  '--filter', FILTER], { allowFail: true, env: testEnv });
fs.writeFileSync(path.join(OUT, 'dotnet-test.log'), testRes.stdout + '\n--- stderr ---\n' + testRes.stderr);
{
  const summ = /Failed:\s+(\d+),\s+Passed:\s+(\d+),\s+Skipped:\s+(\d+),\s+Total:\s+(\d+)/.exec(testRes.stdout);
  if (summ) {
    testOutcome.failed = +summ[1];
    testOutcome.passed = +summ[2];
    testOutcome.total = +summ[4];
  }
}
log(`tests: ${testOutcome.passed}/${testOutcome.total} passed, ${testOutcome.failed} failed`);

// 6. collect each layer's artifacts
// C#: hits file -> cobertura + json
let csharpReport = null;
if (csharpArtifacts && fs.existsSync(path.join(OUT, 'csharp', 'prepare.dat'))) {
  const res = run('dotnet', ['run', '--project', 'tools/covergate/csharp', '--',
    'report', '--prepare', win(path.join(OUT, 'csharp', 'prepare.dat')),
    '--out', win(path.join(OUT, 'csharp'))], { allowFail: true });
  if (fs.existsSync(path.join(OUT, 'csharp', 'coverage.cobertura.xml'))) {
    csharpReport = parseCobertura(path.join(OUT, 'csharp', 'coverage.cobertura.xml'));
  } else {
    log('c#: report failed\n' + (res.stderr || '').slice(-800));
  }
}

// Rust: profraw -> merged -> llvm-cov export (per-file summaries)
let rustReport = null;
const profraws = fs.readdirSync(path.join(OUT, 'rust')).filter((f) => f.endsWith('.profraw'));
if (rustInstrumented && profraws.length > 0) {
  const merged = path.join(OUT, 'rust', 'merged.profdata');
  run(path.join(LLVM_BIN, 'llvm-profdata.exe'),
    ['merge', '-sparse', ...profraws.map((f) => win(path.join(OUT, 'rust', f))), '-o', win(merged)]);
  const exportRes = run(path.join(LLVM_BIN, 'llvm-cov.exe'),
    ['export', '--instr-profile=' + win(merged), '--format=text', '--summary-only', win(RUST_DLL)],
    { allowFail: true });
  if (exportRes.status === 0 && exportRes.stdout.startsWith('{')) {
    fs.writeFileSync(path.join(OUT, 'rust', 'coverage.json'), exportRes.stdout);
    rustReport = parseLlvmCov(exportRes.stdout);
  } else {
    log('rust: llvm-cov export failed\n' + (exportRes.stderr || '').slice(-800));
  }
} else if (rustInstrumented) {
  log('rust: no profraw files (instrumented dll never exited cleanly?)');
}

// JS: dump.jsonl -> merged istanbul coverage-final + per-file line stats
let jsReport = null;
if (fs.existsSync(dumpFile)) {
  jsReport = mergeIstanbulDumps(dumpFile, path.join(OUT, 'js', 'coverage-final.json'));
}

// 6b. PER-TEST attribution (--per-test): diff the boundary snapshots the
// bootstrap wrote inside the one Godot process and give every matching test
// its own /coverage folder. Runs BEFORE the restore (step 7) because the
// rust layer needs the instrumented dll still in place. The global report
// (steps 6/8) is unaffected.
let perTestSummary = null;
if (PER_TEST) {
  perTestSummary = collectPerTestReports({ csharpArtifacts, rustInstrumented, jsMap });
  log(`per-test: ${perTestSummary.written}/${perTestSummary.tests} test folders written` +
    (perTestSummary.note ? ` (${perTestSummary.note})` : ''));
}

// 7. restore the original binaries (so plain builds/tests are untouched)
if (!KEEP) {
  const origDll = path.join(OUT, 'csharp', 'New Game Project.dll.orig');
  const origPdb = path.join(OUT, 'csharp', 'New Game Project.pdb.orig');
  if (fs.existsSync(origDll)) fs.copyFileSync(origDll, TEST_DLL);
  if (fs.existsSync(origPdb)) fs.copyFileSync(origPdb, path.join(BIN, 'New Game Project.pdb'));
  const origRust = path.join(OUT, 'rust', 'libxml_xsd2.dll.orig');
  if (fs.existsSync(origRust)) {
    fs.copyFileSync(origRust, RUST_DLL);
    fs.copyFileSync(origRust, path.join(SOLUTION, 'libxml_xsd2.dll'));
    fs.copyFileSync(origRust, path.join(BIN, 'libxml_xsd2.dll'));
  }
  log('restored original binaries');
}

// 8. aggregate
const report = {
  generatedAt: new Date().toISOString(),
  filter: FILTER,
  outDir: path.relative(SOLUTION, OUT),
  tests: testOutcome,
  versions,
  layers: {
    csharp: csharpReport ?? { status: SKIP.csharp ? 'skipped' : 'no-artifacts' },
    rust: rustReport ?? { status: SKIP.rust ? 'skipped' : (profraws.length ? 'no-artifacts' : 'no-profraw') },
    js: jsReport ?? { status: SKIP.js ? 'skipped' : 'no-dump' },
  },
};
fs.writeFileSync(path.join(OUT, 'covergate-report.json'), JSON.stringify(report, null, 2));
fs.mkdirSync(path.join(SOLUTION, 'coverage'), { recursive: true });
fs.copyFileSync(path.join(OUT, 'covergate-report.json'), path.join(SOLUTION, 'coverage', 'covergate-report.json'));
fs.writeFileSync(path.join(SOLUTION, 'coverage', 'covergate-report.md'), renderMarkdown(report));
fs.copyFileSync(path.join(SOLUTION, 'coverage', 'covergate-report.md'), path.join(OUT, 'covergate-report.md'));
log('report:', path.join(SOLUTION, 'coverage', 'covergate-report.md'));

// 9. gate
if (GATE) {
  const gate = JSON.parse(fs.readFileSync(path.join(TOOLS_DIR, 'gate.json'), 'utf8'));
  const failures = [];
  for (const layer of ['csharp', 'rust', 'js']) {
    const l = report.layers[layer];
    const threshold = gate.thresholds?.[layer] ?? 0;
    if (typeof l?.line?.percent !== 'number') {
      log(`gate: ${layer} — no data (${l.status ?? '?'})`);
      continue;
    }
    const ok = l.line.percent >= threshold;
    log(`gate: ${layer} ${l.line.percent.toFixed(1)}% vs ${threshold}% -> ${ok ? 'OK' : 'BELOW'}`);
    if (!ok) failures.push(layer);
  }
  if (failures.length && gate.mode === 'strict') {
    console.error(`[covergate] GATE FAILED (strict): ${failures.join(', ')}`);
    process.exit(1);
  }
}

// ================================================================== per-test

// Maps a GdUnit4 fully-qualified test name to its case folder under
// Tests/GameScene: the namespace carries the folder path
// (…Setup.Test.Stage_25.PathfindingMove.StopOrder.TestClass.Method), so the
// segments from the Stage_/Ffi/Steps marker up to (excluding) "TestClass"
// are the relative path. Null when the shape is unexpected — the caller then
// falls back to <out>/per-test/unmapped/<sanitised fqn>.
function fqnToCaseFolder(fqn) {
  const segs = fqn.split('.');
  const i = segs.findIndex((s) => /^(Stage_\d+|Ffi|Steps)$/.test(s));
  if (i < 0) return null;
  const parts = [];
  for (let j = i; j < segs.length && segs[j] !== 'TestClass'; j++) parts.push(segs[j]);
  if (!parts.length) return null;
  const dir = path.join(SOLUTION, 'Tests', 'GameScene', ...parts);
  return fs.existsSync(path.join(dir, 'TestClass.cs')) ? dir : null;
}

function csToolExe() {
  if (csToolExePath && fs.existsSync(csToolExePath)) return csToolExePath;
  run('dotnet', ['build', 'tools/covergate/csharp', '-v', 'q'], { allowFail: true });
  csToolExePath = path.join(TOOLS_DIR, 'csharp', 'bin', 'Debug', 'net8.0', 'covergate-cs.exe');
  if (!fs.existsSync(csToolExePath)) throw new Error('covergate-cs.exe not found after build');
  return csToolExePath;
}

function pad4(n) { return String(n).padStart(4, '0'); }

// One rust snapshot: llvm-profdata merge + llvm-cov export of a single
// boundary profraw -> per-file { lineCounts: Map<line, count>, total } for
// the src scope. (Raw profraws must go through llvm-profdata first on this
// toolchain — direct raw export fails with a magic mismatch.)
// Segments are [Line, Col, Count, HasCount, IsRegionEntry, IsGapRegion]
// (CoverageExporterJson.cpp renderSegment); macro expansions contribute
// their target regions' line spans so the numbers line up with the summary's
// lines.count (the same approximation llvm-cov itself makes).
function rustSnapshot(n) {
  const p = path.join(PER_TEST_DIR, `prof-${pad4(n)}.profraw`);
  if (!fs.existsSync(p)) return null;
  const workDir = path.join(PER_TEST_DIR, 'work');
  fs.mkdirSync(workDir, { recursive: true });
  const profdata = path.join(workDir, `snap-${pad4(n)}.profdata`);
  run(path.join(LLVM_BIN, 'llvm-profdata.exe'),
    ['merge', '-sparse', win(p), '-o', win(profdata)], { allowFail: true });
  const res = run(path.join(LLVM_BIN, 'llvm-cov.exe'),
    ['export', '--instr-profile=' + win(profdata), '--format=text',
      // --name-regex keeps only the crate's own functions in the export —
      // identical data for the runtime/src files (verified against the
      // unfiltered export) but ~19x faster (0.65s vs 12.4s per snapshot),
      // which is what makes the full 373-test family feasible.
      '--name-regex=xml_xsds2', win(RUST_DLL)], { allowFail: true });
  if (res.status !== 0 || !res.stdout.startsWith('{')) return null;
  const files = new Map();
  for (const f of JSON.parse(res.stdout).data?.[0]?.files ?? []) {
    if (!/application[\\/]runtime[\\/]src/.test(f.filename)) continue;
    const lineCounts = new Map();
    for (const seg of f.segments ?? []) {
      const [line, , count, hasCount, , isGap] = seg;
      if (!hasCount || isGap) continue;
      lineCounts.set(line, Math.max(lineCounts.get(line) ?? 0, count));
    }
    for (const exp of f.expansions ?? []) {
      for (const reg of exp.target_regions ?? []) {
        const [ls, , le, , execCount] = reg;
        for (let l = ls; l <= le; l++) lineCounts.set(l, Math.max(lineCounts.get(l) ?? 0, execCount));
      }
    }
    files.set(f.filename.replace(REPO, '.'), { lineCounts, total: f.summary?.lines?.count ?? 0 });
  }
  return files;
}

// Rust layer for one test: lines whose counter GREW between the previous
// boundary snapshot and this one (i.e. executed during this test only).
function rustLayerFromDiff(cur, prev) {
  if (!cur) return { status: 'no-artifacts' };
  const files = [];
  let covered = 0;
  let total = 0;
  for (const [file, curF] of cur) {
    const prevCounts = prev?.get(file)?.lineCounts;
    let c = 0;
    for (const [line, count] of curF.lineCounts) {
      if (count > (prevCounts?.get(line) ?? 0)) c++;
    }
    covered += c;
    total += curF.total;
    files.push({ file, covered: c, total: curF.total, percent: curF.total ? 100 * c / curF.total : 0 });
  }
  files.sort((a, b) => b.percent - a.percent);
  return {
    status: 'ok',
    scope: 'application/runtime/src/** (lines hit DURING this test only)',
    line: {
      percent: total ? (100 * covered) / total : 0,
      covered, total,
      coveredFiles: files.filter((f) => f.covered > 0).length,
      totalFiles: files.length,
    },
    files: files.slice(0, 40),
  };
}

// One JS snapshot: the boundary's cumulative globalThis.__coverage__.
function jsSnapshot(n) {
  const p = path.join(PER_TEST_DIR, `js-${pad4(n)}.json`);
  if (!fs.existsSync(p)) return null;
  try { return JSON.parse(fs.readFileSync(p, 'utf8')); } catch { return null; }
}

// Statement-start lines of an istanbul coverage object.
function jsStatementLines(cov) {
  const lines = new Set();
  for (const [k, pos] of Object.entries(cov.statementMap ?? {})) {
    if ((cov.s?.[k] ?? 0) > 0) lines.add(pos.start.line);
  }
  return lines;
}

// JS layer for one test: the boundary snapshot IS this test's coverage —
// every test gets a FRESH QuickJS context, so globalThis.__coverage__ starts
// empty per test (verified: each snapshot holds exactly that test's module).
// Statements with s > 0 in this snapshot were executed during this test.
// The denominator is the union of all statement lines seen in ANY snapshot of
// the run (stable across tests).
function jsLayerAbsolute(cur, unionLines) {
  if (!cur) return { status: 'no-dump' };
  const files = [];
  let covered = 0;
  let total = 0;
  for (const [file, cov] of Object.entries(cur)) {
    const union = unionLines.get(file) ?? new Set();
    const hit = new Set();
    for (const [k, pos] of Object.entries(cov.statementMap ?? {})) {
      if ((cov.s?.[k] ?? 0) > 0) hit.add(pos.start.line);
    }
    covered += hit.size;
    total += union.size;
    files.push({ file, covered: hit.size, total: union.size, percent: union.size ? 100 * hit.size / union.size : 0 });
  }
  files.sort((a, b) => b.percent - a.percent);
  let unionTotal = 0;
  for (const s of unionLines.values()) unionTotal += s.size;
  return {
    status: 'ok',
    scope: 'module JS statements executed DURING this test (fresh QuickJS context per test; denominator: all instrumented lines seen in the run)',
    line: {
      percent: unionTotal ? (100 * covered) / unionTotal : 0,
      covered, total: unionTotal,
      coveredFiles: files.filter((f) => f.covered > 0).length,
      totalFiles: unionLines.size,
    },
    files,
  };
}

function perTestMatches(fqn) {
  if (!PER_TEST_FILTER) return true;
  const m = /~(.+)$/.exec(PER_TEST_FILTER);
  const needle = m ? m[1] : PER_TEST_FILTER;
  return fqn.includes(needle);
}

function renderPerTestMarkdown(r) {
  const l = (name) => {
    const layer = r.layers[name];
    if (!layer || (layer.status && layer.status !== 'ok')) return `| ${name} | _${layer?.status ?? 'n/a'}_ | | |`;
    return `| ${name} | ${pct(layer.line.percent)} | ${layer.line.covered} | ${layer.line.total} |`;
  };
  const fileTable = (name) => {
    const layer = r.layers[name];
    if (!layer?.files?.length) return '';
    const rows = layer.files.filter((f) => f.covered > 0).slice(0, 15)
      .map((f) => `| ${f.file} | ${pct(f.percent)} | ${f.covered}/${f.total} |`).join('\n');
    return rows ? `\n### ${name} — files hit by this test\n\n| file | line % | covered/total |\n|---|---|---|\n${rows}\n` : '';
  };
  return `# Per-test coverage — \`${r.test}\`

- **Generated:** ${r.generatedAt}
- **Elapsed:** ${r.elapsedMs} ms
- **Attribution:** boundary snapshots inside one Godot process (plans/covergate.md, "Per-test coverage")
- **Semantics:** a line counts as covered by THIS test when its coverage counter increased between the test's start/end boundary snapshots.

## Layer totals

| layer | line coverage | covered | total |
|---|---|---|---|
${l('csharp')}
${l('rust')}
${l('js')}
${fileTable('csharp')}${fileTable('rust')}${fileTable('js')}`;
}

// The --per-test driver: reads the boundary artifacts the bootstrap wrote
// (boundaries.jsonl + hits-<n>.bin + prof-<n>.profraw + js-<n>.json) and
// writes one /coverage folder per matching test.
function collectPerTestReports({ csharpArtifacts, rustInstrumented, jsMap }) {
  const boundariesPath = path.join(PER_TEST_DIR, 'boundaries.jsonl');
  if (!fs.existsSync(boundariesPath)) {
    return { tests: 0, written: 0, note: 'no boundaries.jsonl — boundary hook did not fire (see bootstrap markers)' };
  }
  const events = fs.readFileSync(boundariesPath, 'utf8').split('\n')
    .filter((l) => l.trim())
    .map((l) => { try { return JSON.parse(l); } catch { return null; } })
    .filter(Boolean);
  const testEnds = events.filter((e) => e.kind === 'test-after' && e.n > 0);
  if (!testEnds.length) return { tests: 0, written: 0, note: 'no test-after boundaries' };

  // JS denominators: union of statement lines over ALL snapshots (stable).
  const unionLines = new Map();
  const snapCache = new Map();
  const jsOf = (n) => {
    if (!snapCache.has(n)) snapCache.set(n, jsSnapshot(n));
    return snapCache.get(n);
  };
  for (const e of testEnds) {
    const snap = jsOf(e.n);
    if (!snap) continue;
    for (const [file, cov] of Object.entries(snap)) {
      const acc = unionLines.get(file) ?? new Set();
      for (const pos of Object.values(cov.statementMap ?? {})) acc.add(pos.start.line);
      unionLines.set(file, acc);
    }
  }

  const rustCache = new Map();
  const rustOf = (n) => {
    if (!rustCache.has(n)) rustCache.set(n, rustInstrumented ? rustSnapshot(n) : null);
    return rustCache.get(n);
  };

  let csExe = null;
  try { csExe = csharpArtifacts ? csToolExe() : null; } catch (e) { log('per-test: c# tool build failed:', e.message); }

  const written = [];
  const seenFqns = new Set();
  let skipped = 0;
  for (const e of testEnds) {
    if (seenFqns.has(e.fqn)) { skipped++; continue; } // duplicate delivery guard
    if (!perTestMatches(e.fqn)) { skipped++; continue; }
    seenFqns.add(e.fqn);

    // C# layer: the hits delta through coverlet's own reporter.
    let csharpLayer = { status: csharpArtifacts ? 'no-artifacts' : 'skipped' };
    const hitsPath = path.join(PER_TEST_DIR, `hits-${pad4(e.n)}.bin`);
    if (csExe && fs.existsSync(hitsPath)) {
      const workDir = path.join(PER_TEST_DIR, 'work', `t${pad4(e.n)}`);
      fs.mkdirSync(workDir, { recursive: true });
      const scratchHits = path.join(workDir, 'hits.bin');
      fs.copyFileSync(hitsPath, scratchHits); // GetCoverageResult deletes its hits file
      const res = run(csExe, ['report',
        '--prepare', win(path.join(OUT, 'csharp', 'prepare.dat')),
        '--hits', win(scratchHits),
        '--out', win(workDir)], { allowFail: true });
      const cobertura = path.join(workDir, 'coverage.cobertura.xml');
      if (fs.existsSync(cobertura)) {
        csharpLayer = parseCobertura(cobertura);
      } else {
        log(`per-test: c# report failed for ${e.fqn}\n` + (res.stderr || '').slice(-400));
      }
    }

    // Rust layer: diff against the previous boundary's snapshot.
    const prevN = testEnds[testEnds.indexOf(e) - 1]?.n ?? 0;
    const rustLayer = rustLayerFromDiff(rustOf(e.n), prevN > 0 ? rustOf(prevN) : null);

    // JS layer: this test's fresh-context snapshot (see jsLayerAbsolute).
    const jsLayer = jsLayerAbsolute(jsOf(e.n), unionLines);

    const report = {
      test: e.fqn,
      generatedAt: new Date().toISOString(),
      elapsedMs: e.elapsedMs,
      hitsDelta: e.hitsDelta ?? 0,
      layers: { csharp: csharpLayer, rust: rustLayer, js: jsLayer },
    };

    const folder = fqnToCaseFolder(e.fqn) ??
      path.join(PER_TEST_DIR, 'unmapped', e.fqn.replace(/[<>:"/\\|?*]/g, '_'));
    const covDir = path.join(folder, 'coverage');
    fs.mkdirSync(covDir, { recursive: true });
    fs.writeFileSync(path.join(covDir, 'manifest.json'), JSON.stringify({
      fqn: e.fqn,
      displayName: e.displayName ?? null,
      elapsedMs: e.elapsedMs,
      hitsDelta: e.hitsDelta ?? 0,
      at: e.at,
      strategy: 'boundary-hook (in-process; see plans/covergate.md)',
      caseFolder: path.relative(SOLUTION, folder).replace(/\\/g, '/'),
    }, null, 2));
    fs.writeFileSync(path.join(covDir, 'report.json'), JSON.stringify(report, null, 2));
    fs.writeFileSync(path.join(covDir, 'report.md'), renderPerTestMarkdown(report));
    written.push(path.relative(SOLUTION, covDir).replace(/\\/g, '/'));
  }

  fs.writeFileSync(path.join(PER_TEST_DIR, 'summary.json'), JSON.stringify({
    filter: FILTER,
    perTestFilter: PER_TEST_FILTER || null,
    tests: testEnds.length,
    written: written.length,
    skippedByFilter: skipped,
    folders: written,
  }, null, 2));
  return { tests: testEnds.length, written: written.length, note: skipped ? `${skipped} skipped by --per-test-filter` : '' };
}

// ================================================================== parsers

function parseCobertura(file) {
  const xml = fs.readFileSync(file, 'utf8');
  const rootTag = /<coverage\s([^>]*)>/.exec(xml)?.[1] ?? '';
  const rootRate = /line-rate="([\d.]+)"/.exec(rootTag);
  // Coverlet's cobertura carries <line number hits> per class but no
  // lines-covered/lines-valid on the <class> tag — count lines directly and
  // merge partial classes (same filename).
  const byFile = new Map();
  const classBlockRe = /<class\s([^>]*)>([\s\S]*?)<\/class>/g;
  let m;
  while ((m = classBlockRe.exec(xml))) {
    const filename = /filename="([^"]+)"/.exec(m[1]);
    if (!filename) continue;
    const acc = byFile.get(filename[1]) ?? { file: filename[1], covered: 0, total: 0 };
    const lineRe = /<line\s([^>]*)\/>/g;
    let lm;
    while ((lm = lineRe.exec(m[2]))) {
      const hits = /hits="(\d+)"/.exec(lm[1]);
      if (!hits) continue;
      acc.total++;
      if (+hits[1] > 0) acc.covered++;
    }
    byFile.set(filename[1], acc);
  }
  // C# layer scope = the client's own product code (Sources/**); the test
  // assembly also carries Tests/** and generated glue — reported separately.
  const inScope = [...byFile.values()]
    .filter((f) => /[\\/]Sources[\\/]/.test(f.file) && !/[\\/]obj[\\/]/.test(f.file))
    .map((f) => ({ file: f.file, covered: f.covered, total: f.total, percent: f.total ? 100 * f.covered / f.total : 0 }));
  const covered = inScope.reduce((a, f) => a + f.covered, 0);
  const total = inScope.reduce((a, f) => a + f.total, 0);
  return {
    status: 'ok',
    scope: 'Sources/** (client product code inside the test assembly)',
    line: {
      percent: total ? (100 * covered) / total : 0,
      covered, total,
      coveredFiles: inScope.filter((f) => f.covered > 0).length,
      totalFiles: inScope.length,
      assemblyLineRate: rootRate ? +rootRate[1] : 0,
    },
    files: inScope.sort((a, b) => b.percent - a.percent).slice(0, 40),
  };
}

function parseLlvmCov(json) {
  const data = JSON.parse(json);
  const files = (data.data?.[0]?.files ?? [])
    .filter((f) => /application[\\/]runtime[\\/]src/.test(f.filename))
    .map((f) => ({
      file: f.filename.replace(REPO, '.'),
      covered: f.summary?.lines?.covered ?? 0,
      total: f.summary?.lines?.count ?? 0,
      percent: f.summary?.lines?.percent ?? 0,
    }));
  const covered = files.reduce((a, f) => a + f.covered, 0);
  const total = files.reduce((a, f) => a + f.total, 0);
  return {
    status: 'ok',
    scope: 'application/runtime/src/** (the dll exercised by the test run; cargo deps excluded)',
    line: {
      percent: total ? (100 * covered) / total : 0,
      covered, total,
      coveredFiles: files.filter((f) => f.covered > 0).length,
      totalFiles: files.length,
    },
    files: files.sort((a, b) => b.percent - a.percent).slice(0, 40),
  };
}

function mergeIstanbulDumps(dumpFile, outFile) {
  const merged = {};
  let lines = 0;
  for (const line of fs.readFileSync(dumpFile, 'utf8').split('\n')) {
    if (!line.trim()) continue;
    let obj;
    try { obj = JSON.parse(line); } catch { continue; }
    lines++;
    for (const [file, cov] of Object.entries(obj)) {
      const acc = (merged[file] ??= {
        path: cov.path ?? file,
        statementMap: cov.statementMap ?? {},
        s: Object.fromEntries(Object.keys(cov.statementMap ?? {}).map((k) => [k, 0])),
        f: Object.fromEntries(Object.keys(cov.fnMap ?? {}).map((k) => [k, 0])),
        b: Object.fromEntries(Object.entries(cov.b ?? {}).map(([k, v]) => [k, v.map(() => 0)])),
      });
      for (const [k, v] of Object.entries(cov.s ?? {})) acc.s[k] = (acc.s[k] ?? 0) + v;
      for (const [k, v] of Object.entries(cov.f ?? {})) acc.f[k] = (acc.f[k] ?? 0) + v;
      for (const [k, v] of Object.entries(cov.b ?? {})) {
        acc.b[k] = (acc.b[k] ?? []).map((x, i) => x + (v[i] ?? 0));
      }
    }
  }
  fs.writeFileSync(outFile, JSON.stringify(merged, null, 2));
  const files = [];
  let coveredLines = 0;
  let totalLines = 0;
  for (const [file, cov] of Object.entries(merged)) {
    const starts = new Set();
    const covered = new Set();
    for (const [k, pos] of Object.entries(cov.statementMap ?? {})) {
      starts.add(pos.start.line);
      if ((cov.s?.[k] ?? 0) > 0) covered.add(pos.start.line);
    }
    coveredLines += covered.size;
    totalLines += starts.size;
    files.push({ file, covered: covered.size, total: starts.size, percent: starts.size ? 100 * covered.size / starts.size : 0 });
  }
  return {
    status: 'ok',
    scope: 'module JS executed by QuickJS inside the runtime (istanbul statement lines)',
    dumps: lines,
    line: {
      percent: totalLines ? (100 * coveredLines) / totalLines : 0,
      covered: coveredLines, total: totalLines,
      coveredFiles: files.filter((f) => f.covered > 0).length,
      totalFiles: files.length,
    },
    files: files.sort((a, b) => b.percent - a.percent),
  };
}

// ================================================================= markdown

function pct(n) { return typeof n === 'number' ? n.toFixed(1) + '%' : '—'; }

function renderMarkdown(r) {
  const l = (name) => {
    const layer = r.layers[name];
    if (layer.status && layer.status !== 'ok') return `| ${name} | _${layer.status}_ | | | |`;
    return `| ${name} | ${pct(layer.line.percent)} | ${layer.line.covered ?? layer.line.coveredFiles ?? '—'} | ${layer.line.total ?? layer.line.totalFiles ?? '—'} | ${layer.scope ?? ''} |`;
  };
  const fileTable = (name) => {
    const layer = r.layers[name];
    if (!layer.files?.length) return '';
    const rows = layer.files.slice(0, 15)
      .map((f) => `| ${f.file} | ${pct(f.percent ?? (f.lineRate != null ? f.lineRate * 100 : (f.total ? 100 * f.covered / f.total : 0)))} | ${f.total != null ? f.covered + '/' + f.total : ''} |`)
      .join('\n');
    return `\n### ${name} — top files\n\n| file | line % | covered/total |\n|---|---|---|\n${rows}\n`;
  };
  return `# Covergate report

- **Generated:** ${r.generatedAt}
- **Filter:** \`${r.filter}\`
- **Tests:** ${r.tests.passed}/${r.tests.total} passed, ${r.tests.failed} failed
- **Artifacts:** \`coverage/covergate/${path.basename(r.outDir)}\`

## Tool versions

${Object.entries(r.versions).map(([k, v]) => `- ${k}: ${v}`).join('\n')}

## Layer totals

| layer | line coverage | covered | total | scope |
|---|---|---|---|---|
${l('csharp')}
${l('rust')}
${l('js')}

${fileTable('csharp')}${fileTable('rust')}${fileTable('js')}
## Notes

- C#: coverlet 6.0.4 offline instrumentation of the test assembly (the GdUnit4
  Godot-subprocess case); scope = Sources/** product code inside the assembly.
- Rust: \`-C instrument-coverage\` build of libxml_xsd2.dll; profraw written by
  the Godot process via LLVM_PROFILE_FILE; cargo dependencies excluded from scope.
- JS: istanbul-lib-instrument offline pass + env-gated runtime swap/dump
  (src/js_executor/covergate.rs); the vendored QuickJS has no built-in coverage.
- See plans/covergate.md for the full mechanism, gaps and strict-gate path.
`;
}