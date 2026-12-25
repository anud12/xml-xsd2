'use strict';
// Engine-agnostic tests for the stringBlueprint host API.
// Run with: node test/stringBlueprint.test.js
const assert = require('node:assert');

// The embedded runtime registers this as globalThis.__stringBlueprintFactory;
// in Node the UMD wrapper exports it via module.exports.
const sgFactory = require('../src/js_host_api/stringBlueprint.js');
const sg = sgFactory.create();

// Determinism seam: the blueprint draws concrete members from the host's
// seeded LXM stream. Seed the declared seam (globalThis.__lxmSeed) and
// install the shared PRNG — the same lxm_prng.js the embedded runtime
// evaluates — via its reseed helper, instead of hand-rolling a private
// __lxmNext replacement.
require('../src/js_host_api/lxm_prng.js').reseed(0x12345678 >>> 0);

// Read a ConditionExpression through the ifTrue/ifFalse branch protocol
// (the raw boolean is not a property of the condition object).
const bool = (c) => c.ifTrue(() => true).or(() => false);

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

// oneOf takes a list-maker lambda () => Array<element>; concat takes a plain
// array.

// --- oneOf: union language + full-match membership ---------------------------

test('oneOf builds a union language; isGeneratedBy is full-match membership', () => {
  const g = sg.oneOf(() => ['Al', 'Bo', 'Cy']);
  assert.strictEqual(bool(g.isGeneratedBy('Al')), true);
  assert.strictEqual(bool(g.isGeneratedBy('Bo')), true);
  assert.strictEqual(bool(g.isGeneratedBy('Cy')), true);
  assert.strictEqual(bool(g.isGeneratedBy('A')), false); // substring, not a member
  assert.strictEqual(bool(g.isGeneratedBy('Boo')), false);
  assert.strictEqual(bool(g.isGeneratedBy('al')), false); // case-sensitive
});

test('oneOf dedupes repeated elements', () => {
  const g = sg.oneOf(() => ['Al', 'Al', 'Bo']);
  assert.deepStrictEqual(g.language(), ['Al', 'Bo']);
});

test('oneOf can union a literal with a generator grammar', () => {
  const g = sg.oneOf(() => ['Zed', sg.oneOf(() => ['Al', 'Bo']).generateValue()]);
  assert.deepStrictEqual(g.language(), ['Zed', 'Al', 'Bo']);
});

// --- concat: ordered product -------------------------------------------------

test('concat of literal strings yields their concatenation', () => {
  const g = sg.concat(['foo', 'bar']);
  assert.deepStrictEqual(g.language(), ['foobar']);
  assert.strictEqual(bool(g.isGeneratedBy('foobar')), true);
  assert.strictEqual(bool(g.isGeneratedBy('foo')), false);
});

test('concat of generator grammars composes the full product (name example)', () => {
  const first = sg.oneOf(() => ['Al', 'Bo']);
  const last = sg.oneOf(() => ['Smith', 'Jones']);
  const name = sg.concat([
    first.generateValue(),
    ' ',
    last.generateValue(),
  ]);
  assert.strictEqual(bool(name.isGeneratedBy('Al Smith')), true);
  assert.strictEqual(bool(name.isGeneratedBy('Al Jones')), true);
  assert.strictEqual(bool(name.isGeneratedBy('Bo Smith')), true);
  assert.strictEqual(bool(name.isGeneratedBy('Bo Jones')), true);
  assert.strictEqual(bool(name.isGeneratedBy('Smith')), false); // substring only
  assert.strictEqual(bool(name.isGeneratedBy('Bo Jon')), false);
  assert.strictEqual(bool(name.isGeneratedBy('Zed Jones')), false); // not in vocab
});

test('deeply nested generators compose transitively', () => {
  const a = sg.oneOf(() => ['x', 'y']);
  const b = sg.concat([
    a.generateValue(),
    '-',
    sg.oneOf(() => ['1', '2']).generateValue(),
  ]);
  const c = sg.concat([b.generateValue(), '!']);
  assert.strictEqual(bool(c.isGeneratedBy('x-1!')), true);
  assert.strictEqual(bool(c.isGeneratedBy('y-2!')), true);
  assert.strictEqual(bool(c.isGeneratedBy('x-1')), false); // full-match
  assert.strictEqual(bool(c.isGeneratedBy('z-1!')), false);
});

// --- generateValue returns an expression ------------------------------------

test('generateValue returns a grammar carrying the language', () => {
  const g = sg.oneOf(() => ['Al', 'Bo', 'Cy']);
  const grammar = g.generateValue();
  assert.deepStrictEqual(grammar.__lang, ['Al', 'Bo', 'Cy']);
  assert.ok(g.language().includes(String(grammar)));
  assert.strictEqual(bool(grammar.isContaining('Al')), true);
});

test('oneOf rejects an empty dynamically produced array', () => {
  const g = sg.oneOf(() => []);
  assert.throws(() => g.generateValue(), /non-empty array/);
  assert.throws(() => g.isGeneratedBy('anything'), /non-empty array/);
});

test('oneOf rechecks a changing list on each evaluation', () => {
  let choices = ['X'];
  const g = sg.oneOf(() => choices);
  assert.strictEqual(g.generateValue().value, 'X');
  choices = [];
  assert.throws(() => g.generateValue(), /non-empty array/);
});

test('an empty concatenation produces an empty string expression', () => {
  assert.strictEqual(sg.concat([]).generateValue().value, '');
});

test('isGeneratedBy returns a ConditionExpression with and/or/negate/ifTrue/ifFalse', () => {
  const g = sg.oneOf(() => ['Al']);
  const c = g.isGeneratedBy('Al');
  assert.strictEqual(bool(c), true);
  let hit = 0;
  c.ifTrue(() => hit++);
  assert.strictEqual(hit, 1);
  assert.strictEqual(bool(c.negate()), false);
  const other = sg.oneOf(() => ['Al']).isGeneratedBy('Al');
  assert.strictEqual(bool(c.and(other)), true);
  assert.strictEqual(bool(c.and(g.isGeneratedBy('Nope'))), false);
  assert.strictEqual(bool(c.or(g.isGeneratedBy('Nope'))), true);
  let miss = 0;
  g.isGeneratedBy('Nope').ifFalse(() => miss++);
  assert.strictEqual(miss, 1);
});

test('isGeneratedBy accepts a string-expression object (with .value)', () => {
  const g = sg.oneOf(() => ['Al']);
  assert.strictEqual(bool(g.isGeneratedBy({ value: 'Al' })), true);
  assert.strictEqual(bool(g.isGeneratedBy({ value: 'Nope' })), false);
});

// --- summary -----------------------------------------------------------------

console.log('\n' + passed + ' passed, ' + failed + ' failed');
if (failed > 0) process.exit(1);
