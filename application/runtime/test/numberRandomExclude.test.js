'use strict';
// Engine-agnostic tests for number.random's rejection-sampling third
// argument — the shared __lxmRejectDraw sampler installed by lxm_prng.js.
// Run with: node test/numberRandomExclude.test.js
const assert = require('node:assert');

const lxm = require('../src/js_host_api/lxm_prng.js');

// Determinism seam: the declared __lxmSeed + the shared stream (same as the
// embedded runtime's install order).
lxm.reseed(0x87654321 >>> 0);

// Minimal context shims mirroring the module-API surfaces:
// - cond wraps a boolean in the runtime's ConditionExpression protocol:
//   the raw boolean is NOT a property — it is only reachable through the
//   ifTrue/ifFalse branches (read back with bool()).
// - wrap turns a raw integer into a value object with the comparison
//   surface the accept predicate uses (isNotEqualTo => condition).
const cond = (b) => ({
  __isCondition: true,
  and: (o) => cond(b && bool(o)),
  or: (o) => cond(b || bool(o)),
  negate: () => cond(!b),
  ifTrue: (cb) => {
    const p = (b && cb) ? cb(undefined) : undefined;
    return { or: (cb2) => b ? p : (cb2 ? cb2(undefined) : undefined) };
  },
  ifFalse: (cb) => {
    const p = (!b && cb) ? cb(undefined) : undefined;
    return { or: (cb2) => !b ? p : (cb2 ? cb2(undefined) : undefined) };
  },
});
const bool = (c) => c.ifTrue(() => true).or(() => false);

const wrap = (x) => ({
  value: x,
  isNotEqualTo: (t) => cond(x !== (t && typeof t === 'object' ? t.value : t)),
  isLessOrEqualTo: (t) => cond(x <= (t && typeof t === 'object' ? t.value : t)),
});
const condOf = (v) => cond(v);

const draw = (f, t, accept) =>
  globalThis.__lxmRejectDraw(f, t, accept, wrap, condOf);

// Reset the shared __logs debug seam between tests.
const logs = () => { globalThis.__logs = []; return globalThis.__logs; };

let passed = 0;
let failed = 0;
function test(name, fn) {
  try {
    fn();
    passed++;
    console.log('ok - ' + name);
  } catch (e) {
    failed++;
    console.error('FAIL - ' + name);
    console.error('  ' + (e && e.message ? e.message : e));
  }
}

// --- 2-arg passthrough ------------------------------------------------------

test('without a predicate the draw is the plain uniform integer', () => {
  lxm.reseed(0x87654321 >>> 0);
  const m = draw(5, 5, undefined);
  // The 2-arg shape is unchanged: the raw wrapped value, not a Maybe.
  assert.strictEqual(m.value, 5);
});

// --- rejection sampling -----------------------------------------------------

test('the predicate skips every excluded value', () => {
  lxm.reseed(0x12345 >>> 0);
  const banned = [3, 7, 11];
  const notBanned = (c) =>
    banned.reduce((acc, b) => acc.and(c.isNotEqualTo(b)), cond(true));
  for (let i = 0; i < 100; i++) {
    const m = draw(0, 20, notBanned);
    assert.strictEqual(bool(m.isPresent()), true, `absent within cap at ${i}`);
    const v = m.orElse(null).value;
    assert.ok(v >= 0 && v <= 20, `out of range: ${v}`);
    assert.ok(banned.indexOf(v) < 0, `excluded value drawn: ${v}`);
  }
});

test('the predicate receives the candidate as a comparable expression', () => {
  lxm.reseed(0x54321 >>> 0);
  let seen = null;
  const m = draw(7, 9, (c) => { seen = c; return cond(c.value === 8); });
  assert.strictEqual(bool(m.isPresent()), true);
  assert.strictEqual(seen.value, 8, 'the accepted candidate is the one seen last');
});

// --- range normalization ----------------------------------------------------

