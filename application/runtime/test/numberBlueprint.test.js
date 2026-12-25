'use strict';
// Engine-agnostic tests for the numberBlueprint host API.
// Run with: node test/numberBlueprint.test.js
const assert = require('node:assert');

// The embedded runtime registers this as globalThis.__numberBlueprintFactory;
// in Node the UMD wrapper exports it via module.exports.
const nbFactory = require('../src/js_host_api/numberBlueprint.js');
const nb = nbFactory.create();

// Determinism seam: the blueprint draws concrete integers from the host's
// seeded LXM stream. Seed the declared seam (globalThis.__lxmSeed) and
// install the shared PRNG — the same lxm_prng.js the embedded runtime
// evaluates — via its reseed helper, instead of hand-rolling a private
// __lxmNext replacement.
require('../src/js_host_api/lxm_prng.js').reseed(0x87654321 >>> 0);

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

// Read a ConditionExpression through the ifTrue/ifFalse branch protocol
// (the raw boolean is not a property of the condition object).
const bool = (c) => c.ifTrue(() => true).or(() => false);

// oneOf takes a list-maker lambda () => Array<element>; range takes a
// [fromInclusive, toInclusive] interval. Elements are fixed numbers,
// NumberExpressions, or sub-blueprints (passed directly).

// --- oneOf: union language + membership -------------------------------------

test('oneOf builds a union of integers; isGeneratedBy is integer membership', () => {
  const g = nb.oneOf(() => [1, 2, 4]);
  assert.strictEqual(bool(g.isGeneratedBy(1)), true);
  assert.strictEqual(bool(g.isGeneratedBy(2)), true);
  assert.strictEqual(bool(g.isGeneratedBy(4)), true);
  assert.strictEqual(bool(g.isGeneratedBy(3)), false); // gap
  assert.strictEqual(bool(g.isGeneratedBy(0)), false);
  assert.strictEqual(bool(g.isGeneratedBy(5)), false);
});

test('oneOf merges overlapping and adjacent pieces', () => {
  // [1,3] and [3,5] overlap at 3 -> merged [1,5]; [7,8] is separate.
  const g = nb.oneOf(() => [nb.range(1, 3), nb.range(3, 5), nb.range(7, 8)]);
  assert.deepStrictEqual(g.pieces(), [{ lo: 1, hi: 5 }, { lo: 7, hi: 8 }]);
  assert.strictEqual(bool(g.isGeneratedBy(6)), false); // gap between [1,5] and [7,8]
  assert.strictEqual(bool(g.isGeneratedBy(5)), true);
  assert.strictEqual(bool(g.isGeneratedBy(7)), true);
});

test('oneOf can union a literal with a sub-blueprint (passed directly)', () => {
  const g = nb.oneOf(() => [0, nb.range(10, 12)]);
  assert.strictEqual(bool(g.isGeneratedBy(0)), true);
  assert.strictEqual(bool(g.isGeneratedBy(10)), true);
  assert.strictEqual(bool(g.isGeneratedBy(11)), true);
  assert.strictEqual(bool(g.isGeneratedBy(12)), true);
  assert.strictEqual(bool(g.isGeneratedBy(13)), false);
  assert.strictEqual(bool(g.isGeneratedBy(1)), false);
});

// --- range: inclusive interval ------------------------------------------------

test('range yields an inclusive integer interval', () => {
  const g = nb.range(3, 7);
  assert.deepStrictEqual(g.pieces(), [{ lo: 3, hi: 7 }]);
  for (let n = 3; n <= 7; n++) assert.strictEqual(bool(g.isGeneratedBy(n)), true);
  assert.strictEqual(bool(g.isGeneratedBy(2)), false);
  assert.strictEqual(bool(g.isGeneratedBy(8)), false);
});

test('an empty range (from > to) is an empty language', () => {
  const g = nb.range(5, 2);
  assert.deepStrictEqual(g.pieces(), []);
  assert.strictEqual(bool(g.generateValue().isPresent()), false);
  assert.strictEqual(bool(g.isGeneratedBy(3)), false);
});

// --- generateValue: the blueprint -> Maybe<NumberExpression> conversion ------

test('generateValue is present for a non-empty language and yields a valid member', () => {
  const g = nb.oneOf(() => [1, 5, 9]);
  const m = g.generateValue();
  assert.strictEqual(bool(m.isPresent()), true);
  assert.strictEqual(bool(m.isEmpty()), false);
  const v = m.orElse(-1).value;
  assert.ok([1, 5, 9].indexOf(v) !== -1);
});

test('generateValue for a range always lands within the interval', () => {
  const g = nb.range(10, 20);
  for (let i = 0; i < 200; i++) {
    const v = g.generateValue().orElse(-1).value;
    assert.ok(v >= 10 && v <= 20, 'value ' + v + ' out of range');
  }
});

test('generateValue distributes across all pieces', () => {
  // Two disjoint singletons: over many draws both must appear.
  const g = nb.oneOf(() => [1, 2]);
  const seen = Object.create(null);
  for (let i = 0; i < 400; i++) seen[g.generateValue().orElse(-1).value] = 1;
  assert.ok(seen[1], 'value 1 never drawn');
  assert.ok(seen[2], 'value 2 never drawn');
});

test('oneOf([]) is an empty language: generateValue absent, isGeneratedBy false', () => {
  const g = nb.oneOf(() => []);
  const m = g.generateValue();
  assert.strictEqual(bool(m.isPresent()), false);
  assert.strictEqual(bool(m.isEmpty()), true);
  assert.strictEqual(m.orElse(-1), -1);
  assert.strictEqual(bool(g.isGeneratedBy(0)), false);
});

// --- returned Maybe / Condition shapes --------------------------------------

test('isGeneratedBy returns a ConditionExpression with and/or/negate/ifTrue/ifFalse', () => {
  const g = nb.oneOf(() => [1, 2]);
  const c = g.isGeneratedBy(1);
  assert.strictEqual(bool(c), true);
  let hit = 0;
  c.ifTrue(() => hit++);
  assert.strictEqual(hit, 1);
  assert.strictEqual(bool(c.negate()), false);
  assert.strictEqual(bool(c.and(g.isGeneratedBy(2))), true);
  assert.strictEqual(bool(c.and(g.isGeneratedBy(9))), false);
  assert.strictEqual(bool(c.or(g.isGeneratedBy(9))), true);
  let miss = 0;
  g.isGeneratedBy(9).ifFalse(() => miss++);
  assert.strictEqual(miss, 1);
});

test('generateValue Maybe supports map/flatMap/ifPresent', () => {
  const g = nb.oneOf(() => [7]);
  const m = g.generateValue();
  assert.strictEqual(m.map((e) => e.value * 2).value, 14);
  let ran = false;
  m.ifPresent(() => { ran = true; });
  assert.strictEqual(ran, true);
  const n = nb.oneOf(() => []).generateValue();
  let ranNone = false;
  n.ifPresent(() => { ranNone = true; });
  assert.strictEqual(ranNone, false);
});

test('isGeneratedBy accepts a number-expression object (with .value)', () => {
  const g = nb.oneOf(() => [1, 2]);
  assert.strictEqual(bool(g.isGeneratedBy({ value: 2 })), true);
  assert.strictEqual(bool(g.isGeneratedBy({ value: 9 })), false);
});

// --- summary -----------------------------------------------------------------

console.log('\n' + passed + ' passed, ' + failed + ' failed');
if (failed > 0) process.exit(1);
