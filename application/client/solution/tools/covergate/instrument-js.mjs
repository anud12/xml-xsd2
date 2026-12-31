#!/usr/bin/env node
// Covergate JS layer — istanbul instrumentation of module JS that the tests
// ship into their runtime archives (Modules/**/module/*.js + Tests/GameScene/**/module/*.js).
//
// Why offline instrumentation?  The vendored quickjs in rquickjs-sys 0.10 has
// no built-in coverage compiled in (no __coverage__ support), so the runner
// instruments the sources here with istanbul-lib-instrument; the runtime
// (src/js_executor/covergate.rs, env-gated) swaps the instrumented variant
// into the archive on install and dumps globalThis.__coverage__ per iteration.
//
// Output (<out>/):
//   instrumented/<flat-name>.js   instrumented sources, first line carries
//                                 /* covergate:src=<abs original path> */
//   map.json                      {archiveRelativeName: [instrumentedPath,...]}
//                                 (the runtime matches candidates by original
//                                 content, see covergate.rs)
//   manifest.json                 {instrumentedPath: {source, archiveKeys}}
//
// Usage:
//   node instrument-js.mjs --roots Tests/GameScene/Stage_25[,More/Roots] \
//                          --out coverage/covergate/<run>/js [--solution <dir>]

import fs from 'node:fs';
import path from 'node:path';
import { createInstrumenter } from 'istanbul-lib-instrument';

function arg(name, fallback = '') {
  const i = process.argv.indexOf(name);
  return i >= 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
}

const solutionRoot = path.resolve(arg('--solution', path.resolve(import.meta.dirname, '..', '..')));
const outDir = path.resolve(arg('--out'));
const roots = arg('--roots', 'Tests/GameScene')
  .split(',').map((r) => path.resolve(solutionRoot, r.trim())).filter(Boolean);

// Collect **\/module/**.js files (skip node_modules / dist noise).
function collectModuleJs(dir, rel, acc) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'node_modules' || entry.name.startsWith('.')) continue;
    const full = path.join(dir, entry.name);
    const entryRel = rel ? rel + '/' + entry.name : entry.name;
    if (entry.isDirectory()) {
      collectModuleJs(full, entryRel, acc);
    } else if (entry.name.endsWith('.js') && /(^|[\/\\])module[\/\\]/.test(entryRel)) {
      acc.push(full);
    }
  }
  return acc;
}

const files = roots.flatMap((r) => (fs.existsSync(r) ? collectModuleJs(r, '', []) : []));
if (files.length === 0) {
  console.error(`instrument-js: no module JS found under ${roots.join(', ')}`);
  process.exit(2);
}

const instrumenter = createInstrumenter({ coverageVariable: '__coverage__' });
const instrumentedDir = path.join(outDir, 'instrumented');
fs.mkdirSync(instrumentedDir, { recursive: true });

const map = {};          // archiveRelativeName -> [instrumentedPath]
const manifest = {};     // instrumentedPath -> {source, archiveKeys}
let instrumented = 0;

for (const file of files) {
  const source = fs.readFileSync(file, 'utf8');
  const solutionRel = path.relative(solutionRoot, file).split(path.sep).join('/');
  // archive-relative key: the path INSIDE the module folder (what the tests
  // zip as the entry name, e.g. "index.js" — AddFileToArchive's second arg).
  const modIdx = solutionRel.indexOf('module/');
  if (modIdx < 0) continue;
  const archiveKey = solutionRel.slice(modIdx + 'module/'.length);

  let code;
  try {
    code = instrumenter.instrumentSync(source, solutionRel);
  } catch (e) {
    console.error(`instrument-js: failed to instrument ${solutionRel}: ${e.message}`);
    continue;
  }
  const flat = solutionRel.replace(/[/\\]/g, '_') + '.js';
  const outPath = path.join(instrumentedDir, flat);
  fs.writeFileSync(outPath, `/* covergate:src=${file} */\n` + code);

  (map[archiveKey] ??= []).push(outPath);
  manifest[outPath] = { source: solutionRel, archiveKeys: [archiveKey] };
  instrumented++;
}

fs.writeFileSync(path.join(outDir, 'map.json'), JSON.stringify(map, null, 2));
fs.writeFileSync(path.join(outDir, 'manifest.json'), JSON.stringify(manifest, null, 2));
console.log(`instrument-js: instrumented ${instrumented}/${files.length} module file(s) -> ${instrumentedDir}`);