test('an inverted range (f > t) draws from the normalized [t, f]', () => {
  lxm.reseed(0x12345 >>> 0);
  for (let i = 0; i < 50; i++) {
    const v = draw(10, 0, undefined).value;
    assert.ok(v >= 0 && v <= 10, `inverted range drew ${v}`);
  }
  // The 3-arg form sees the same normalized domain.
  const m = draw(10, 0, (c) => c.isLessOrEqualTo(5));
  assert.strictEqual(bool(m.isPresent()), true);
  assert.ok(m.orElse(null).value <= 5);
});

// --- exhaustion -------------------------------------------------------------

test('a fully excluded domain comes back absent', () => {
  const m = draw(5, 5, () => cond(false));
  assert.strictEqual(bool(m.isPresent()), false);
  assert.strictEqual(bool(m.isEmpty()), true);
  assert.strictEqual(m.orElse(-1), -1, 'orElse pins the default');
  assert.strictEqual(bool(m.map((v) => v).isPresent()), false, 'map stays absent');
});

test('exhaustion consumes exactly 1024 stream draws and logs', () => {
  logs();
  lxm.reseed(0x12345 >>> 0);
  // Count the draws the stuck draw consumes: exactly the trial cap.
  const real = globalThis.__lxmNext;
  let n = 0;
  globalThis.__lxmNext = function () { n++; return real(); };
  const m = draw(5, 5, () => cond(false));
  globalThis.__lxmNext = real;
  assert.strictEqual(bool(m.isPresent()), false);
  assert.strictEqual(n, 1024, 'one draw per trial');
  const seen = globalThis.__logs.join('\n');
  assert.ok(seen.includes('number.random: exhausted after 1024 trials'),
    `no exhaustion log in: ${seen}`);
});

// --- predicate failure contract ---------------------------------------------

test('a throwing predicate rejects the candidate and logs', () => {
  logs();
  lxm.reseed(0x12345 >>> 0);
  // Odd candidates throw; every accepted value must be even.
  const m = draw(0, 20, (c) => {
    if (c.value % 2 === 1) throw new Error('odd');
    return cond(true);
  });
  assert.strictEqual(bool(m.isPresent()), true);
  assert.strictEqual(m.orElse(null).value % 2, 0);
  const seen = globalThis.__logs.join('\n');
  assert.ok(seen.includes('number.random: predicate threw'),
    `no throw log in: ${seen}`);
});

test('the predicate runs once per trial (stateful contract)', () => {
  let calls = 0;
  draw(5, 5, () => { calls++; return cond(false); });
  assert.strictEqual(calls, 1024, 'one invocation per trial');
});

test('a non-condition predicate result reads as false (strict contract)', () => {
  // The accept predicate must return a ConditionExpression; any other
  // result reads as false. NOTE: this file installs lxm_prng WITHOUT
  // __condToBool, so the local fallback inside __lxmRejectDraw is the
  // active reader — exactly the runtime reality (lxm_prng installs
  // before __condToBool exists).
  lxm.reseed(0x12345 >>> 0);
  // A bare truthy object (e.g. Maybe(false)) must NOT accept the candidate:
  // only the odd candidates get a real condition, so the accept must be odd.
  const m = draw(0, 20, (c) => (c.value % 2 === 1 ? cond(true) : { value: true }));
  assert.strictEqual(bool(m.isPresent()), true, 'absent within cap');
  assert.strictEqual(m.orElse(null).value % 2, 1,
    'a bare-object predicate result must reject the candidate');
  // A predicate that only ever returns non-conditions exhausts the domain
  // instead of accepting by object truthiness.
  const stuck = draw(5, 5, () => ({ value: false }));
  assert.strictEqual(bool(stuck.isPresent()), false, 'bare object accepted');
  // Primitives read as false too (no truthiness tail).
  const numOnly = draw(5, 5, () => 1);
  assert.strictEqual(bool(numOnly.isPresent()), false, 'number accepted');
});

// --- Maybe surface ----------------------------------------------------------

