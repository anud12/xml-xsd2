// Diagnostic: inspect one covergate run's per-test artifacts.
import fs from 'node:fs';
import path from 'node:path';
const SOLUTION = path.resolve(import.meta.dirname, '..', '..');
const runs = fs.readdirSync(path.join(SOLUTION, 'coverage/covergate'))
  .filter((d) => /^\d{4}-/.test(d)).sort();
const RUN = /^\d{4}-/.test(process.argv[2] ?? '') ? process.argv[2] : runs[runs.length - 1];
const PT = path.join(SOLUTION, 'coverage/covergate', RUN, 'per-test');
console.log('RUN:', RUN);
// global report layers for this run
try {
  const r = JSON.parse(fs.readFileSync(path.join(SOLUTION, 'coverage/covergate', RUN, 'covergate-report.json'), 'utf8'));
  for (const k of ['csharp', 'rust', 'js']) {
    const l = r.layers[k];
    console.log(`global ${k}:`, l.status && l.status !== 'ok' ? l.status : `${l.line.percent.toFixed(1)}% ${l.line.covered}/${l.line.total}`);
  }
} catch (e) { console.log('global report:', e.message); }
console.log('files:', fs.readdirSync(PT).join(' '));
console.log('\nboundaries (test-after only):');
for (const l of fs.readFileSync(path.join(PT, 'boundaries.jsonl'), 'utf8').split('\n')) {
  if (!l.trim()) continue;
  const e = JSON.parse(l);
  if (e.kind === 'test-after') console.log(` n=${e.n} delta=${e.hitsDelta} ${e.fqn.split('.').slice(-2).join('.')}`);
}
const which = process.argv.slice(2).filter((a) => /^\d+$/.test(a));
for (const n of which.length ? which : ['0007', '0008']) {
  const p = path.join(PT, `js-${n}.json`);
  if (!fs.existsSync(p)) { console.log(`js-${n}: MISSING`); continue; }
  const j = JSON.parse(fs.readFileSync(p, 'utf8'));
  for (const [k, v] of Object.entries(j)) {
    const stmts = Object.values(v.statementMap ?? {});
    const hit = stmts.filter((_, i) => (v.s?.[i] ?? v.s?.[k] ?? 0) > 0).length;
    console.log(`js-${n}: ${k} stmts=${stmts.length} hitsSum=${Object.values(v.s ?? {}).reduce((a, b) => a + b, 0)}`);
  }
}
// hits file sizes
for (const f of fs.readdirSync(PT).filter((f) => f.startsWith('hits-'))) {
  const st = fs.statSync(path.join(PT, f));
  const buf = fs.readFileSync(path.join(PT, f));
  const len = buf.readInt32LE(0);
  let sum = 0;
  for (let i = 0; i < len; i++) sum += buf.readInt32LE(4 + 4 * i);
  console.log(`${f}: entries=${len} sum=${sum}`);
}