test('the present result carries the Maybe branching surface', () => {
  const m = draw(4, 6, (c) => cond(c.value !== 5));
  assert.strictEqual(bool(m.isPresent()), true);
  assert.strictEqual(bool(m.filter((c) => cond(c.value === 5)).isPresent()), false);
  assert.strictEqual(bool(m.filter((c) => cond(c.value === m.orElse(null).value)).isPresent()), true);
  assert.strictEqual(m.map((v) => v.value).orElse(null), m.orElse(null).value);
});

test('flatMap honours the mapper\u2019s Maybe (absent propagates)', () => {
  const m = draw(4, 6, (c) => cond(c.value !== 5));
  const absent = draw(5, 5, () => cond(false));
  // Present flatMap into an absent Maybe => absent (no double wrapping).
  assert.strictEqual(bool(m.flatMap(() => absent).isPresent()), false);
  // Present flatMap into a present Maybe => the mapper's value.
  assert.strictEqual(bool(m.flatMap((v) => m.map((x) => x)).isPresent()), true);
  // Absent flatMap stays absent without invoking the mapper.
  let ran = false;
  assert.strictEqual(bool(absent.flatMap((v) => { ran = true; return m; }).isPresent()), false);
  assert.strictEqual(ran, false);
});

// --- reproducibility --------------------------------------------------------

test('the same seed yields the same rejection sequence', () => {
  const banned = [3, 7, 11];
  const notBanned = (c) =>
    banned.reduce((acc, b) => acc.and(c.isNotEqualTo(b)), cond(true));
  const seq = () => {
    const out = [];
    for (let i = 0; i < 25; i++) out.push(draw(0, 20, notBanned).orElse(null).value);
    return out.join(',');
  };
  lxm.reseed(0x12345 >>> 0);
  const a = seq();
  lxm.reseed(0x12345 >>> 0);
  assert.strictEqual(seq(), a, 'same seed => same sequence');
  lxm.reseed(0x54321 >>> 0);
  assert.notStrictEqual(seq(), a, 'different seed => different sequence');
});

// --- stream accounting ------------------------------------------------------

test('every rejected trial consumes exactly one stream draw', () => {
  // Goldens from the shared-stream model (the same LXM stream the
  // LxmSeedFfiTests goldens pin): seed 0x12345 accepts 19 first, seed
  // 0x54321 accepts 17 first — each pins exactly how many rejected
  // trials the sampler consumed before accepting.
  const banned = [3, 7, 11];
  const notBanned = (c) =>
    banned.reduce((acc, b) => acc.and(c.isNotEqualTo(b)), cond(true));
  lxm.reseed(0x12345 >>> 0);
  assert.strictEqual(draw(0, 20, notBanned).orElse(null).value, 19);
  lxm.reseed(0x54321 >>> 0);
  assert.strictEqual(draw(0, 20, notBanned).orElse(null).value, 17);
});

// --- shared-stream interleave -----------------------------------------------

test('rejection draws interleave deterministically with numberBlueprint', () => {
  const nbFactory = require('../src/js_host_api/numberBlueprint.js');
  const banned = [3, 7, 11];
  const notBanned = (c) =>
    banned.reduce((acc, b) => acc.and(c.isNotEqualTo(b)), cond(true));
  // One consumer of the single shared stream: rejection draws alternating
  // with blueprint rule draws. Same seed => same interleaved sequence.
  const seq = (seed) => {
    lxm.reseed(seed >>> 0);
    const nb = nbFactory.create();
    const g = nb.oneOf(() => [nb.range(100, 200), nb.range(300, 400)]);
    const out = [];
    for (let i = 0; i < 10; i++) {
      out.push(draw(0, 20, notBanned).orElse(null).value);
      out.push(g.generateValue().orElse(-1).value);
    }
    return out.join(',');
  };
  const a = seq(0x12345);
  assert.strictEqual(seq(0x12345), a, 'same seed => same interleaved sequence');
  assert.notStrictEqual(seq(0x54321), a, 'different seed => different sequence');
});

console.log(`\n${passed} passed, ${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
